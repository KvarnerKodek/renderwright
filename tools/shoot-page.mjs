import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [url, outDir, widthList = '1280,390'] = process.argv.slice(2);
const chromePath = process.env.RENDERWRIGHT_CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const scheme = process.env.SCHEME ?? 'light';
const scenarios = process.env.SCENARIOS ? JSON.parse(readFileSync(process.env.SCENARIOS, 'utf8')) : null;
const clickText = `(label) => {
  const sel = 'button,[role=tab],summary,a,[role=button]';
  const want = label.trim();
  const hit = [...document.querySelectorAll(sel)].filter((e) => e.getClientRects().length).find((e) => e.innerText.trim().split('\\n')[0].trim() === want || e.innerText.trim() === want);
  if (!hit) return false;
  hit.click();
  return true;
}`;
mkdirSync(outDir, { recursive: true });

const profile = mkdtempSync(join(tmpdir(), 'shoot-'));
const proc = spawn(chromePath, [
  '--headless=new', '--remote-debugging-port=0', '--no-sandbox', `--user-data-dir=${profile}`,
  '--force-device-scale-factor=1', '--force-color-profile=srgb', 'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((resolve) => {
  let err = '';
  proc.stderr.on('data', (d) => {
    err += d;
    const m = err.match(/ws:\/\/\S+/);
    if (m) resolve(m[0]);
  });
});
const ws = new WebSocket(wsUrl);
await new Promise((r) => ws.addEventListener('open', r));
let nextId = 0;
const pending = new Map();
ws.addEventListener('message', (e) => {
  const msg = JSON.parse(e.data);
  if (msg.id === undefined) return;
  const { resolve, reject } = pending.get(msg.id);
  pending.delete(msg.id);
  msg.error ? reject(new Error(JSON.stringify(msg.error))) : resolve(msg.result);
});
const send = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });
const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
const page = (method, params) => send(method, params, sessionId);
const evaluate = async (expression) => {
  const { result, exceptionDetails } = await page('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails));
  return result.value;
};
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

await page('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
const report = {};
for (const width of widthList.split(',').map(Number)) {
  await page('Emulation.setDeviceMetricsOverride', { width, height: 900, deviceScaleFactor: 1, mobile: width < 600 });
  await page('Emulation.setScrollbarsHidden', { hidden: true });
  await page('Page.navigate', { url });
  await evaluate(`new Promise((r) => document.readyState === 'complete' ? r() : addEventListener('load', r))`);
  await pause(1800);
  if (process.env.PROBE) {
    for (const label of (process.env.PROBE_CLICK ?? '').split('|').filter(Boolean)) {
      await evaluate(`(${clickText})(${JSON.stringify(label)})`);
      await pause(500);
    }
    report[width] = await evaluate(process.env.PROBE);
    continue;
  }
  const lines = [];
  const capture = async (name) => {
    const text = await evaluate(`document.body.innerText`);
    const height = await evaluate(`Math.ceil(document.documentElement.scrollHeight)`);
    const overflowX = await evaluate(`document.documentElement.scrollWidth - document.documentElement.clientWidth`);
    const { data } = await page('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width, height: Math.min(height, 12000), scale: 1 } });
    writeFileSync(join(outDir, `${name}.png`), Buffer.from(data, 'base64'));
    writeFileSync(join(outDir, `${name}.txt`), text);
    lines.push({ name, height, overflowX, chars: text.length });
  };
  if (scenarios) {
    for (const scenario of scenarios) {
      await page('Page.navigate', { url });
      await evaluate(`new Promise((r) => document.readyState === 'complete' ? r() : addEventListener('load', r))`);
      await pause(1800);
      const missed = [];
      for (const label of scenario.clicks) {
        const ok = await evaluate(`(${clickText})(${JSON.stringify(label)})`);
        if (!ok) missed.push(label);
        await pause(350);
      }
      await capture(`${width}-${scenario.name}`);
      if (missed.length) lines[lines.length - 1].missed = missed;
    }
  } else {
    const tabs = await evaluate(`[...document.querySelectorAll('[role="tab"]')].map((t, i) => ({i, text: t.innerText.trim()}))`);
    const states = tabs.length ? tabs : [{ i: -1, text: 'page' }];
    for (const state of states) {
      if (state.i >= 0) {
        await evaluate(`document.querySelectorAll('[role="tab"]')[${state.i}].click()`);
        await pause(500);
      }
      await capture(`${width}-${String(state.i + 1).padStart(2, '0')}-${state.text.replace(/[^a-z0-9]+/gi, '_').slice(0, 24)}`);
    }
  }
  const opened = await evaluate(`document.querySelectorAll('details').length`);
  report[width] = { states: lines, details: opened };
}
if (!process.env.PROBE) writeFileSync(join(outDir, 'report.json'), JSON.stringify(report, null, 2));
ws.close();
proc.kill();
await new Promise((r) => proc.once('exit', r));
rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
process.stdout.write(JSON.stringify(report) + '\n');
