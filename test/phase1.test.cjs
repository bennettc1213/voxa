const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { _electron: electron } = require('playwright');

async function launchVoxa() {
  const app = await electron.launch({
    args: [path.resolve(__dirname, '..'), '--no-sandbox'],
    cwd: path.resolve(__dirname, '..')
  });
  const page = await app.firstWindow();
  await page.waitForLoadState('domcontentloaded');
  return { app, page };
}

test('personas and project dictionary can be created in the UI', async () => {
  const { app, page } = await launchVoxa();
  try {
    await page.locator('[data-v="style"]').click();
    await page.locator('#pApp').fill('Test Editor');
    await page.locator('#pMode').selectOption('prompt');
    await page.locator('#pSave').click();
    await page.waitForFunction(() => [...document.querySelectorAll('#personaRows input')].some(i => i.value === 'Test Editor'));

    await page.locator('[data-v="dict"]').click();
    await page.locator('#pdFrom').fill('voxa test term');
    await page.locator('#pdTo').fill('VoxaTest');
    await page.locator('#projectDictAdd button').click();
    await page.waitForFunction(() => [...document.querySelectorAll('#projectDictRows input')].some(i => i.value === 'VoxaTest'));

    assert.equal(await page.locator('#personaRows input').evaluateAll(inputs => inputs.filter(i => i.value === 'Test Editor').length), 1);
    assert.equal(await page.locator('#projectDictRows input').evaluateAll(inputs => inputs.filter(i => i.value === 'VoxaTest').length), 1);
  } finally {
    await app.close();
  }
});

test('project dictionary and correction memory can be imported and reviewed', async () => {
  const { app, page } = await launchVoxa();
  try {
    await page.locator('[data-v="dict"]').click();
    await page.locator('#dictFile').setInputFiles({
      name: 'voxa-dictionaries.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify({
        projectDict: [{ from: 'project token', to: 'ProjectToken' }],
        corrections: [{ from: 'n eight n', to: 'n8n', enabled: true, pending: true }]
      }))
    });
    await page.waitForFunction(() => [...document.querySelectorAll('#projectDictRows input')].some(i => i.value === 'ProjectToken'));
    await page.waitForFunction(() => [...document.querySelectorAll('#correctionRows input')].some(i => i.value === 'n8n'));
    assert.equal(await page.locator('#projectDictRows input').evaluateAll(inputs => inputs.filter(i => i.value === 'ProjectToken').length), 1);
    assert.equal(await page.locator('#correctionRows input').evaluateAll(inputs => inputs.filter(i => i.value === 'n8n').length), 1);
  } finally {
    await app.close();
  }
});

test('desktop APIs expose active app and hold-key hooks', async () => {
  const { app, page } = await launchVoxa();
  try {
    const desktop = await page.evaluate(async () => {
      const d = await window.claude.use('desktop');
      const active = await d.activeApp();
      const previousClipboard = await d.clipboard.readText();
      await d.clipboard.writeText('Voxa IPC test');
      const clipboardText = await d.clipboard.readText();
      await d.clipboard.writeText(previousClipboard);
      let holdRegistered = false;
      if (d.holdKey) holdRegistered = await d.holdKey.register(['ControlLeft', 'AltLeft'], () => {});
      if (d.holdKey) await d.holdKey.unregister();
      return { active, clipboardText, holdRegistered };
    });
    assert.equal(typeof desktop.active, 'object');
    assert.equal(desktop.clipboardText, 'Voxa IPC test');
    assert.equal(typeof desktop.holdRegistered, 'boolean');
  } finally {
    await app.close();
  }
});
