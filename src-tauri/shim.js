// Gives index.html the same window.claude.use('desktop') API that preload.js gives it under Electron.
(() => {
  const inv = (c, a) => window.__TAURI__.core.invoke(c, a);
  const ok = () => true, noop = async () => true;
  const desktop = {
    fs: {
      readFile: p => inv('read_text', { path: p }),
      writeFile: (p, d) => inv('write_text', { path: p, data: String(d) }).then(ok),
      stat: p => inv('stat_size', { path: p }).then(size => ({ size })),
      mkdir: p => inv('mkdir', { path: p }).then(ok),
      rm: p => inv('rm', { path: p }).then(ok)
    },
    childProcess: {
      exec: (cmd, o) => inv('exec', { cmd, timeoutMs: (o && o.timeout) || 60000 }).then(([stdout, stderr, code]) => ({ stdout, stderr, code }))
    },
    os: { platform: async () => 'darwin', homedir: () => window.__TAURI__.path.homeDir() },
    shell: { openPath: p => inv('open_path', { path: p }).then(ok) },
    permissions: { state: async k => (k ? 'denied' : { 'full-access': 'granted' }), request: noop, manage: noop },
    window: { show: () => inv('show_main'), setOptions: noop },
    app: { dock: { setIcon: noop } },
    Menu: { setApplicationMenu: noop },
    install: { state: async () => 'installed', open: noop, request: noop }
  };
  window.claude = { use: async name => { if (name === 'desktop') return desktop; throw new Error('not available'); } };
})();
