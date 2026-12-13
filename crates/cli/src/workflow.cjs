// Embedded in the CLI. This process only deals with local, trusted project files.
const fs = require("node:fs"),
  path = require("node:path"),
  os = require("node:os"),
  crypto = require("node:crypto");
const { execFileSync } = require("node:child_process");
const [rw, command, dir, ...args] = process.argv.slice(1);
function option(flag, fallback) {
  const i = args.indexOf(flag);
  if (i < 0) return fallback;
  if (!args[i + 1] || args[i + 1].startsWith("-"))
    throw Error("Missing value after " + flag);
  return args[i + 1];
}
const out = path.resolve(option("-o", "rw-" + command)),
  join = (...keys) => path.join(out, ...keys);
const json = (x) => JSON.stringify(x, null, 2) + "\n";
const hash = (s) => crypto.createHash("sha256").update(s).digest("hex");
const safe = (s) => {
  if (!/^[A-Za-z0-9._-]+$/.test(s) || [".", ".."].includes(s))
    throw Error("Unsupported file name " + s);
  return s;
};
const html = (s) =>
  String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll('"', "&quot;");
function write(file, content) {
  const p = join(file);
  if (!p.startsWith(out + path.sep)) throw Error("Output outside destination");
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, content);
}
const keys = Object.keys;
const threshold = Number(option("--threshold", "0"));
if (!(threshold >= 0 && threshold <= 1))
  throw Error("Threshold must be between zero and one");
function run(...argv) {
  return execFileSync(rw, argv, {
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  });
}
function readCompiled(cmd, dir) {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "rw-"));
  try {
    const f = path.join(temp, "data.json");
    run(cmd, dir, "-o", f);
    return JSON.parse(fs.readFileSync(f));
  } finally {
    fs.rmSync(temp, { recursive: true });
  }
}
function select(names, flag) {
  const s = option(flag);
  if (!s) return names;
  if (!names.includes(s)) throw Error("Unknown " + flag + " " + s);
  return [s];
}
function styles(c, theme) {
  return c.fonts + "\n" + c.styles[theme] + "\n" + c.rules;
}
function standalone(c, theme, body, title) {
  return (
    '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>' +
    html(title) +
    "</title><style>" +
    styles(c, theme) +
    '</style><body data-rw-component="' +
    html(c.page || "") +
    '">' +
    body +
    "</body></html>"
  );
}
function reactSource(c) {
  const tags = {
    button: "button",
    heading: "h2",
    text: "p",
    input: "input",
    card: "article",
    nav: "nav",
    badge: "span",
    link: "a",
    table: "table",
    row: "tr",
    cell: "td",
    list: "ul",
    item: "li",
    code: "code",
    pre: "pre",
    inline: "span",
    strong: "strong",
    details: "details",
    sub: "sub",
    media: "img",
    figure: "figure",
  };
  const library = Object.fromEntries(
    Object.entries(c.components).map(([name, value]) => [
      name,
      { ...value, tag: tags[value.primitive] || "div" },
    ]),
  );
  return (
    'import {createElement as h} from "react";\nexport const components=' +
    json(library) +
    ";\n" +
    String.raw`export function Component({name,variant,state,children,slots={},props={},nodes,...rest}){
 const c=components[name]
 if(!c)throw Error('Unknown component '+name)
 const p={...c.props,...c.variants?.[variant],...c.states?.[state],...c.variant_states?.[variant]?.[state],...props}
 const attrs={'data-rw-component':name,'data-rw-primitive':c.primitive,'data-rw-state':state,'data-rw-variant':variant}
 if(['input','button'].includes(c.tag))Object.assign(attrs,{disabled:state==='disabled'||state==='loading','aria-busy':state==='loading'||undefined,'aria-invalid':state==='invalid'||undefined})
 for(const k of ['href','type','placeholder','alt','src','name'])if(p[k])attrs[k]=p[k]
 if(p.label)attrs['aria-label']=p.label
 if(c.primitive==='figure'&&p.src)children=h('img',{src:p.src,alt:p.alt||''})
 if(children==null&&(nodes||c.children))children=(nodes||c.children).map((n,i)=>{
 const slot=n.props?.slot
 if(slot&&Object.hasOwn(slots,slot))return slots[slot]
 return h(Component,{key:i,name:n.component,variant:n.variant,state:n.state,props:n.props,nodes:n.children,slots},n.text)
 })
 if(c.tag==='input'||c.tag==='img')return h(c.tag,{...attrs,...rest})
 return h(c.tag,{...attrs,...rest},children)
}
`
  );
}
function exportFiles(c) {
  const themes = select(keys(c.themes), "--theme");
  const files = [];
  for (const theme of themes) {
    safe(theme);
    write(theme + ".css", styles(c, theme));
    for (const screen of select(keys(c.screens), "--screen")) {
      const bp = chooseDevice(c, screen);
      const dest = theme + "/" + safe(screen) + ".html";
      fs.mkdirSync(join(theme), { recursive: true });
      run(
        "html",
        dir,
        screen,
        "--theme",
        theme,
        "--breakpoint",
        bp,
        "-o",
        join(dest),
      );
      const portable = fs
        .readFileSync(join(dest), "utf8")
        .replace(
          /url\(\/v1\/fonts\/[^)]+\)/g,
          'local("__RenderwrightBundled__")',
        )
        .replace("</head>", "<style>" + c.fonts + "</style></head>");
      write(dest, portable);
      files.push(dest);
      if (args.includes("--all")) {
        run(
          "png",
          dir,
          screen,
          "--theme",
          theme,
          "--breakpoint",
          bp,
          "-o",
          join(dest.replace(".html", ".png")),
        );
        if (c.breakpoints[bp].paper)
          run(
            "pdf",
            dir,
            screen,
            "--theme",
            theme,
            "--breakpoint",
            bp,
            "-o",
            join(dest.replace(".html", ".pdf")),
          );
      }
    }
    for (const [name, a] of Object.entries(c.assets)) {
      const file = name.split("/").map(safe).join("/");
      const bytes = Buffer.from(a.base64, "base64");
      const source =
        a.type === "image/svg+xml"
          ? bytes
              .toString()
              .replace(
                /var\(--rw-([\\.\w-]+)\)/g,
                (m, key) =>
                  c.themes[theme][key.replaceAll("\\", "")]?.value ?? m,
              )
          : bytes;
      write(theme + "/" + file, source);
    }
  }
  write("react.mjs", reactSource(c));
  run("bundle", dir, "-o", join("flutter.json"));
  run("studio", dir, "-o", join("studio.html"));
  write(
    "registry.json",
    json({
      schema: 1,
      project: c.name,
      themes,
      files,
      components: keys(c.components),
      assets: Object.fromEntries(
        Object.entries(c.assets).map(([k, a]) => [
          k,
          { type: a.type, sha256: hash(Buffer.from(a.base64, "base64")) },
        ]),
      ),
    }),
  );
  write(
    "index.html",
    '<!doctype html><meta charset="utf-8"><title>Release</title><style>body{font:16px/2 system-ui;max-width:70ch;margin:5% auto}a{color:#0f4a63}</style><h1>' +
      html(c.name) +
      "</h1>" +
      ["studio.html", ...files]
        .map((f) => '<div><a href="' + f + '">' + f + "</a></div>")
        .join(""),
  );
}
function chooseDevice(c, screen) {
  const b = keys(c.breakpoints),
    paper = c.screens[screen].pages > 1 || c.docs.paper?.includes(screen);
  return b.find((k) => !!c.breakpoints[k].paper === !!paper) || b[0];
}
function difference(before, after) {
  const { PNG } = require("pngjs"),
    a = PNG.sync.read(before),
    b = PNG.sync.read(after);
  if (a.width !== b.width || a.height !== b.height)
    return { ratio: 1, image: after };
  const diff = new PNG({ width: a.width, height: a.height });
  let changed = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    const delta = Math.max(
      ...[0, 1, 2, 3].map((n) => Math.abs(a.data[i + n] - b.data[i + n])),
    );
    if (delta > 8) {
      changed++;
      diff.data.set([223, 32, 115, 255], i);
    } else diff.data.set([b.data[i], b.data[i + 1], b.data[i + 2], 56], i);
  }
  return { ratio: changed / (a.width * a.height), image: PNG.sync.write(diff) };
}
function board(entries) {
  write(
    "index.html",
    '<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Renderwright review</title><style>body{font:15px/1.5 system-ui;color:#0a1c36;margin:4vw}main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(360px,100%),1fr));gap:36px}img{width:100%;border:1px solid #dfe6ee}a{color:inherit}article{min-width:0}pre{white-space:pre-wrap}</style><h1>Renderwright / ' +
      html(command) +
      "</h1><main>" +
      entries
        .map(
          (e) =>
            "<article><h2>" +
            html(e.name) +
            '</h2><a href="' +
            e.image +
            '"><img alt="" src="' +
            e.image +
            '"></a>' +
            (e.baseline
              ? '<a href="' +
                e.baseline +
                '">Previous</a> · <a href="' +
                e.diff +
                '">Difference</a> · ' +
                (100 * e.ratio).toFixed(3) +
                "%"
              : "") +
            "<pre>" +
            html(e.issues.join("\n") || "No measured issues") +
            "</pre></article>",
        )
        .join("") +
      "</main>",
  );
}

async function evaluate(p, strict) {
  const issues = await p.evaluate(() => {
    const errors = new Set();
    const all = [...document.querySelectorAll("[data-rw-component]")];
    if (document.documentElement.scrollWidth > innerWidth + 1)
      errors.add("Page exceeds viewport");
    for (const e of all) {
      if (!e.getClientRects().length) continue;
      const box = e.getBoundingClientRect(),
        name = e.dataset.rwComponent;
      if (
        e.clientWidth > 0 &&
        e.scrollWidth > e.clientWidth + 2 &&
        getComputedStyle(e).overflowX !== "auto"
      )
        errors.add(name + ": horizontal overflow");
      if (
        e.matches("button,input") &&
        !e.disabled &&
        Math.min(box.width, box.height) < 24
      )
        errors.add(name + ": control under 24 px");
      if (e.matches("button,a,input") && e.tabIndex < 0 && !e.disabled)
        errors.add(name + ": outside tab order");
      if (
        e.matches("figure") &&
        !e.getAttribute("aria-label") &&
        !e.querySelector("[aria-label]")
      )
        errors.add(name + ": missing figure label");
      if (e.matches("img") && !e.naturalWidth)
        errors.add(name + ": missing image");
    }
    return [...errors];
  });
  if (strict) {
    await p.addScriptTag({ path: require.resolve("axe-core/axe.min.js") });
    issues.push(
      ...(await p.evaluate(async () =>
        (
          await axe.run(document, {
            runOnly: {
              type: "tag",
              values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"],
            },
          })
        ).violations.map(
          (v) =>
            v.id + ": " + v.nodes.map((n) => n.target.join(" ")).join(", "),
        ),
      )),
    );
  }
  return issues;
}
async function capture(c) {
  const { chromium } = require("playwright-core");
  const against = option("--against");
  if (command === "review" && !against)
    throw Error("review requires --against <previous snapshot directory>");
  if (against && path.resolve(against) === out)
    throw Error("Choose a distinct output directory");
  const entries = [],
    tasks = [];
  const themes = select(keys(c.themes), "--theme");
  if (command === "explore") {
    const name = option("--component");
    if (!Object.hasOwn(c.components, name))
      throw Error("Choose --component NAME");
    const count = Number(option("--variations", "10"));
    if (!Number.isInteger(count) || count < 1 || count > 100)
      throw Error("Choose 1 to 100 variations");
    const comp = c.components[name],
      variants = ["", ...keys(comp.variants || {})],
      states = ["", ...keys(comp.states || {})];
    const pairs = [];
    for (const state of states)
      for (const variant of variants)
        for (const theme of themes) pairs.push({ state, variant, theme });
    for (let i = 0; i < count; i++) {
      const pair = pairs[i % pairs.length],
        index = Math.floor(i / pairs.length);
      const radius = [0, 4, 8, 12, 16][index % 5],
        padding = 12 + 4 * (Math.floor(index / 5) % 5);
      const override = index
        ? {
            borderRadius: radius + "px",
            paddingInline: padding + "px",
            letterSpacing: Math.floor(index / 25) * 0.25 + "px",
          }
        : {};
      tasks.push({
        name: safe(name) + "-" + String(i + 1).padStart(2, "0"),
        width: 620,
        height: 384,
        theme: pair.theme,
        settings: { ...pair, override },
        body: c.samples[name],
      });
    }
  } else {
    for (const screen of select(keys(c.screens), "--screen")) {
      const bp = chooseDevice(c, screen);
      const devices = option("--breakpoint")
        ? select(keys(c.breakpoints), "--breakpoint")
        : c.breakpoints[bp].paper
          ? [bp]
          : keys(c.breakpoints).filter((k) => !c.breakpoints[k].paper);
      for (const device of devices)
        for (const theme of themes) {
          const dims = c.breakpoints[device];
          tasks.push({
            name: [screen, device, theme].map(safe).join("-"),
            width: dims.width,
            height: dims.height,
            theme,
            body: c.fragments[screen],
            settings: { theme, device, screen },
          });
        }
    }
  }
  const browser = await chromium.launch({
    executablePath: process.env.RENDERWRIGHT_CHROME,
  });
  try {
    const p = await browser.newPage({ reducedMotion: "reduce" });
    await p.route("**/*", (r) => r.abort());
    for (const task of tasks) {
      const { name, width, height, theme, body, settings } = task;
      const file = name + ".png";
      await p.setViewportSize({ width, height });
      await p.setContent(standalone(c, theme, body, name));
      if (command === "explore")
        await p.evaluate(({ state, variant, override }) => {
          const el = document.body.firstElementChild;
          if (state) el.dataset.rwState = state;
          if (variant) el.dataset.rwVariant = variant;
          Object.assign(el.style, override);
          Object.assign(document.body.style, {
            display: "grid",
            placeItems: "center",
            height: "100vh",
            padding: "32px",
          });
        }, settings);
      await p.evaluate(() => document.fonts.ready);
      const issues = await evaluate(p, command === "audit");
      const bytes = await p.screenshot({
        fullPage: true,
        animations: "disabled",
      });
      const item = { name, settings, issues, image: file, sha256: hash(bytes) };
      if (against) {
        const base = path.join(against, file);
        if (fs.existsSync(base)) {
          const old = fs.readFileSync(base),
            diff = difference(old, bytes);
          item.baseline = "before/" + file;
          item.diff = "diff/" + file;
          item.ratio = diff.ratio;
          write(item.baseline, old);
          write(item.diff, diff.image);
          if (command === "review" && diff.ratio > threshold)
            issues.push("Visual change above threshold");
        } else issues.push("Missing baseline");
      }
      write(file, bytes);
      entries.push(item);
      if (issues.length) console.error(name, issues.join("; ").slice(0, 320));
    }
  } finally {
    await browser.close();
  }
  board(entries);
  write("catalog.json", json(c));
  write("review.json", json({ version: 1, project: c.name, entries }));
  console.log(
    entries.length +
      " frames · " +
      entries.filter((i) => i.issues.length).length +
      " with issues",
  );
  if (
    ["audit", "review"].includes(command) &&
    entries.some((e) => e.issues.length)
  )
    process.exitCode = 1;
}
async function main() {
  const usage =
    "usage: renderwright " +
    command +
    " <spec-dir> -o DIR [--screen NAME] [--theme NAME] [--breakpoint NAME] [--component NAME] [--variations N] [--against DIR] [--threshold RATIO] [--all]";
  if (dir === "--help" || args.includes("--help")) return console.log(usage);
  if (!dir || dir.startsWith("-")) throw Error(usage);
  if (fs.existsSync(out) && fs.readdirSync(out).length)
    throw Error(
      "Choose a new or empty destination to preserve earlier results: " + out,
    );
  const c = readCompiled("catalog", dir);
  if (command === "export") exportFiles(c);
  else await capture(c);
}
main().catch((e) => {
  console.error(e.message);
  process.exitCode = 1;
});
