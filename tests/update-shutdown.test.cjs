const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');

const { hasUpdateQuitFlag, isUpdateQuitRequest, secondInstanceAction } = require('../update-shutdown');
const target = 'C:\\Program Files\\Voxa\\Voxa.exe';

test('update quit requests are accepted only for the exact executable path', () => {
  const args = ['Voxa.exe', '--voxa-quit-for-update', '--voxa-target-exe', target];

  assert.equal(hasUpdateQuitFlag(args), true);
  assert.equal(isUpdateQuitRequest(args, 'c:\\program files\\voxa\\voxa.exe'), true);
  assert.equal(isUpdateQuitRequest(args, 'C:\\OtherVoxa\\Voxa.exe'), false);
  assert.equal(isUpdateQuitRequest(['Voxa.exe', '--voxa-quit-for-update'], target), false);
  assert.equal(isUpdateQuitRequest(['Voxa.exe'], target), false);
  assert.equal(secondInstanceAction(args, target), 'quit');
  assert.equal(secondInstanceAction(args, 'C:\\OtherVoxa\\Voxa.exe'), 'ignore');
  assert.equal(secondInstanceAction(['Voxa.exe'], target), 'show');
});

test('installer shutdown script is packaged with the app', () => {
  const packageJson = require('../package.json');

  assert.ok(packageJson.build.files.includes('update-shutdown.js'));
  assert.equal(packageJson.build.nsis.include, 'build/installer.nsh');
});

if (process.platform === 'win32') {
  test('PowerShell shutdown script parses and allows an absent target process', () => {
    const scriptPath = path.join(__dirname, '..', 'build', 'prepare-update.ps1');
    const targetPath = path.join(os.tmpdir(), `voxa-no-process-${process.pid}`, 'Voxa.exe');
    const command = [
      '$tokens=$null;$errors=$null;',
      '[void][System.Management.Automation.Language.Parser]::ParseFile($env:VOXA_SCRIPT,[ref]$tokens,[ref]$errors);',
      'if($errors.Count){$errors|ForEach-Object{Write-Error $_};exit 1};',
      '& $env:VOXA_SCRIPT -ExecutablePath $env:VOXA_TARGET'
    ].join('');

    execFileSync('powershell.exe', [
      '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', command
    ], {
      env: { ...process.env, VOXA_SCRIPT: scriptPath, VOXA_TARGET: targetPath },
      stdio: 'pipe'
    });
  });
}
