import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export const BASE = process.env.PREVIEW || "http://localhost:8097";

export async function browser({ width = 1400, height = 900 } = {}) {
  const chrome = execFileSync(join(import.meta.dirname, "../../tools/chromium.sh")).toString().trim();
  const profile = mkdtempSync(join(tmpdir(), "rw-probe-"));
  const downloads = mkdtempSync(join(tmpdir(), "rw-probe-dl-"));
  const proc = spawn(chrome, [
    "--headless", "--no-sandbox", "--disable-gpu", `--user-data-dir=${profile}`,
    "--remote-debugging-port=0", `--window-size=${width},${height}`, "about:blank",
  ], { detached: true, stdio: "ignore" });
  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100);
  const port = readFileSync(portFile, "utf8").split("\n")[0];
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const page = targets.find((t) => t.type === "page");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let seq = 0;
  const pending = new Map();
  const events = [];
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
    else if (msg.method) events.push(msg);
  };
  const send = (method, params = {}) => new Promise((r, j) => {
    const id = ++seq;
    pending.set(id, (msg) => (msg.error ? j(new Error(`${method}: ${msg.error.message}`)) : r(msg.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: downloads, eventsEnabled: true }).catch(() =>
    send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: downloads }));
  const evaluate = async (expr) => {
    const r = await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`evaluate: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`);
    return r.result.value;
  };
  const waitFor = async (expr, ms = 20000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      try { const v = await evaluate(expr); if (v) return v; } catch {}
      await sleep(200);
    }
    return null;
  };
  const goto = async (path) => { await send("Page.navigate", { url: BASE + path }); await sleep(500); };
  const close = () => {
    try { ws.close(); } catch {}
    try { process.kill(-proc.pid, "SIGKILL"); } catch { proc.kill("SIGKILL"); }
    rmSync(profile, { recursive: true, force: true });
  };
  return { send, evaluate, waitFor, goto, close, events, downloads, sleep };
}

let failures = 0;
export function check(name, ok, detail = "") {
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
  if (!ok) failures++;
}
export const done = () => process.exit(failures ? 1 : 0);
