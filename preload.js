const { ipcRenderer: ipc } = require('electron');
const inv = (c, ...a) => ipc.invoke(c, ...a);
const handlers = new Map();
let globalToggleHandler = null;
let holdKeyHandler = null;
ipc.on('proc', (_, id, ch, v) => { const h = handlers.get(id); if (!h) return; (h[ch] || []).forEach(f => { try { f(v); } catch (e) { console.error(e); } }); if (ch === 'exit') handlers.delete(id); });
ipc.on('voxa:toggle', () => { if (globalToggleHandler) globalToggleHandler(); });
ipc.on('voxa:hold', (_, state) => { if (holdKeyHandler) holdKeyHandler(state); });
function mk(id) {
  const h = { stdout: [], stderr: [], error: [], exit: [] }; handlers.set(id, h);
  const em = ch => ({ on: (ev, f) => { if (ev === 'data') h[ch].push(f); } });
  return {
    pid: id, stdout: em('stdout'), stderr: em('stderr'),
    stdin: { write: d => inv('proc.write', id, d) },
    on: (ev, f) => { if (h[ev]) h[ev].push(f); },
    kill: () => inv('proc.kill', id)
  };
}
const noop = async () => true;
const desktop = {
  fs: { readFile: (p, e) => inv('fs.readFile', p, e), writeFile: (p, d, e) => inv('fs.writeFile', p, d, e), stat: p => inv('fs.stat', p), mkdir: (p, o) => inv('fs.mkdir', p, o), rm: (p, o) => inv('fs.rm', p, o) },
  childProcess: {
    exec: (c, o) => inv('exec', c, o),
    spawn: (c, a) => { const h = { stdout: [], stderr: [], error: [], exit: [] }; const pend = inv('spawn', c, a).then(id => { handlers.set(id, h); return id; });
      return { stdout: { on: (e, f) => e === 'data' && h.stdout.push(f) }, stderr: { on: (e, f) => e === 'data' && h.stderr.push(f) },
        stdin: { write: async d => inv('proc.write', await pend, d) }, on: (ev, f) => h[ev] && h[ev].push(f), kill: async () => inv('proc.kill', await pend) }; }
  },
  os: { platform: () => inv('os.platform'), homedir: () => inv('os.homedir') },
  activeApp: () => inv('active-app'),
  shell: { openPath: p => inv('shell.openPath', p) },
  clipboard: { readText: () => inv('clipboard.readText'), writeText: text => inv('clipboard.writeText', text) },
  permissions: { state: async k => (k ? 'denied' : { 'full-access': 'granted' }), request: noop, manage: noop },
  window: { show: () => inv('win.show'), setOptions: noop },
  globalShortcut: {
    register: (accelerator, fn) => {
      globalToggleHandler = fn || null;
      return inv('global-shortcut.register', accelerator);
    },
    unregister: accelerator => {
      globalToggleHandler = null;
      return inv('global-shortcut.unregister', accelerator);
    }
  },
  holdKey: {
    register: (codes, fn) => { holdKeyHandler=fn||null; return inv('hold-key.register', codes); },
    unregister: () => { holdKeyHandler=null; return inv('hold-key.unregister'); }
  },
  app: { dock: { setIcon: noop } },
  Menu: { setApplicationMenu: noop },
  install: { state: async () => 'installed', open: noop, request: noop }
};
window.claude = { use: async name => { if (name === 'desktop') return desktop; throw new Error('not available'); } };
