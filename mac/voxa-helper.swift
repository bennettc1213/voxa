import Foundation
import AppKit
import AVFoundation
import CoreAudio
import ApplicationServices

// MARK: output
var quietOutput = false
let outLock = NSLock()
var logHandle: FileHandle?
let logLock = NSLock()
let startMs = Int(DispatchTime.now().uptimeNanoseconds / 1_000_000)
func vlog(_ s: String) {
    guard let h = logHandle else { return }
    let t = Int(DispatchTime.now().uptimeNanoseconds / 1_000_000) - startMs
    logLock.lock(); defer { logLock.unlock() }
    h.write(Data("[\(t)ms] \(s)\n".utf8))
}
func openLog(_ path: String) {
    let fm = FileManager.default
    if let a = try? fm.attributesOfItem(atPath: path), let sz = a[.size] as? Int, sz > 256 * 1024 { try? fm.removeItem(atPath: path) }
    if !fm.fileExists(atPath: path) { fm.createFile(atPath: path, contents: nil) }
    if let h = FileHandle(forWritingAtPath: path) { h.seekToEndOfFile(); logHandle = h }
}
func emit(_ s: String) {
    if s.hasPrefix("warn") || s.hasPrefix("perm") || s.hasPrefix("hookfail") || s.hasPrefix("pasteerr") { vlog(s) }
    if quietOutput { return }
    outLock.lock(); defer { outLock.unlock() }
    print(s)
    fflush(stdout)
}

let noPrompt = ProcessInfo.processInfo.environment["VOXA_NO_PROMPT"] == "1"
let SYNTH_TAG: Int64 = 0x564F5841

// MARK: WAV
func writeWav16k(samples: [Float], rate: Double, to url: URL) throws {
    var pcm = [Int16]()
    if !samples.isEmpty && rate > 0 {
        guard let inFmt = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: rate, channels: 1, interleaved: false),
              let outFmt = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true),
              let conv = AVAudioConverter(from: inFmt, to: outFmt),
              let inBuf = AVAudioPCMBuffer(pcmFormat: inFmt, frameCapacity: AVAudioFrameCount(samples.count))
        else { throw NSError(domain: "voxa", code: 1, userInfo: [NSLocalizedDescriptionKey: "converter setup failed"]) }
        inBuf.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { p in inBuf.floatChannelData![0].update(from: p.baseAddress!, count: samples.count) }
        let cap = AVAudioFrameCount(ceil(Double(samples.count) * 16000.0 / rate) + 4096)
        guard let outBuf = AVAudioPCMBuffer(pcmFormat: outFmt, frameCapacity: cap)
        else { throw NSError(domain: "voxa", code: 2, userInfo: [NSLocalizedDescriptionKey: "out buffer failed"]) }
        var given = false
        var err: NSError?
        let st = conv.convert(to: outBuf, error: &err) { _, status in
            if given { status.pointee = .endOfStream; return nil }
            given = true; status.pointee = .haveData; return inBuf
        }
        if st == .error { throw err ?? NSError(domain: "voxa", code: 3, userInfo: [NSLocalizedDescriptionKey: "conversion failed"]) }
        let n = Int(outBuf.frameLength)
        if n > 0 { pcm = Array(UnsafeBufferPointer(start: outBuf.int16ChannelData![0], count: n)) }
    }
    let dataLen = pcm.count * 2
    var d = Data()
    func u32(_ v: UInt32) { var x = v.littleEndian; d.append(Data(bytes: &x, count: 4)) }
    func u16(_ v: UInt16) { var x = v.littleEndian; d.append(Data(bytes: &x, count: 2)) }
    d.append("RIFF".data(using: .ascii)!); u32(UInt32(36 + dataLen)); d.append("WAVE".data(using: .ascii)!)
    d.append("fmt ".data(using: .ascii)!); u32(16); u16(1); u16(1); u32(16000); u32(32000); u16(2); u16(16)
    d.append("data".data(using: .ascii)!); u32(UInt32(dataLen))
    for s in pcm { u16(UInt16(bitPattern: s)) }
    try d.write(to: url, options: .atomic)
}

// MARK: hold state machine
final class HoldMachine {
    var on = false, locked = false, stopNext = false, prevA = false
    var t0 = 0, lastTap = -100000
    let lock: Bool
    let now: () -> Int
    let startRec: () -> Void
    let fin: () -> Void
    init(lock: Bool, now: @escaping () -> Int, startRec: @escaping () -> Void, fin: @escaping () -> Void) {
        self.lock = lock; self.now = now; self.startRec = startRec; self.fin = fin
    }
    func finish() { vlog("fin"); fin(); on = false; locked = false; stopNext = false }
    func update(_ a: Bool) {
        let n = now()
        if a && !prevA {
            if locked { stopNext = true }
            else { on = true; vlog("DOWN"); startRec(); emit("DOWN"); t0 = n }
        } else if !a && prevA {
            if locked { if stopNext { finish() } }
            else if on {
                let held = n - t0
                vlog("release held=\(held)ms")
                if lock && held < 300 && (n - lastTap) < 700 { locked = true; lastTap = -100000; vlog("lock") }
                else { if held < 300 { lastTap = n }; finish() }
            }
        }
        prevA = a
    }
    func tick() {
        if locked && !stopNext && now() - t0 > 600000 { finish() }
    }
}

// MARK: microphone
let sampleLock = NSLock()
var samples = [Float]()
var peak: Float = 0
var engine: AVAudioEngine?
var engineRate: Double = 0
var recording = false
var chosenDevice: AudioDeviceID? = nil

func nowMs() -> Int { Int(DispatchTime.now().uptimeNanoseconds / 1_000_000) }

struct InDev { let id: AudioDeviceID; let name: String }
func inputDevices() -> [InDev] {
    var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size) == 0 else { return [] }
    var ids = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
    guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids) == 0 else { return [] }
    var res = [InDev]()
    for id in ids {
        var a = AudioObjectPropertyAddress(mSelector: kAudioDevicePropertyStreamConfiguration, mScope: kAudioDevicePropertyScopeInput, mElement: kAudioObjectPropertyElementMain)
        var sz: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(id, &a, 0, nil, &sz) == 0, sz > 0 else { continue }
        let raw = UnsafeMutableRawPointer.allocate(byteCount: Int(sz), alignment: 16)
        defer { raw.deallocate() }
        guard AudioObjectGetPropertyData(id, &a, 0, nil, &sz, raw) == 0 else { continue }
        let abl = UnsafeMutableAudioBufferListPointer(raw.assumingMemoryBound(to: AudioBufferList.self))
        var ch = 0
        for b in abl { ch += Int(b.mNumberChannels) }
        if ch <= 0 { continue }
        var na = AudioObjectPropertyAddress(mSelector: kAudioObjectPropertyName, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var nameRef: Unmanaged<CFString>? = nil
        var nsz = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard AudioObjectGetPropertyData(id, &na, 0, nil, &nsz, &nameRef) == 0, let r = nameRef else { continue }
        res.append(InDev(id: id, name: r.takeRetainedValue() as String))
    }
    return res
}

func startMic() {
    stopEngineOnly()
    sampleLock.lock(); samples.removeAll(keepingCapacity: true); peak = 0; sampleLock.unlock()
    let t0 = nowMs()
    let e = AVAudioEngine()
    if var id = chosenDevice, let au = e.inputNode.audioUnit {
        let r = AudioUnitSetProperty(au, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &id, UInt32(MemoryLayout<AudioDeviceID>.size))
        if r != 0 { emit("warn could not select microphone (\(r)), using default") }
    }
    let fmt = e.inputNode.inputFormat(forBus: 0)
    if fmt.sampleRate == 0 || fmt.channelCount == 0 { emit("warn no microphone input available"); return }
    engineRate = fmt.sampleRate
    vlog("engine rate=\(Int(fmt.sampleRate)) ch=\(fmt.channelCount) device=\(chosenDevice.map { String($0) } ?? "default")")
    e.inputNode.installTap(onBus: 0, bufferSize: 1024, format: fmt) { buf, _ in
        guard let ch = buf.floatChannelData else { return }
        let n = Int(buf.frameLength)
        let p = ch[0]
        var pk: Float = 0
        sampleLock.lock()
        for i in 0..<n { let v = p[i]; samples.append(v); let a = abs(v); if a > pk { pk = a } }
        if pk > peak { peak = pk }
        sampleLock.unlock()
    }
    e.prepare()
    do { try e.start(); engine = e; vlog("engine started in \(nowMs() - t0)ms") } catch {
        e.inputNode.removeTap(onBus: 0)
        emit("warn could not start microphone: \(error.localizedDescription)".replacingOccurrences(of: "\n", with: " "))
    }
}
func stopEngineOnly() {
    if let e = engine { e.inputNode.removeTap(onBus: 0); e.stop(); engine = nil }
}

var outPath = ""
func stopRecAndWriteWav() {
    stopEngineOnly()
    sampleLock.lock(); let s = samples; samples.removeAll(); sampleLock.unlock()
    vlog("stop samples=\(s.count) seconds=\(engineRate > 0 ? String(format: "%.2f", Double(s.count) / engineRate) : "0")")
    do { try writeWav16k(samples: s, rate: engineRate, to: URL(fileURLWithPath: outPath)) }
    catch { emit("warn could not write wav: \(error.localizedDescription)".replacingOccurrences(of: "\n", with: " ")) }
}

// MARK: key tables
let modMasks: [Int64: UInt64] = [55: 0x08, 54: 0x10, 56: 0x02, 60: 0x04, 58: 0x20, 61: 0x40, 59: 0x01, 62: 0x2000, 63: CGEventFlags.maskSecondaryFn.rawValue]
var K = Set<Int64>()
var down = Set<Int64>()
var swallowed = Set<Int64>()
var machine: HoldMachine!
var uiRec = false
var tap: CFMachPort?
var tapInUse = false

// Event-driven re-sync of modifier keys in K from the flags carried by every event (no permission-dependent API).
// Fn (63) is only trusted on flagsChanged; arrow/F-keys carry the fn flag without fn being held.
func resync(K: Set<Int64>, down: Set<Int64>, flags: UInt64, type: CGEventType) -> Set<Int64> {
    var d = down
    guard type == .flagsChanged || type == .keyDown || type == .keyUp else { return d }
    for k in K {
        guard let m = modMasks[k] else { continue }
        if k == 63 && type != .flagsChanged { continue }
        if flags & m != 0 { d.insert(k) } else { d.remove(k) }
    }
    return d
}

func physicalDown(_ kc: Int64) -> Bool {
    if kc == 63 { return CGEventSource.flagsState(.combinedSessionState).contains(.maskSecondaryFn) }
    return CGEventSource.keyState(.combinedSessionState, key: CGKeyCode(kc))
}

let tapCallback: CGEventTapCallBack = { _, type, event, _ in
    if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
        if let t = tap { CGEvent.tapEnable(tap: t, enable: true) }
        return Unmanaged.passUnretained(event)
    }
    if event.getIntegerValueField(.eventSourceUserData) == SYNTH_TAG { return Unmanaged.passUnretained(event) }
    var kc = event.getIntegerValueField(.keyboardEventKeycode)
    if kc == 179 { kc = 63 }
    let nd = resync(K: K, down: down, flags: event.flags.rawValue, type: type)
    if nd != down {
        down = nd
        let a = K.isSubset(of: nd)
        DispatchQueue.main.async { machine.update(a) }
    }
    if !K.contains(kc) { return Unmanaged.passUnretained(event) }
    var swallow = false
    switch type {
    case .keyDown:
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 {
            swallow = swallowed.contains(kc)
        } else {
            down.insert(kc)
            if modMasks[kc] == nil && K.subtracting([kc]).isSubset(of: down) { swallowed.insert(kc); swallow = true }
        }
    case .keyUp:
        down.remove(kc)
        if swallowed.remove(kc) != nil { swallow = true }
    case .flagsChanged:
        if let m = modMasks[kc] {
            if event.flags.rawValue & m != 0 { down.insert(kc) } else { down.remove(kc) }
            if kc == 63 { swallow = true }
        }
    default: break
    }
    let active = K.isSubset(of: down)
    DispatchQueue.main.async { machine.update(active) }
    return swallow ? nil : Unmanaged.passUnretained(event)
}

var pollTimer: Timer?
var axTimer: Timer?

func startPolling() {
    if pollTimer != nil { return }
    pollTimer = Timer.scheduledTimer(withTimeInterval: 0.005, repeats: true) { _ in
        machine.update(!K.isEmpty && K.allSatisfy { physicalDown($0) })
    }
    RunLoop.main.add(pollTimer!, forMode: .common)
}
func stopPolling() { pollTimer?.invalidate(); pollTimer = nil }

func createTap() -> Bool {
    let mask: CGEventMask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue) | (1 << CGEventType.flagsChanged.rawValue)
    guard let t = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .defaultTap, eventsOfInterest: mask, callback: tapCallback, userInfo: nil) else { return false }
    tap = t
    let src = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, t, 0)
    CFRunLoopAddSource(CFRunLoopGetMain(), src, .commonModes)
    CGEvent.tapEnable(tap: t, enable: true)
    tapInUse = true
    return true
}

func axTrusted(prompt: Bool) -> Bool {
    if prompt && !noPrompt {
        let opts = ["AXTrustedCheckOptionPrompt": true] as CFDictionary
        return AXIsProcessTrustedWithOptions(opts)
    }
    return AXIsProcessTrusted()
}

func setupKeys() {
    if axTrusted(prompt: true) {
        emit("perm|accessibility|ok")
        if !createTap() { emit("hookfail"); startPolling() }
    } else {
        emit("perm|accessibility|missing"); emit("hookfail")
        startPolling()
        axTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { t in
            if AXIsProcessTrusted() {
                stopPolling()
                if createTap() { t.invalidate(); axTimer = nil; emit("perm|accessibility|ok") }
                else { emit("hookfail"); startPolling(); t.invalidate(); axTimer = nil }
            }
        }
        RunLoop.main.add(axTimer!, forMode: .common)
    }
}

// MARK: synthetic keys
func postKey(_ code: CGKeyCode, flags: CGEventFlags = []) {
    let src = CGEventSource(stateID: .hidSystemState)
    for d in [true, false] {
        guard let ev = CGEvent(keyboardEventSource: src, virtualKey: code, keyDown: d) else { continue }
        ev.flags = flags
        ev.setIntegerValueField(.eventSourceUserData, value: SYNTH_TAG)
        ev.post(tap: .cghidEventTap)
    }
}

func handle(_ line: String) {
    if line.hasPrefix("P:") {
        let path = String(line.dropFirst(2))
        vlog("cmd paste")
        do {
            let text = try String(contentsOfFile: path, encoding: .utf8)
            let pb = NSPasteboard.general
            pb.clearContents(); pb.setString(text, forType: .string)
            if !AXIsProcessTrusted() { emit("pasteerr Accessibility is off. Your text is on the clipboard, press Cmd+V."); return }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) { postKey(9, flags: .maskCommand); emit("pasted") }
        } catch { emit("pasteerr \(error.localizedDescription)".replacingOccurrences(of: "\n", with: " ")) }
    } else if line == "K:enter" {
        vlog("cmd enter"); postKey(36); emit("entered")
    } else if line == "C:" {
        vlog("cmd copy-selection")
        let pb = NSPasteboard.general
        pb.clearContents(); pb.setString(" ", forType: .string)
        postKey(8, flags: .maskCommand)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) {
            var s = NSPasteboard.general.string(forType: .string)
            if s == nil || s == " " { s = "" }
            vlog("selection len=\(s!.utf8.count)")
            emit("sel|" + Data(s!.utf8).base64EncodedString())
        }
    } else if line.hasPrefix("S:") {
        uiRec = String(line.dropFirst(2)) == "rec"
    }
}

// MARK: overlay
final class PillView: NSView {
    override var isFlipped: Bool { true }
    var lv = [CGFloat](repeating: 0, count: 9)
    var rec = false
    override func draw(_ dirtyRect: NSRect) {
        let dark = NSColor(srgbRed: 17/255, green: 17/255, blue: 16/255, alpha: 1)
        let pink = NSColor(srgbRed: 1, green: 46/255, blue: 147/255, alpha: 1)
        dark.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 21, yRadius: 21).fill()
        pink.setFill()
        NSBezierPath(ovalIn: NSRect(x: 12, y: 8, width: 26, height: 26)).fill()
        dark.setStroke()
        let hs: [CGFloat] = [4, 8, 11, 7, 3]
        for (i, h) in hs.enumerated() {
            let p = NSBezierPath(); p.lineWidth = 2.6; p.lineCapStyle = .round
            let x = 18 + CGFloat(i) * 3.5
            p.move(to: NSPoint(x: x, y: 21 - h)); p.line(to: NSPoint(x: x, y: 21 + h)); p.stroke()
        }
        (rec ? pink : NSColor(srgbRed: 150/255, green: 150/255, blue: 145/255, alpha: 1)).setStroke()
        for i in 0..<9 {
            let hh = 2 + lv[i] * 15
            let p = NSBezierPath(); p.lineWidth = 5; p.lineCapStyle = .round
            let x = 58 + CGFloat(i) * 10
            p.move(to: NSPoint(x: x, y: 21 - hh)); p.line(to: NSPoint(x: x, y: 21 + hh)); p.stroke()
        }
    }
}

var panel: NSPanel!
var pill: PillView!
var overlayT: Double = 0
var overlayVisible = false

func setupOverlay() {
    panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 152, height: 42), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    panel.level = .statusBar
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = true
    panel.ignoresMouseEvents = true
    panel.hidesOnDeactivate = false
    panel.isReleasedWhenClosed = false
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
    pill = PillView(frame: NSRect(x: 0, y: 0, width: 152, height: 42))
    panel.contentView = pill
    let t = Timer.scheduledTimer(withTimeInterval: 0.033, repeats: true) { _ in overlayTick() }
    RunLoop.main.add(t, forMode: .common)
}

func positionPanel() {
    let m = NSEvent.mouseLocation
    let scr = NSScreen.screens.first(where: { NSMouseInRect(m, $0.frame, false) }) ?? NSScreen.main
    guard let vf = scr?.visibleFrame else { return }
    panel.setFrameOrigin(NSPoint(x: vf.midX - 76, y: vf.minY + 28))
}

func overlayTick() {
    let holdRec = recording
    let shown = holdRec || uiRec
    if shown {
        var v: CGFloat
        if holdRec {
            sampleLock.lock(); let p = peak; peak = 0; sampleLock.unlock()
            v = min(1, CGFloat(p).squareRoot() * 1.5)
        } else {
            overlayT += 1
            v = 0.05 + 0.12 * abs(sin(CGFloat(overlayT) * 0.35))
        }
        pill.lv.removeFirst(); pill.lv.append(v)
        pill.rec = true
        if !overlayVisible { panel.alphaValue = 0; positionPanel(); panel.orderFrontRegardless(); overlayVisible = true }
        if panel.alphaValue < 1 { panel.alphaValue = min(1, panel.alphaValue + 0.34) }
        pill.needsDisplay = true
    } else if overlayVisible {
        panel.orderOut(nil); overlayVisible = false
        pill.lv = [CGFloat](repeating: 0, count: 9)
    }
}

// MARK: selftest
func selftest() -> Int32 {
    quietOutput = true
    var failed = false
    func pass(_ n: String) { print("PASS \(n)") }
    func fail(_ n: String, _ w: String) { print("FAIL \(n): \(w)"); failed = true }
    func le32(_ d: Data, _ o: Int) -> UInt32 { UInt32(d[o]) | UInt32(d[o+1]) << 8 | UInt32(d[o+2]) << 16 | UInt32(d[o+3]) << 24 }
    func le16(_ d: Data, _ o: Int) -> UInt16 { UInt16(d[o]) | UInt16(d[o+1]) << 8 }

    let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("voxa-selftest-\(getpid()).wav")
    defer { try? FileManager.default.removeItem(at: tmp) }
    do {
        let rate = 48000.0
        let s = (0..<48000).map { Float(sin(2 * Double.pi * 440 * Double($0) / rate)) * 0.8 }
        try writeWav16k(samples: s, rate: rate, to: tmp)
        let d = try Data(contentsOf: tmp)
        var why = [String]()
        if abs(d.count - (44 + 32000)) > 64 { why.append("size \(d.count)") }
        if d.count >= 44 {
            if String(data: d[0..<4], encoding: .ascii) != "RIFF" || String(data: d[8..<12], encoding: .ascii) != "WAVE" || String(data: d[12..<16], encoding: .ascii) != "fmt " || String(data: d[36..<40], encoding: .ascii) != "data" { why.append("tags") }
            if le32(d, 16) != 16 || le16(d, 20) != 1 || le16(d, 22) != 1 || le32(d, 24) != 16000 || le32(d, 28) != 32000 || le16(d, 32) != 2 || le16(d, 34) != 16 { why.append("fmt fields") }
            if Int(le32(d, 40)) != d.count - 44 || Int(le32(d, 4)) != d.count - 8 { why.append("length fields") }
            var mx = 0
            var o = 44
            while o + 1 < d.count { mx = max(mx, abs(Int(Int16(bitPattern: le16(d, o))))); o += 2 }
            if mx <= 10000 { why.append("peak \(mx)") }
        } else { why.append("too short") }
        why.isEmpty ? pass("wav") : fail("wav", why.joined(separator: ", "))
    } catch { fail("wav", "\(error)") }

    do {
        try writeWav16k(samples: [], rate: 48000, to: tmp)
        let n = try Data(contentsOf: tmp).count
        n == 44 ? pass("wav-empty") : fail("wav-empty", "size \(n)")
    } catch { fail("wav-empty", "\(error)") }

    func mk(lock: Bool) -> (HoldMachine, () -> Int, (Int) -> Void) {
        var t = 0, fins = 0
        let m = HoldMachine(lock: lock, now: { t }, startRec: {}, fin: { fins += 1 })
        return (m, { fins }, { t = $0 })
    }
    do {
        let (m, f, setT) = mk(lock: true)
        setT(0); m.update(true); setT(1000); m.update(false)
        f() == 1 && !m.on ? pass("hold") : fail("hold", "fins=\(f()) on=\(m.on)")
    }
    do {
        let (m, f, setT) = mk(lock: true)
        setT(0); m.update(true); setT(100); m.update(false)
        f() == 1 ? pass("tap-ignored") : fail("tap-ignored", "fins=\(f())")
    }
    do {
        let (m, f, setT) = mk(lock: true)
        setT(0); m.update(true); setT(100); m.update(false); setT(300); m.update(true); setT(400); m.update(false)
        var why = [String]()
        if !m.locked { why.append("not locked") }
        if f() != 1 { why.append("fins=\(f()) after lock, want 1") }
        setT(5000); m.update(true); setT(5100); m.update(false)
        if f() != 2 { why.append("fins=\(f()) after stop, want 2") }
        if m.locked { why.append("still locked") }
        why.isEmpty ? pass("double-tap-lock") : fail("double-tap-lock", why.joined(separator: ", "))
    }
    do {
        let (m, f, setT) = mk(lock: false)
        setT(0); m.update(true); setT(100); m.update(false); setT(300); m.update(true); setT(400); m.update(false)
        f() == 2 && !m.locked ? pass("double-tap-nolock") : fail("double-tap-nolock", "fins=\(f()) locked=\(m.locked)")
    }
    do {
        let (m, f, setT) = mk(lock: true)
        setT(0); m.update(true); setT(100); m.update(false); setT(300); m.update(true); setT(400); m.update(false)
        let before = f()
        setT(300 + 600001); m.tick()
        before == 1 && f() == 2 && !m.locked ? pass("lock-timeout") : fail("lock-timeout", "before=\(before) after=\(f()) locked=\(m.locked)")
    }
    do {
        let o: Int64 = 61, fn: Int64 = 63
        let optMask = modMasks[o]!, fnMask = modMasks[fn]!
        var why = [String]()
        if resync(K: [o], down: [o], flags: 0, type: .flagsChanged) != [] { why.append("opt flagsChanged release") }
        if resync(K: [o], down: [o], flags: 0, type: .keyDown) != [] { why.append("opt keyDown release") }
        if resync(K: [o], down: [], flags: optMask, type: .keyUp) != [o] { why.append("opt press") }
        if resync(K: [fn], down: [fn], flags: 0, type: .flagsChanged) != [] { why.append("fn flagsChanged release") }
        if resync(K: [fn], down: [], flags: fnMask, type: .flagsChanged) != [fn] { why.append("fn flagsChanged press") }
        if resync(K: [fn], down: [], flags: fnMask, type: .keyDown) != [] { why.append("fn must not set from keyDown") }
        if resync(K: [fn], down: [fn], flags: 0, type: .keyDown) != [fn] { why.append("fn must not clear from keyDown") }
        if resync(K: [o], down: [o], flags: 0, type: .mouseMoved) != [o] { why.append("other type") }
        why.isEmpty ? pass("resync") : fail("resync", why.joined(separator: ", "))
    }
    return failed ? 1 : 0
}

// MARK: main
func parseArgs() -> [String: String] {
    var r = [String: String]()
    var a = Array(CommandLine.arguments.dropFirst())
    while !a.isEmpty {
        let k = a.removeFirst()
        if k.hasPrefix("--"), !a.isEmpty, k != "--selftest" { r[k] = a.removeFirst() } else { r[k] = "" }
    }
    return r
}

setvbuf(stdout, nil, _IOLBF, 0)
signal(SIGPIPE, SIG_IGN)
let args = parseArgs()
if args["--selftest"] != nil { exit(selftest()) }

K = Set((args["--keys"] ?? "").split(separator: ",").compactMap { Int64($0.trimmingCharacters(in: .whitespaces)) })
outPath = args["--out"] ?? NSTemporaryDirectory() + "voxa-hold.wav"
if let lp = args["--log"], !lp.isEmpty { openLog(lp) }
let micName = args["--mic"] ?? "default"
let lockOn = (args["--lock"] ?? "1") != "0"

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

machine = HoldMachine(lock: lockOn, now: nowMs, startRec: {
    recording = true; startMic()
}, fin: {
    recording = false
    stopRecAndWriteWav()
    emit("SAVED")
})

switch AVCaptureDevice.authorizationStatus(for: .audio) {
case .notDetermined:
    if !noPrompt { AVCaptureDevice.requestAccess(for: .audio) { _ in } }
case .denied, .restricted:
    emit("perm|microphone|denied")
    emit("warn microphone access is off. Allow Voxa in System Settings › Privacy & Security › Microphone")
default: break
}

let devs = inputDevices()
for (i, d) in devs.enumerated() { emit("mic|\(i)|\(d.name)") }
if micName != "default" && !micName.isEmpty {
    if let d = devs.first(where: { $0.name == micName }) { chosenDevice = d.id }
    else { emit("warn selected microphone not found, using default") }
}

setupOverlay()
setupKeys()
vlog("startup ax=\(AXIsProcessTrusted()) tap=\(tap != nil) keys=\(K.sorted()) lock=\(lockOn) mic=\(micName) devices=\(devs.count) micAuth=\(AVCaptureDevice.authorizationStatus(for: .audio).rawValue)")
let tickT = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in machine.tick() }
RunLoop.main.add(tickT, forMode: .common)
emit("ready")

Thread.detachNewThread {
    while let line = readLine() { DispatchQueue.main.async { handle(line) } }
    exit(0)
}
app.run()
