const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const indexPath = path.join(__dirname, '..', 'index.html');
const html = fs.readFileSync(indexPath, 'utf8');

function processingApi() {
  const start = html.indexOf('/* ---------- processing ---------- */');
  const end = html.indexOf('async function paste(text)', start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);

  const context = {
    st: {
      cfg: { autoPaste: false, engine: 'local', notify: false },
      dict: [],
      snips: [],
      hist: []
    },
    full: false,
    phase: 'idle',
    watcher: null,
    performance: { now: () => 0 },
    words: value => (value.trim().match(/\S+/g) || []).length,
    save() {},
    renderRecent() {},
    ui() {},
    $(selector) {
      assert.equal(selector, '#live');
      return { textContent: '' };
    }
  };

  vm.runInNewContext(
    html.slice(start, end) + '\nglobalThis.api = { basic, finish, st };',
    context
  );
  return context.api;
}

test('ordinary dictation uses deterministic cleanup without an AI rewrite', async () => {
  const { finish, st } = processingApi();

  await finish('um so send it tomorrow', 1);
  assert.equal(st.hist[0].out, 'So send it tomorrow.');
  assert.equal(Object.hasOwn(st.hist[0], 'mode'), false);
});

test('meaningful discourse phrases are preserved', async () => {
  const { finish, st } = processingApi();

  await finish('I mean it', 1);
  await finish('You know the answer', 1);
  await finish('It is sort of ready', 1);

  assert.equal(st.hist[2].out, 'I mean it.');
  assert.equal(st.hist[1].out, 'You know the answer.');
  assert.equal(st.hist[0].out, 'It is sort of ready.');
});

test('snippet expansions are pasted exactly as configured', async () => {
  const { finish, st } = processingApi();
  st.snips = [{ trigger: 'code snippet', text: 'const x = 42;' }];

  await finish('code snippet', 1);
  await finish('hello code snippet', 1);

  assert.equal(st.hist[1].out, 'const x = 42;');
  assert.equal(st.hist[0].out, 'Hello const x = 42;');
});

test('snippet triggers take precedence over voice commands and allow punctuation', async () => {
  const { finish, st } = processingApi();
  st.snips = [
    { trigger: 'new line', text: 'line break' },
    { trigger: 'press enter', text: 'enter key' },
    { trigger: 'code.', text: 'const x = 42;' }
  ];

  await finish('say new line now', 1);
  await finish('say press enter', 1);
  await finish('code.', 1);
  await finish('code.js', 1);

  assert.equal(st.hist[3].out, 'Say line break now.');
  assert.equal(st.hist[2].out, 'Say enter key');
  assert.equal(st.hist[1].out, 'const x = 42;');
  assert.equal(st.hist[0].out, 'Code.js.');
});

test('corrections and spoken lists are not rewritten by a style prompt', async () => {
  const { finish, st } = processingApi();

  await finish('Coffee at 2, actually 3', 1);
  await finish('one eggs two milk three bread', 1);

  assert.equal(st.hist[1].out, 'Coffee at 2, actually 3.');
  assert.equal(st.hist[0].out, 'One eggs two milk three bread.');
});

test('voice newline commands still work with deterministic cleanup', async () => {
  const { finish, st } = processingApi();

  await finish('hello new line world', 1);
  await finish('new line hello', 1);
  await finish('new paragraph hello', 1);

  assert.equal(st.hist[2].out, 'Hello\nWorld.');
  assert.equal(st.hist[1].out, '\nHello.');
  assert.equal(st.hist[0].out, '\n\nHello.');
});

test('legacy prompt and style settings are discarded when loading saved data', async () => {
  const storageStart = html.indexOf('/* ---------- storage ---------- */');
  const storageEnd = html.indexOf('/* ---------- UI ---------- */', storageStart);
  assert.notEqual(storageStart, -1);
  assert.notEqual(storageEnd, -1);

  const context = {
    st: { cfg: { engine: 'groq' }, hist: [] },
    full: false,
    localStorage: {
      getItem: () => JSON.stringify({
        cfg: { mode: 'email', aiClean: true, custom: 'old prompt', wake: 'Voxa' }
      })
    }
  };
  vm.runInNewContext(
    html.slice(storageStart, storageEnd) + '\nglobalThis.load = load;',
    context
  );

  await context.load();
  for (const setting of ['mode', 'aiClean', 'custom', 'wake']) {
    assert.equal(Object.hasOwn(context.st.cfg, setting), false);
  }
});

test('style, cleanup-prompt, and command-mode controls are absent from the UI', () => {
  assert.doesNotMatch(html, /data-mode|id="v-style"|id="aiClean"|id="customTxt"|id="wake"/);
  assert.doesNotMatch(html, /Command Mode|AI prompt|Backtrack|Smart lists|chat\/completions/);
});

test('renderer script remains syntactically valid', () => {
  const match = html.match(/<script>\s*([\s\S]*?)\s*<\/script>/);
  assert.ok(match);
  assert.doesNotThrow(() => new vm.Script(match[1]));
});
