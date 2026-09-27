// Prints the seatropy hero poster as a WebP data URI: www's reduced-motion still frame at 1280x720.
// Usage: (cd ../www && npm install && npx vite build && npx vite preview --port 4173 &) ; node tools/capture-poster.mjs
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const SITE = process.env.SITE ?? 'http://localhost:4173/';
const [W, H, HEADER] = [1280, 720, 72];
const QUALITY = 0.8;

const chrome = execFileSync(new URL('chromium.sh', import.meta.url).pathname).toString().trim();
const profile = mkdtempSync(join(tmpdir(), 'poster-'));
const proc = spawn(chrome, [
  '--remote-debugging-port=0', '--no-sandbox', `--user-data-dir=${profile}`, '--use-angle=swiftshader',
  '--enable-unsafe-swiftshader', '--force-device-scale-factor=1', '--force-color-profile=srgb', 'about:blank',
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

await page('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
await page('Emulation.setDeviceMetricsOverride', { width: W, height: H + HEADER, deviceScaleFactor: 1, mobile: false });
await page('Emulation.setScrollbarsHidden', { hidden: true });
await page('Page.navigate', { url: SITE });
await evaluate(`new Promise(r => {
  const done = () => performance.getEntriesByType('resource').filter(e => e.name.endsWith('.bin')).length >= 2;
  const poll = () => done() && document.readyState === 'complete' ? setTimeout(r, 1500) : setTimeout(poll, 100);
  poll();
})`);
const top = await evaluate(`(() => {
  const home = document.getElementById('home');
  for (const el of home.children) if (!['scene', 'hud'].includes(el.id) && !el.classList.contains('hero-vignette')) el.style.visibility = 'hidden';
  const r = home.getBoundingClientRect();
  if (r.width !== ${W} || r.height !== ${H}) throw new Error('hero is ' + r.width + 'x' + r.height);
  return r.top;
})()`);
const { data } = await page('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: top, width: W, height: H, scale: 1 } });
const uri = await evaluate(`new Promise((resolve, reject) => {
  const img = new Image();
  img.onload = () => {
    const c = document.createElement('canvas');
    [c.width, c.height] = [img.width, img.height];
    c.getContext('2d').drawImage(img, 0, 0);
    resolve(c.toDataURL('image/webp', ${QUALITY}));
  };
  img.onerror = reject;
  img.src = 'data:image/png;base64,${data}';
})`);

ws.close();
proc.kill();
rmSync(profile, { recursive: true, force: true });
process.stdout.write(uri + '\n');
