const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');

(async () => {
  const root = path.resolve(__dirname, '..');
  const html = await fs.readFile(path.join(root, 'index.html'), 'utf8');
  new vm.Script(html.split('<script>').at(-1).split('</script>')[0]);
  const start = html.indexOf('const HOLD_PS=') + 'const HOLD_PS='.length;
  const end = html.indexOf(String.fromCharCode(96), start + 1) + 1;
  const script = vm.runInNewContext(html.slice(start, end));
  const folder = await fs.mkdtemp(path.join(os.tmpdir(), 'voxa-watch-test-'));
  await fs.writeFile(path.join(folder, 'hold.ps1'), script);
  await fs.copyFile(path.join(root, 'capture.cs'), path.join(folder, 'capture.cs'));
  const child = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass',
    '-File', path.join(folder, 'hold.ps1'), '-Keys', '135', '-Out', path.join(folder, 'hold.wav'),
    '-Flag', path.join(folder, 'state.flag'), '-Mic', 'default', '-Lock', '1'], { windowsHide: true });
  const lines = [];
  let buffer = '', errors = '';
  child.stdout.on('data', chunk => {
    buffer += chunk;
    let end;
    while ((end = buffer.indexOf('\n')) >= 0) {
      lines.push(buffer.slice(0, end).trim());
      buffer = buffer.slice(end + 1);
    }
  });
  child.stderr.on('data', chunk => { errors += chunk; });
  async function waitFor(match, from = 0) {
    const deadline = Date.now() + 12000;
    while (Date.now() < deadline) {
      const result = lines.slice(from).find(match);
      if (result) return result;
      if (errors || lines.slice(from).some(line => line.startsWith('recorderr|'))) {
        throw Error(errors || lines.find(line => line.startsWith('recorderr|')));
      }
      await new Promise(resolve => setTimeout(resolve, 20));
    }
    throw Error('Watcher timed out. ' + errors + ' Recent events: ' + lines.slice(-5).join(', '));
  }
  try {
    await waitFor(line => line === 'ready');
    for (let cycle = 0; cycle < 5; cycle++) {
      const mark = lines.length;
      child.stdin.write('MODE:idle\nSTART\nCANCEL\n');
      await waitFor(line => line === 'CANCELLED', mark);
      assert.equal(lines.slice(mark).filter(line => line === 'DOWN').length, 1);
    }
    let mark = lines.length;
    child.stdin.write('MODE:idle\nSTART\n');
    await waitFor(line => line === 'DOWN', mark);
    await waitFor(line => line.startsWith('audio|'), mark);
    await new Promise(resolve => setTimeout(resolve, 350));
    child.stdin.write('FINISH\nFINISH\n');
    await waitFor(line => line === 'SAVED', mark);
    const wav = await fs.readFile(path.join(folder, 'hold.wav'));
    assert.equal(wav.toString('ascii', 0, 4), 'RIFF');
    assert.equal(wav.readUInt32LE(40), wav.length - 44);
    const expected = Number(lines.slice(mark).find(line => line.startsWith('audio|')).slice(6));
    let square = 0;
    for (let offset = 44; offset < 44 + 1024; offset += 2) {
      square += (wav.readInt16LE(offset) / 32768) ** 2;
    }
    assert.ok(Math.abs(Math.sqrt(square / 512) - expected) < 0.000002,
      'IPC amplitude must match the samples saved in the WAV');
    assert.equal(lines.slice(mark).filter(line => line === 'SAVED').length, 1);
    mark = lines.length;
    child.stdin.write('START\n');
    await new Promise(resolve => setTimeout(resolve, 150));
    assert.ok(!lines.slice(mark).includes('DOWN'), 'Busy recorder must reject another start');
    child.stdin.end();
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error('Watcher did not close when its IPC pipe closed')), 4000);
      child.once('exit', () => { clearTimeout(timer); resolve(); });
    });
    console.log('PASS watcher IPC, five rapid cancellations, confirm idempotence, busy gating, actual PCM amplitude, and process shutdown.');
  } finally {
    child.kill();
    await fs.rm(folder, { recursive: true, force: true });
  }
})().catch(error => { console.error(error.message); process.exitCode = 1; });
