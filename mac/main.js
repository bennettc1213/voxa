const { app, clipboard, ipcMain, powerMonitor, shell, systemPreferences } = require('electron');
const path = require('node:path');
const input = require(app.isPackaged
  ? path.join(process.resourcesPath, 'fn-input.node')
  : './fn-input.node');

module.exports = function setupMac(win, tray) {
  function send(edge) {
    if (!win.isDestroyed()) win.webContents.send('mac.fn', edge);
  }

  function access() {
    const accessibility = systemPreferences.isTrustedAccessibilityClient(false);
    const allowed = accessibility || input.canListen();
    if (!allowed) input.stop();
    return {
      microphone: systemPreferences.getMediaAccessStatus('microphone'),
      listener: allowed && input.listen(send),
      accessibility
    };
  }

  const privacy = 'x-apple.systempreferences:com.apple.preference.security?Privacy_';
  const panes = { listener: 'ListenEvent', accessibility: 'Accessibility', microphone: 'Microphone' };
  ipcMain.handle('mac.access', access);
  ipcMain.handle('mac.allow', async (_, permission) => {
    if (!Object.hasOwn(panes, permission)) throw new Error('Unknown permission');
    if (permission === 'microphone' && access().microphone === 'not-determined') {
      await systemPreferences.askForMediaAccess('microphone');
    } else {
      await shell.openExternal(privacy + panes[permission]);
    }
    return access();
  });
  ipcMain.handle('mac.selection', () => input.selection());
  ipcMain.handle('mac.paste', (_, text, pressEnter) => {
    if (!systemPreferences.isTrustedAccessibilityClient(false)) throw new Error('Allow Accessibility in Settings to paste.');
    if (text) {
      clipboard.writeText(text);
      if (!input.paste()) throw new Error('The paste shortcut could not be sent.');
    }
    if (pressEnter && !input.enter()) throw new Error('The Return key could not be sent.');
    return true;
  });
  ipcMain.on('mac.state', (_, state) => {
    tray.setTitle(state === 'rec' ? 'REC' : state === 'busy' ? '…' : '');
    tray.setToolTip(state === 'rec' ? 'Voxa is listening' : state === 'busy' ? 'Voxa is transcribing' : 'Voxa — hold Fn to dictate');
  });

  function suspend() { input.stop(); send('reset'); }
  powerMonitor.on('suspend', suspend);
  powerMonitor.on('lock-screen', suspend);
  powerMonitor.on('resume', () => send('refresh'));
  powerMonitor.on('unlock-screen', () => send('refresh'));
  app.on('will-quit', () => input.stop());
};
