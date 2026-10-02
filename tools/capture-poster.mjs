// Prints the spacex hero poster as a 1280x720 WebP data URI, drawn here on a canvas: a booster on its landing burn, an upper stage and the horizon under a tracking overlay.
// Usage: node tools/capture-poster.mjs, then paste its output as src in examples/spacex/components/hero_media.yaml.
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [W, H] = [1280, 720];
const QUALITY = 0.8;

function draw(W, H, quality) {
  let seed = 20261002;
  const rand = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const c = document.createElement('canvas');
  [c.width, c.height] = [W, H];
  const g = c.getContext('2d');
  const earth = { x: W * 0.55, y: H + 2480, r: 2980 };
  const horizonAt = (x) => earth.y - Math.sqrt(earth.r ** 2 - (x - earth.x) ** 2);

  const sky = g.createLinearGradient(0, 0, 0, H);
  sky.addColorStop(0, '#01030a');
  sky.addColorStop(0.55, '#061230');
  sky.addColorStop(0.8, '#14306a');
  g.fillStyle = sky;
  g.fillRect(0, 0, W, H);

  for (let i = 0; i < 320; i++) {
    const [x, y] = [rand() * W, rand() * H];
    if (y > horizonAt(x) - 40) continue;
    g.globalAlpha = 0.25 + rand() * 0.75 * (1 - y / H);
    g.fillStyle = '#e8f0ff';
    g.fillRect(x, y, rand() < 0.08 ? 2 : 1, rand() < 0.08 ? 2 : 1);
  }
  g.globalAlpha = 1;

  const dawn = g.createRadialGradient(W * 0.88, horizonAt(W * 0.88), 0, W * 0.88, horizonAt(W * 0.88), 520);
  dawn.addColorStop(0, 'rgba(255,190,120,0.75)');
  dawn.addColorStop(0.3, 'rgba(255,120,60,0.25)');
  dawn.addColorStop(1, 'rgba(255,120,60,0)');
  g.fillStyle = dawn;
  g.fillRect(0, 0, W, H);

  for (const [width, colour] of [[46, 'rgba(70,150,255,0.10)'], [22, 'rgba(110,180,255,0.22)'], [6, 'rgba(190,225,255,0.55)']]) {
    g.beginPath();
    g.arc(earth.x, earth.y, earth.r + width / 2, 0, Math.PI * 2);
    g.lineWidth = width;
    g.strokeStyle = colour;
    g.stroke();
  }
  const ground = g.createLinearGradient(0, horizonAt(earth.x), 0, H);
  ground.addColorStop(0, '#1d4f8f');
  ground.addColorStop(0.08, '#0d2a52');
  ground.addColorStop(1, '#020611');
  g.beginPath();
  g.arc(earth.x, earth.y, earth.r, 0, Math.PI * 2);
  g.fillStyle = ground;
  g.fill();
  g.save();
  g.clip();
  for (let i = 0; i < 26; i++) {
    const [x, y] = [rand() * W, horizonAt(W / 2) + 10 + rand() * 200];
    const cloud = g.createRadialGradient(x, y, 0, x, y, 40 + rand() * 120);
    cloud.addColorStop(0, `rgba(200,220,255,${0.05 + rand() * 0.12})`);
    cloud.addColorStop(1, 'rgba(200,220,255,0)');
    g.fillStyle = cloud;
    g.save();
    g.translate(x, y);
    g.scale(1, 0.18);
    g.translate(-x, -y);
    g.fillRect(x - 200, y - 200, 400, 400);
    g.restore();
  }
  g.restore();

  const stage = { x: 1000, y: 110 };
  const trail = g.createLinearGradient(stage.x + 200, stage.y + 300, stage.x, stage.y);
  trail.addColorStop(0, 'rgba(255,255,255,0)');
  trail.addColorStop(1, 'rgba(220,235,255,0.55)');
  g.beginPath();
  g.moveTo(stage.x + 200, stage.y + 300);
  g.quadraticCurveTo(stage.x + 60, stage.y + 120, stage.x, stage.y);
  g.lineWidth = 2;
  g.strokeStyle = trail;
  g.stroke();
  const glint = g.createRadialGradient(stage.x, stage.y, 0, stage.x, stage.y, 16);
  glint.addColorStop(0, 'rgba(255,255,255,1)');
  glint.addColorStop(1, 'rgba(160,200,255,0)');
  g.fillStyle = glint;
  g.fillRect(stage.x - 16, stage.y - 16, 32, 32);

  const booster = { x: 860, y: 250, w: 22, h: 190 };
  const bottom = booster.y + booster.h;
  const plume = g.createLinearGradient(0, bottom, 0, bottom + 150);
  plume.addColorStop(0, 'rgba(255,250,225,1)');
  plume.addColorStop(0.25, 'rgba(255,190,90,0.9)');
  plume.addColorStop(1, 'rgba(255,100,40,0)');
  g.beginPath();
  g.moveTo(booster.x - 9, bottom);
  g.quadraticCurveTo(booster.x - 26, bottom + 70, booster.x, bottom + 150);
  g.quadraticCurveTo(booster.x + 26, bottom + 70, booster.x + 9, bottom);
  g.fillStyle = plume;
  g.fill();
  const halo = g.createRadialGradient(booster.x, bottom + 20, 0, booster.x, bottom + 20, 110);
  halo.addColorStop(0, 'rgba(255,200,120,0.45)');
  halo.addColorStop(1, 'rgba(255,160,80,0)');
  g.fillStyle = halo;
  g.fillRect(booster.x - 110, bottom - 90, 220, 220);

  const body = g.createLinearGradient(booster.x - booster.w / 2, 0, booster.x + booster.w / 2, 0);
  body.addColorStop(0, '#6f7a8c');
  body.addColorStop(0.35, '#f2f5fa');
  body.addColorStop(0.7, '#c9d0db');
  body.addColorStop(1, '#4f586a');
  g.fillStyle = body;
  g.fillRect(booster.x - booster.w / 2, booster.y, booster.w, booster.h);
  g.beginPath();
  g.moveTo(booster.x - booster.w / 2, booster.y);
  g.lineTo(booster.x - booster.w / 2 + 3, booster.y - 8);
  g.lineTo(booster.x + booster.w / 2 - 3, booster.y - 8);
  g.lineTo(booster.x + booster.w / 2, booster.y);
  g.fill();
  g.fillStyle = 'rgba(30,34,44,0.85)';
  g.fillRect(booster.x - booster.w / 2, booster.y + 26, booster.w, 5);
  g.fillRect(booster.x - booster.w / 2, bottom - 30, booster.w, 30);
  g.fillStyle = '#9aa3b2';
  g.fillRect(booster.x - booster.w / 2 - 9, booster.y + 6, 9, 10);
  g.fillRect(booster.x + booster.w / 2, booster.y + 6, 9, 10);
  g.strokeStyle = '#3a4150';
  g.lineWidth = 3;
  for (const side of [-1, 1]) {
    g.beginPath();
    g.moveTo(booster.x + side * (booster.w / 2), bottom - 34);
    g.lineTo(booster.x + side * (booster.w / 2 + 22), bottom + 14);
    g.stroke();
  }

  g.strokeStyle = 'rgba(120,230,200,0.9)';
  g.fillStyle = 'rgba(120,230,200,0.9)';
  g.lineWidth = 1.5;
  g.font = '500 13px monospace';
  const bracket = (x, y, w, h, label, sub) => {
    const k = 14;
    for (const [cx, cy, dx, dy] of [[x, y, 1, 1], [x + w, y, -1, 1], [x, y + h, 1, -1], [x + w, y + h, -1, -1]]) {
      g.beginPath();
      g.moveTo(cx + dx * k, cy);
      g.lineTo(cx, cy);
      g.lineTo(cx, cy + dy * k);
      g.stroke();
    }
    g.fillText(label, x + w + 12, y + 14);
    g.globalAlpha = 0.7;
    g.fillText(sub, x + w + 12, y + 32);
    g.globalAlpha = 1;
  };
  bracket(booster.x - 50, booster.y - 24, 100, booster.h + 64, 'B1 · LANDING BURN', 'ALT 4.2 km  V −182 m/s');
  bracket(stage.x - 22, stage.y - 22, 44, 44, 'S2 · COAST', 'ALT 168 km  V 7.4 km/s');

  g.globalAlpha = 0.55;
  for (let i = 0; i <= 12; i++) {
    const y = 60 + i * 50;
    g.beginPath();
    g.moveTo(W - 34, y);
    g.lineTo(W - (i % 4 ? 26 : 18), y);
    g.stroke();
  }
  g.beginPath();
  g.moveTo(W - 34, 60);
  g.lineTo(W - 34, 660);
  g.stroke();
  g.globalAlpha = 1;

  return c.toDataURL('image/webp', quality);
}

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
const { result, exceptionDetails } = await send('Runtime.evaluate', {
  expression: `(${draw})(${W}, ${H}, ${QUALITY})`,
  returnByValue: true,
}, sessionId);
if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails));
const uri = result.value;

ws.close();
proc.kill();
rmSync(profile, { recursive: true, force: true });
process.stdout.write(uri + '\n');
