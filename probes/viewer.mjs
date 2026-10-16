// The viewer as a person uses it in the preview: spec menu, scope menu, &frame= links, Download.
import { browser, check, done, BASE } from "./lib/cdp.mjs";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

const b = await browser();
const ready = "document.querySelectorAll('.scope-entry').length > 0";
try {
  await b.goto("/");
  check("viewer: / opens with a scope list", !!(await b.waitFor(ready)));
  check("spec menu: jinni/design is open by default at /",
    (await b.evaluate("document.getElementById('spec-menu').value")) === "jinni/design");
  const labels = await b.evaluate("[...document.querySelectorAll('#spec-menu option')].map(o => o.textContent)");
  check("spec menu: every entry has a distinct name", new Set(labels).size === labels.length, JSON.stringify(labels));

  await b.sleep(6000);
  const counts = await b.evaluate("({frames: document.querySelectorAll('.frame').length, rendered: document.querySelectorAll('.frame canvas, .frame iframe').length})");
  check("board: previews render instead of leaving every frame as a grey skeleton",
    counts.frames > 0 && counts.rendered > 0, `${counts.rendered} of ${counts.frames} frames have rendered content`);
  const status = await b.evaluate("document.getElementById('status').textContent");
  check("viewer: no error in the status bar after opening the preview", !/error|no browser/i.test(status), JSON.stringify(status));

  check("header: theme switch is present",
    await b.evaluate("!!document.getElementById('theme')"));
  for (const breakpoint of ["phone", "tablet", "desktop"]) {
    const key = `screen:home/${breakpoint}`;
    await b.evaluate(`document.querySelector('.scope-entry[data-key="${key}"]').click()`);
    await b.sleep(1000);
    const frame = await b.evaluate(`(() => {
      const selected = document.querySelector('.frame.selected');
      return {key: selected?.dataset.key || '', skeleton: selected?.classList.contains('skeleton'), content: (selected?.childElementCount || 0) > 0};
    })()`);
    check(`breakpoint: ${breakpoint} screen renders in the selected frame`, frame.key.startsWith(key + "/") && !frame.skeleton && frame.content, JSON.stringify(frame));
  }

  const scope = await b.evaluate("[...document.querySelectorAll('.scope-entry')].map(e => e.dataset.key)");
  const frames = await b.evaluate("[...new Set([...document.querySelectorAll('.frame')].map(e => e.dataset.key.replace(/\\/(light|dark)$/, '')))]");
  const orphan = frames.filter((k) => !scope.includes(k));
  check("scope: every frame on the board has a scope entry", orphan.length === 0, `${orphan.length} without: ${orphan.slice(0, 5).join(", ")}`);
  check("scope: lists component frames", scope.some((k) => k.startsWith("component:")), `${scope.length} entries`);

  const key = "screen:settings/phone";
  await b.evaluate(`document.querySelector('.scope-entry[data-key="${key}"]').click()`);
  await b.sleep(1500);
  const url = await b.evaluate("location.search");
  check("scope: picking an entry writes &frame=", new URLSearchParams(url).get("frame") === key, url);
  const fit = await b.evaluate(`(() => { const r = document.querySelector('.frame.selected').getBoundingClientRect(); const v = document.getElementById('viewport').getBoundingClientRect();
    return { key: document.querySelector('.frame.selected').dataset.key, inside: r.left >= v.left - 1 && r.right <= v.right + 1 && r.top >= v.top - 1 && r.bottom <= v.bottom + 1 }; })()`);
  check("scope: the picked frame is selected and fits the viewport", fit.key.startsWith(key + "/") && fit.inside, JSON.stringify(fit));

  await b.evaluate("document.getElementById('scope-filter').value = 'invoke-project-map'; document.getElementById('scope-filter').dispatchEvent(new Event('input', {bubbles: true}))");
  await b.sleep(500);
  const visible = await b.evaluate("[...document.querySelectorAll('.scope-entry')].filter(e => e.offsetParent).map(e => e.dataset.key)");
  check("scope: the filter narrows the list to matches", visible.length > 0 && visible.every((k) => k.includes("invoke-project-map")), `${visible.length} visible`);

  await b.goto(`/?spec=jinni%2Fdesign&frame=${encodeURIComponent("screen:pr/tablet")}`);
  await b.waitFor(ready);
  await b.sleep(2000);
  check("scope: a shared &frame= link opens on that frame",
    (await b.evaluate("document.querySelector('.frame.selected')?.dataset.key || ''")).startsWith("screen:pr/tablet/"));

  await b.goto("/?spec=renderwright%2Fexamples%2Fminimal");
  await b.waitFor(ready);
  check("spec menu: a ?spec= link shows that spec in the menu", (await b.evaluate("document.getElementById('spec-menu').value")) === "renderwright/examples/minimal");
  await b.evaluate("const m = document.getElementById('spec-menu'); m.value = 'jinni/design'; m.dispatchEvent(new Event('change', {bubbles: true}))");
  await b.sleep(2500);
  check("spec menu: picking a spec updates ?spec=", new URLSearchParams(await b.evaluate("location.search")).get("spec") === "jinni/design");

  await b.goto("/?spec=..%2F..%2Fetc");
  await b.sleep(3000);
  check("spec menu: a ?spec= outside the root shows an error, not a blank page",
    /root|not/i.test(await b.evaluate("document.getElementById('status').textContent")));

  await b.goto(`/?spec=jinni%2Fdesign&frame=${encodeURIComponent("screen:home/desktop")}`);
  await b.waitFor(ready);
  await b.sleep(2000);
  const before = new Set(readdirSync(b.downloads));
  await b.evaluate("document.getElementById('download-png').click()");
  await b.sleep(8000);
  const png = readdirSync(b.downloads).filter((f) => !before.has(f) && f.endsWith(".png"));
  let pngInfo = "no .png downloaded; status: " + (await b.evaluate("document.getElementById('status').textContent"));
  let pngOk = false;
  if (png.length) {
    const buf = readFileSync(join(b.downloads, png[0]));
    const w = buf.readUInt32BE(16);
    pngOk = buf.slice(1, 4).toString() === "PNG" && w === 1280 && statSync(join(b.downloads, png[0])).size > 20000;
    pngInfo = `${png[0]} ${w}x${buf.readUInt32BE(20)} ${buf.length} bytes`;
  }
  check("download: PNG saves the selected frame (home desktop, 1280 wide) from the preview", pngOk, pngInfo);

  await b.evaluate("document.getElementById('download-zip').click()");
  await b.sleep(5000);
  const design = join(process.env.RENDERWRIGHT_ROOT || join(process.env.HOME, ".local/share/renderwright/specs"), "jinni/design");
  const screenCount = readdirSync(join(design, "screens")).filter((f) => f.endsWith(".yaml")).length;
  const zip = readdirSync(b.downloads).filter((f) => f.endsWith(".zip"));
  let names = [];
  if (zip.length) names = execFileSync("unzip", ["-Z1", join(b.downloads, zip[0])]).toString().trim().split("\n");
  check("download: Zip saves the open spec with spec.yaml and every screen", names.includes("spec.yaml") && names.filter((n) => n.startsWith("screens/")).length === screenCount,
    `${zip[0] || "no zip"}: ${names.length} files`);

  for (let i = 0; i < 70; i++)
    await fetch(`${BASE}/v1/specs`, { method: "POST", headers: { "content-type": "application/json" }, body: '{"path":"jinni/design"}' });
  await b.evaluate(`document.querySelector('.scope-entry[data-key="screen:volumes/desktop"]').click()`);
  await b.sleep(4000);
  const after = await b.evaluate(`({ status: document.getElementById('status').textContent,
    live: !!document.querySelector('.frame.selected iframe') })`);
  check("open tab keeps working after 70 other visitors load the spec (server keeps 64)", after.live && !/no spec/.test(after.status), JSON.stringify(after));
} finally {
  b.close();
}
done();
