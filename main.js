const { app, BrowserWindow, Tray, Menu, ipcMain, shell, nativeImage, globalShortcut, clipboard } = require('electron');
const path = require('path'), fs = require('fs'), os = require('os'), cp = require('child_process');
if (!app.requestSingleInstanceLock()) { app.quit(); return; }
let win, tray, quitting = false;
const procs = new Map(); let pid = 0;
let macKeyListener = null;
let macHoldKeys = new Set();

function macKeyName(code){
 const names={ControlLeft:'LEFT CTRL',ControlRight:'RIGHT CTRL',AltLeft:'LEFT ALT',AltRight:'RIGHT ALT',ShiftLeft:'LEFT SHIFT',ShiftRight:'RIGHT SHIFT',MetaLeft:'LEFT META',MetaRight:'RIGHT META',Space:'SPACE',CapsLock:'CAPS LOCK',Tab:'TAB',Enter:'ENTER',Escape:'ESCAPE'};
 if(names[code])return names[code];
 const key=/^Key([A-Z])$/.exec(code);if(key)return key[1];
 const digit=/^Digit(\d)$/.exec(code);if(digit)return digit[1];
 const functionKey=/^F(\d+)$/.exec(code);if(functionKey)return 'F'+functionKey[1];
 return code.toUpperCase();
}

function ensureMacKeyListener(){
 if(process.platform!=='darwin'||macKeyListener)return macKeyListener;
  if(process.arch==='arm64'){
   console.error('macOS hold-key listener is unavailable for arm64 in this build');
   return null;
  }
 try{
  const {GlobalKeyboardListener}=require('node-global-key-listener');
  macKeyListener=new GlobalKeyboardListener();
  macKeyListener.addListener((event,down)=>{
   if(!win||win.isDestroyed())return;
   const held=macHoldKeys.size>0&&[...macHoldKeys].every(name=>!!down[name]);
   win.webContents.send('voxa:hold',held?'DOWN':'UP');
  });
 }catch(error){
  console.error('Could not start macOS key listener:',error);
 }
 return macKeyListener;
}

function show() { if (!win) return; win.show(); win.focus(); }
app.on('second-instance', show);

app.whenReady().then(() => {
  win = new BrowserWindow({
    width: 1040, height: 720, minWidth: 380, minHeight: 560, title: 'Voxa', autoHideMenuBar: true,
    icon: path.join(__dirname, 'tray.png'),
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: false, nodeIntegration: false, sandbox: false }
  });
  win.setMenu(null);
  win.loadFile(path.join(__dirname, 'index.html'));
  win.on('close', e => { if (!quitting) { e.preventDefault(); win.hide(); } });
  tray = new Tray(nativeImage.createFromPath(path.join(__dirname, 'tray.png')));
  tray.setToolTip('Voxa — hold your talk key to dictate');
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: 'Open Voxa', click: show },
    { label: 'Quit', click: () => { quitting = true; app.quit(); } }
  ]));
  tray.on('click', show);
});

app.on('before-quit', () => { quitting = true; for (const p of procs.values()) { try { p.kill(); } catch {} } });
app.on('window-all-closed', () => {});

app.on('activate', () => {
  if (win) show();
});

const norm = p => p.replace(/^~/, os.homedir());
ipcMain.handle('fs.readFile', async (_, p, enc) => { const b = await fs.promises.readFile(norm(p)); return enc ? b.toString('utf8') : new Uint8Array(b); });
ipcMain.handle('fs.writeFile', async (_, p, d, enc) => { await fs.promises.writeFile(norm(p), typeof d === 'string' ? d : Buffer.from(d), enc || undefined); return true; });
ipcMain.handle('fs.stat', async (_, p) => { const s = await fs.promises.stat(norm(p)); return { size: s.size, mtimeMs: s.mtimeMs }; });
ipcMain.handle('fs.mkdir', async (_, p, o) => { await fs.promises.mkdir(norm(p), o); return true; });
ipcMain.handle('fs.rm', async (_, p, o) => { await fs.promises.rm(norm(p), { force: true, ...(o || {}) }); return true; });
ipcMain.handle('os.platform', () => process.platform === 'win32' ? 'win32' : process.platform);
ipcMain.handle('os.homedir', () => os.homedir());
ipcMain.handle('shell.openPath', async (_, p) => { const r = await shell.openPath(norm(p)); if (r) throw new Error(r); return true; });
ipcMain.handle('clipboard.readText', () => clipboard.readText());
ipcMain.handle('clipboard.writeText', (_, text) => { clipboard.writeText(text || ''); return true; });
ipcMain.handle('active-app', () => new Promise(resolve => {
  let cmd;
  if (process.platform === 'darwin') {
    cmd = `osascript -e 'tell application "System Events" to get {name of first application process whose frontmost is true, bundle identifier of first application process whose frontmost is true}'`;
  } else if (process.platform === 'win32') {
    cmd = `powershell -NoProfile -STA -Command "Add-Type @'
using System;using System.Runtime.InteropServices;using System.Diagnostics;
public class A { [DllImport(\"user32.dll\")] public static extern IntPtr GetForegroundWindow(); [DllImport(\"user32.dll\")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p); public static string Run(){uint p;GetWindowThreadProcessId(GetForegroundWindow(),out p);try{return Process.GetProcessById((int)p).ProcessName;}catch{return \"\";}}}
'@; [A]::Run()"`;
  } else {
    resolve({ name: '', id: '' });
    return;
  }
  cp.exec(cmd, { timeout: 5000, windowsHide: true }, (err, stdout) => {
    const value = String(stdout || '').trim();
    if (process.platform === 'darwin') {
      const parts = value.replace(/^{|}$/g, '').split(', ').map(v => v.replace(/^"|"$/g, '').trim());
      resolve({ name: parts[0] || '', id: parts[1] || '' });
    } else {
      resolve({ name: value, id: value.toLower?.() || '' });
    }
  });
}));
ipcMain.handle('win.show', () => { show(); return true; });
ipcMain.handle('global-shortcut.register', (_, accelerator) => {
  if (!accelerator) return false;
  globalShortcut.unregisterAll();
  return globalShortcut.register(accelerator, () => {
    if (win && !win.isDestroyed()) win.webContents.send('voxa:toggle');
  });
});
ipcMain.handle('global-shortcut.unregister', (_, accelerator) => {
  if (accelerator) globalShortcut.unregister(accelerator);
  else globalShortcut.unregisterAll();
  return true;
});
ipcMain.handle('hold-key.register', (_, codes) => {
  macHoldKeys=new Set((codes||[]).map(macKeyName));
  ensureMacKeyListener();
  return !!macKeyListener;
});
ipcMain.handle('hold-key.unregister', () => {
  macHoldKeys=new Set();
  if(macKeyListener){try{macKeyListener.kill()}catch{}}
  macKeyListener=null;
  return true;
});
ipcMain.handle('exec', (_, cmd, o) => new Promise(res => {
  cp.exec(cmd, { timeout: (o && o.timeout) || 60000, windowsHide: true, maxBuffer: 64 * 1024 * 1024 }, (err, stdout, stderr) => {
    res({ stdout: stdout || '', stderr: stderr || '', code: err ? (typeof err.code === 'number' ? err.code : 1) : 0 });
  });
}));
ipcMain.handle('spawn', (e, cmd, args) => {
  const id = ++pid, wc = e.sender;
  const p = cp.spawn(cmd, args || [], { windowsHide: true });
  procs.set(id, p);
  const send = (ch, v) => { if (!wc.isDestroyed()) wc.send('proc', id, ch, v); };
  p.stdout.setEncoding('utf8'); p.stderr.setEncoding('utf8');
  p.stdout.on('data', c => send('stdout', c)); p.stderr.on('data', c => send('stderr', c));
  p.on('error', er => send('error', er.message));
  p.on('exit', c => { procs.delete(id); send('exit', c); });
  return id;
});
ipcMain.handle('proc.write', (_, id, d) => { const p = procs.get(id); if (p && p.stdin.writable) p.stdin.write(d); return true; });
ipcMain.handle('proc.kill', (_, id) => { const p = procs.get(id); if (p) { try { p.kill(); } catch {} } return true; });
