const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

function createHarness() {
  const html = fs.readFileSync('index.html', 'utf8');
  let script = html.match(/<script>\s*([\s\S]*?)<\/script>/)?.[1];
  assert.ok(script, 'renderer script exists');
  const boot = script.indexOf('(async()=>{await load();bindSettings();');
  assert.notEqual(boot, -1, 'renderer boot block exists');
  script = `${script.slice(0, boot)}
globalThis.api={conflictingKeys,onHold,startWatcher,holdScript:()=>HOLD_PS,state:()=>({cfg:st.cfg,phase,recordingStyle}),resetRecording(){phase='idle';holdSkip=false;recordingStyle=''},setup(desktop){D=desktop;plat='win32';full=true;dir='test';st.cfg.twoBindings=true;st.cfg.mode='clean';st.cfg.holdKeys=['ControlLeft','AltLeft'];st.cfg.holdKeys2=['ShiftLeft','AltLeft']}};
}`;

  const elements = new Map();
  const element = selector => {
    if (!elements.has(selector)) {
      elements.set(selector, {
        textContent: '',
        innerHTML: '',
        hidden: false,
        checked: false,
        disabled: false,
        value: '',
        style: {},
        clientWidth: 100,
        clientHeight: 50,
        classList: { toggle() {} },
        setAttribute() {},
        getContext: () => ({ scale() {}, clearRect() {}, fillRect() {} })
      });
    }
    return elements.get(selector);
  };
  const context = {
    console,
    document: { querySelector: element, querySelectorAll: () => [], addEventListener() {} },
    window: {},
    navigator: {},
    localStorage: { getItem: () => null, setItem() {} },
    ResizeObserver: class { observe() {} },
    setInterval() {},
    setTimeout() { return 1; },
    clearTimeout() {},
    requestAnimationFrame() { return 1; },
    cancelAnimationFrame() {},
    addEventListener() {},
    removeEventListener() {},
    performance: { now: () => 1 },
    devicePixelRatio: 1
  };
  vm.createContext(context);
  vm.runInContext(script, context);
  return { api: context.api, elements };
}

test('conflicting bindings reject duplicates and subsets but allow distinct combos', () => {
  const { api } = createHarness();
  assert.equal(api.conflictingKeys([1, 2], [1, 2]), true);
  assert.equal(api.conflictingKeys([1], [1, 2]), true);
  assert.equal(api.conflictingKeys([1, 2], [1, 3]), false);
});

test('Windows shortcuts map to casual and formal; single mode keeps the Home style', () => {
  const { api } = createHarness();
  api.setup({ fs: { writeFile: async () => {} } });
  api.onHold('DOWN|0', 'unused.wav');
  assert.equal(api.state().recordingStyle, 'chat');
  assert.equal(api.state().phase, 'rec');

  api.resetRecording();
  api.onHold('DOWN|1', 'unused.wav');
  assert.equal(api.state().recordingStyle, 'email');

  api.resetRecording();
  api.state().cfg.twoBindings = false;
  api.state().cfg.mode = 'notes';
  api.onHold('DOWN|1', 'unused.wav');
  assert.equal(api.state().recordingStyle, 'notes');
});

test('enabled second binding is passed to the Windows watcher', async () => {
  const { api } = createHarness();
  let spawnArgs;
  const child = {
    stdout: { on() {} },
    stderr: { on() {} },
    on() {}
  };
  api.setup({
    fs: { writeFile: async () => {} },
    childProcess: { spawn: (_command, args) => { spawnArgs = args; return child; } }
  });
  await api.startWatcher();
  const key2 = spawnArgs.indexOf('-Keys2');
  assert.notEqual(key2, -1);
  assert.equal(spawnArgs[key2 + 1], '160,164');
});

if (process.platform === 'win32') {
  test('generated Windows watcher compiles and dispatches overlapping shortcuts', () => {
    const { api } = createHarness();
    const script = api.holdScript();
    const csharp = script.match(/\$cs=@'\r?\n([\s\S]*?)\r?\n'@/)?.[1];
    assert.ok(csharp, 'keyboard hook source exists');
    const psPath = path.join(os.tmpdir(), `voxa-shortcuts-${process.pid}.ps1`);
    const csPath = path.join(os.tmpdir(), `voxa-shortcuts-${process.pid}.cs`);
    fs.writeFileSync(psPath, script);
    fs.writeFileSync(csPath, `${csharp}
public static class MatchRuntimeChecks {
  public static int[] Run() {
    int[][] bindings = new int[][] { new int[] { 160, 164 }, new int[] { 161, 164 } };
    return new int[] {
      KH.Match(bindings, new int[] { 160, 164 }),
      KH.Match(bindings, new int[] { 161, 164 }),
      KH.Match(bindings, new int[] { 160 }),
      KH.Match(bindings, new int[] { 164 }),
      KH.Match(bindings, new int[] { 160, 161, 164 })
    };
  }
}`);
    try {
      execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command',
        '$tokens=$null;$errors=$null;[void][System.Management.Automation.Language.Parser]::ParseFile($env:VOXA_PS_PATH,[ref]$tokens,[ref]$errors);if($errors.Count){$errors|ForEach-Object{Write-Error $_};exit 1};Add-Type -ReferencedAssemblies System.Windows.Forms -Path $env:VOXA_CS_PATH;$actual=[MatchRuntimeChecks]::Run();if(($actual -join ",") -ne "0,1,-1,-1,0"){throw "Unexpected binding results: $actual"}'
      ], { env: { ...process.env, VOXA_PS_PATH: psPath, VOXA_CS_PATH: csPath }, stdio: 'pipe' });
    } finally {
      fs.rmSync(psPath, { force: true });
      fs.rmSync(csPath, { force: true });
    }
  });
}
