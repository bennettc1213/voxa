# Voxa: free voice dictation for Windows and macOS

**Hold a key. Speak. Let go.** Clean text lands wherever your cursor is.
Use it for essays, code, and talking to your AI. You speak about 3x faster than you type.

## Download

- **Windows:** open the [latest release](../../releases/latest) and download **Voxa-Windows.zip** under *Assets*.
- **macOS:** download [Voxa-Mac.dmg](https://github.com/bennettc1213/voxa/releases/latest/download/Voxa-Mac.dmg) (universal build for Apple Silicon and Intel, macOS 11 Big Sur or later, ~10 MB).

## Features

Hold to talk · Hands-free (double-tap to lock) · Auto clean-up · Backtrack ("2, actually 3") · Smart lists · Voice commands ("new line", "press enter") · Command Mode ("Hey Voxa, make this formal") · Styles · Dictionary · Snippets · Any language · Mic picker · Usage bar

## Setup (2 minutes)

### Windows

1. **Unzip** the download and open `Voxa.exe`.
   If Windows shows a blue warning, click **More info**, then **Run anyway**. It shows because the app isn't code-signed.
2. **Paste a free Groq key** into Settings. Get one at [console.groq.com/keys](https://console.groq.com/keys).
3. **Pick your talk key.** Click the Talk key box and press the key you want. That key stops typing while it's bound, so choose one you never use.
4. **Hold the key, speak, release.** Your text pastes at the blinking cursor in any app.

Closing the window keeps Voxa running in the system tray. Right-click the tray icon to quit.

### macOS

1. **Install:** open `Voxa-Mac.dmg` and drag Voxa to **Applications**.
2. **First launch:** the app is not notarized by Apple, so macOS blocks the first open. Right-click (Control-click) Voxa in Applications → **Open** → **Open**. Alternatively, go to **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.
3. **Grant permissions:**
   - **Microphone:** allow when prompted.
   - **Accessibility:** go to **System Settings → Privacy & Security → Accessibility** and turn on **Voxa** (required to detect the talk key and paste text). If the talk key does nothing, this permission is the reason; after enabling it, quit and reopen Voxa.
4. **Paste a free Groq key** into Settings. Get one at [console.groq.com/keys](https://console.groq.com/keys).
5. **Talk:** hold **Left Control + Left Option**, speak, and release to paste. Double-tap to lock hands-free. You can change the talk key in Settings (`Fn` cannot be used as a talk key).

Voxa lives in the menu bar (icon at the top right) with **Open Voxa** and **Quit**.

## Privacy

Voxa runs locally on your machine. Audio is sent to Groq only to be transcribed, using your own key.

## Build it yourself

The Windows build uses Electron; the macOS build uses Tauri (Rust).

### Windows

```
npm install
npm start          # run
npm run dist       # build (run on Windows)
```

### macOS

Requires Rust (`rustup`), Xcode Command Line Tools, and Node/npm.

```
npm install
npm run mac:dev    # run
npm run mac:dist   # build -> produces dist/Voxa-Mac.dmg
```
