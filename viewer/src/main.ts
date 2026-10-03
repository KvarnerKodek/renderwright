import "./style.css";
import * as api from "./api";
import { type Board, type Frame, type Placed, cellKey, defaultSize, frameMode, frames, layout, live, near, screenFrame } from "./board";
import { SHEET_PADDING, SWATCH, type Sheet, dimension, families, fontFamily, sheetSize, sheets } from "./tokens";
import { STEP, actual, fit, panBy, wheelFactor, zoomAt, type Size, type View } from "./view";

const THUMB_WIDTH = 480;
const THUMB_WORKERS = 2;
/** Below this zoom frame titles are hidden, being wider than the frames they name. */
const FAR_SCALE = 0.1;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const form = $<HTMLFormElement>("load");
const path = $<HTMLInputElement>("path");
const themeSelect = $<HTMLSelectElement>("theme");
const viewport = $<HTMLElement>("viewport");
const stage = $<HTMLElement>("stage");
const grab = $<HTMLElement>("grab");
const measurer = $<HTMLIFrameElement>("measure");
const scaleOut = $<HTMLOutputElement>("scale");
const status = $<HTMLOutputElement>("status");
const screensNav = $<HTMLElement>("screens");

type Loaded = { dir: string; id: string; spec: api.Spec; cells: api.CellRef[] };
type Shown = { el: HTMLElement; mode: "skeleton" | "rendering" | "thumb" | "live" | "failed" | "" };

let loaded: Loaded | undefined;
let theme = "";
let board: Board = { frames: [], regions: [], size: { width: 0, height: 0 } };
let view: View = { x: 0, y: 0, scale: 1 };
let opens = 0;
const sizes = new Map<string, Size>();
const htmls = new Map<string, Promise<string>>();
const thumbs = new Map<string, HTMLCanvasElement>();
const failed = new Map<string, string>();
const wanted = new Set<string>();
const shown = new Map<string, Shown>();

const viewportSize = (): Size => ({ width: viewport.clientWidth, height: viewport.clientHeight });

function say(text: string, error = false) {
  status.value = text;
  status.classList.toggle("error", error);
}

function report(error: unknown) {
  say(error instanceof api.ApiError ? error.errors.join("\n") : String(error), true);
}

function html(cell: api.CellRef): Promise<string> {
  const key = `${loaded!.id}:${cellKey(cell)}`;
  if (!htmls.has(key)) htmls.set(key, api.renderHtml(loaded!.id, cell));
  return htmls.get(key)!;
}

/** Loads `doc` into the hidden iframe at the frame's breakpoint and reads the size it renders at. */
async function measure(frame: Frame): Promise<Size> {
  const bp = loaded!.spec.breakpoints[frame.cell!.breakpoint];
  const doc = await html(frame.cell!);
  measurer.style.width = `${bp.width}px`;
  measurer.style.height = `${bp.height}px`;
  await new Promise<void>((done) => {
    measurer.onload = () => done();
    measurer.srcdoc = doc;
  });
  const inner = measurer.contentDocument!;
  await inner.fonts.ready;
  if (frame.page) return { width: bp.width, height: inner.documentElement.scrollHeight || bp.height };
  let right = 0;
  let bottom = 0;
  let left = Infinity;
  let top = Infinity;
  for (const el of Array.from(inner.body.children)) {
    const r = el.getBoundingClientRect();
    right = Math.max(right, r.right);
    bottom = Math.max(bottom, r.bottom);
    left = Math.min(left, r.left);
    top = Math.min(top, r.top);
  }
  if (!Number.isFinite(left)) return defaultSize(frame, loaded!.spec);
  return { width: Math.min(bp.width, Math.ceil(right + left)), height: Math.ceil(bottom + top) };
}

let themeSheets: Sheet[] = [];

const sizeOf = (f: Frame) => {
  const sheet = themeSheets.find((s) => s.name === f.sheet);
  return sheet ? sheetSize(sheet) : (sizes.get(f.key) ?? defaultSize(f, loaded!.spec));
};

const boardFrames = () => frames(loaded!.spec, loaded!.cells, theme, themeSheets.map((s) => s.name));

function build() {
  board = layout(boardFrames(), sizeOf);
  stage.replaceChildren();
  shown.clear();
  for (const region of board.regions) {
    const title = document.createElement("div");
    title.className = "region-title";
    title.textContent = region.region;
    Object.assign(title.style, { left: `${region.x}px`, top: `${region.y + 120}px` });
    stage.append(title);
  }
  for (const f of board.frames) {
    const label = document.createElement("div");
    label.className = "frame-title";
    label.textContent = f.title;
    Object.assign(label.style, { left: `${f.x}px`, top: `${f.y}px`, maxWidth: `${f.width}px` });
    const el = document.createElement("div");
    el.className = "frame";
    el.dataset.key = f.key;
    Object.assign(el.style, { left: `${f.x}px`, top: `${f.y}px`, width: `${f.width}px`, height: `${f.height}px` });
    stage.append(label, el);
    shown.set(f.key, { el, mode: "" });
    const sheet = themeSheets.find((s) => s.name === f.sheet);
    if (sheet) el.append(drawSheet(sheet));
  }
}

const el = (tag: string, className: string, text?: string) => {
  const e = document.createElement(tag);
  e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
};

/** A token sheet drawn from the resolved tokens: swatches, type specimens or dimension bars. */
function drawSheet(sheet: Sheet): HTMLElement {
  const root = el("div", `sheet sheet-${sheet.type}`);
  root.style.padding = `${SHEET_PADDING}px`;
  for (const t of sheet.tokens) {
    if (sheet.type === "color") {
      const cell = el("div", "swatch");
      Object.assign(cell.style, { width: `${SWATCH.width}px`, height: `${SWATCH.height}px` });
      const chip = el("div", "chip");
      chip.style.setProperty("--chip", String(t.value));
      cell.append(chip, el("div", "name", t.path), el("div", "value", t.alias ? `${t.value} ← {${t.alias}}` : String(t.value)));
      root.append(cell);
    } else if (sheet.type === "typography") {
      const v = t.value as Record<string, unknown>;
      const row = el("div", "type-row");
      const sample = el("div", "sample", "Renderwright 0123");
      Object.assign(sample.style, {
        fontFamily: fontFamily(v.fontFamily),
        fontSize: dimension(v.fontSize),
        fontWeight: String(v.fontWeight ?? ""),
        lineHeight: String(v.lineHeight ?? ""),
        letterSpacing: v.letterSpacing === undefined ? "" : dimension(v.letterSpacing),
      });
      const size = v.lineHeight === undefined ? dimension(v.fontSize) : `${dimension(v.fontSize)}/${v.lineHeight}`;
      const summary = [size, v.fontWeight].filter((x) => x !== undefined).join(" · ");
      row.append(el("div", "name", t.path), sample, el("div", "value", summary));
      root.append(row);
    } else {
      const row = el("div", "dimension-row");
      const mark = el("div", sheet.name === "radius" ? "corner" : "bar");
      mark.style.setProperty("--size", dimension(t.value));
      row.append(el("div", "name", t.path), mark, el("div", "value", dimension(t.value)));
      root.append(row);
    }
  }
  return root;
}

const registered = new Set<string>();
/** Makes the spec's font families available to the type sheet, from the fonts the API serves. */
function registerFonts(root: api.TokenGroup) {
  for (const family of families(root)) {
    if (registered.has(family)) continue;
    registered.add(family);
    const face = new FontFace(family, `url(${api.fontUrl(`${family.replace(/\s+/g, "")}.woff2`)})`);
    face.load().then((f) => document.fonts.add(f), () => {});
  }
}

let drawing = false;
function show(next: View) {
  view = next;
  stage.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.scale})`;
  stage.style.setProperty("--inv", String(1 / view.scale));
  stage.classList.toggle("far", view.scale < FAR_SCALE);
  scaleOut.value = `${Math.round(view.scale * 100)}%`;
  if (!drawing) {
    drawing = true;
    requestAnimationFrame(() => {
      drawing = false;
      draw();
    });
  }
}

/** Gives each frame its content: a live document when near and readable, else its thumbnail, a failure, a rendering state, or a skeleton. */
function draw() {
  if (!loaded) return;
  const size = viewportSize();
  const liveKeys = new Set(live(board, view, size).map((f) => f.key));
  const nearKeys = new Set(near(board, view, size).map((f) => f.key));
  for (const f of board.frames.filter((f) => f.cell)) {
    const s = shown.get(f.key)!;
    const mode = frameMode({
      live: liveKeys.has(f.key),
      thumb: thumbs.has(f.key),
      failed: failed.has(f.key),
      near: nearKeys.has(f.key),
    });
    if (mode !== s.mode) {
      s.mode = mode;
      s.el.classList.toggle("skeleton", mode === "skeleton");
      s.el.classList.toggle("rendering", mode === "rendering");
      s.el.classList.toggle("failed", mode === "failed");
      if (mode === "live") goLive(f, s.el);
      else if (mode === "thumb") s.el.replaceChildren(thumbs.get(f.key)!);
      else if (mode === "failed") s.el.replaceChildren(el("div", "frame-failed", failed.get(f.key)!));
      else s.el.replaceChildren();
    }
    if (mode === "rendering") want(f);
  }
}

function goLive(f: Placed, el: HTMLElement) {
  const bp = loaded!.spec.breakpoints[f.cell!.breakpoint];
  const frame = document.createElement("iframe");
  frame.title = f.title;
  frame.setAttribute("sandbox", "allow-same-origin");
  frame.style.width = `${bp.width}px`;
  frame.style.height = `${Math.max(f.height, f.page ? 0 : bp.height)}px`;
  const opened = opens;
  html(f.cell!).then(
    (doc) => {
      if (opened === opens && shown.get(f.key)?.mode === "live") frame.srcdoc = doc;
    },
    (error) => {
      if (opened !== opens) return;
      failed.set(f.key, String(error instanceof api.ApiError ? error.errors.join("\n") : error));
      const s = shown.get(f.key);
      if (s) s.mode = "";
      draw();
    },
  );
  el.replaceChildren(frame);
}

let working = 0;
function want(f: Placed) {
  if (!f.cell || thumbs.has(f.key) || failed.has(f.key) || wanted.has(f.key)) return;
  wanted.add(f.key);
  pump();
}

/** Fetches wanted thumbnails, THUMB_WORKERS at a time, those nearest the viewport first. */
function pump() {
  while (working < THUMB_WORKERS && wanted.size) {
    const size = viewportSize();
    const nearKeys = new Set(near(board, view, size).map((f) => f.key));
    const next = [...wanted].find((k) => nearKeys.has(k));
    if (!next) return;
    wanted.delete(next);
    const f = board.frames.find((b) => b.key === next);
    if (!f) continue;
    working++;
    const opened = opens;
    thumbnail(f)
      .then(
        (canvas) => {
          if (opened !== opens) return;
          thumbs.set(f.key, canvas);
          const s = shown.get(f.key);
          if (s && (s.mode === "skeleton" || s.mode === "rendering")) {
            s.mode = "thumb";
            s.el.classList.remove("skeleton", "rendering");
            s.el.replaceChildren(canvas);
          }
        },
        (error) => {
          if (opened !== opens) return;
          failed.set(f.key, error instanceof api.ApiError ? error.errors.join("\n") : String(error));
          const s = shown.get(f.key);
          if (s) s.mode = "";
          draw();
        },
      )
      .finally(() => {
        working--;
        pump();
      });
  }
}

async function thumbnail(f: Placed): Promise<HTMLCanvasElement> {
  const png = await api.renderPng(loaded!.id, f.cell!);
  const width = Math.min(THUMB_WIDTH, f.width);
  const height = Math.max(1, Math.round((f.height * width) / f.width));
  const bitmap = await createImageBitmap(png, 0, 0, f.width, f.height, { resizeWidth: width, resizeHeight: height, resizeQuality: "medium" });
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  canvas.getContext("2d")!.drawImage(bitmap, 0, 0);
  bitmap.close();
  return canvas;
}

/** Lists every screen of `spec` as a deep link to it alone, at the board's default breakpoint. */
function buildNav(spec: api.Spec, dir: string) {
  screensNav.replaceChildren();
  const bp = Object.keys(spec.breakpoints)[0];
  for (const name of Object.keys(spec.screens)) {
    const a = document.createElement("a");
    a.textContent = name;
    a.href = `?${new URLSearchParams({ spec: dir, screen: name, bp })}`;
    screensNav.append(a);
  }
}

/** Shows one screen alone, fully drawn: a deep link from `screen=`/`bp=`, never the lazy board. */
async function openScreen(mine: number, name: string, bp: string) {
  const frame = screenFrame(loaded!.spec, name, bp, theme);
  if (!frame) throw new Error(`no screen \`${name}\` at breakpoint \`${bp}\` in \`${loaded!.dir}\``);
  say(`Measuring ${frame.title}`);
  const size = await measure(frame);
  if (mine !== opens) return;
  sizes.set(frame.key, size);
  board = layout([frame], () => size);
  stage.replaceChildren();
  shown.clear();
  const placed = board.frames[0];
  const el = document.createElement("div");
  el.className = "frame";
  el.dataset.key = placed.key;
  Object.assign(el.style, { left: `${placed.x}px`, top: `${placed.y}px`, width: `${placed.width}px`, height: `${placed.height}px` });
  stage.append(el);
  shown.set(placed.key, { el, mode: "" });
  show(fit(board.size, viewportSize()));
  say("");
}

async function open(dir: string, screen?: string, bp?: string) {
  const mine = ++opens;
  say("Loading…");
  const { id } = await api.load(dir);
  const [spec, cells] = await Promise.all([api.spec(id), api.matrix(id)]);
  if (mine !== opens) return;
  loaded = { dir, id, spec, cells };
  sizes.clear();
  thumbs.clear();
  failed.clear();
  wanted.clear();
  const themes = Object.keys(spec.themes);
  themeSelect.replaceChildren(...themes.map((t) => new Option(t, t)));
  themeSelect.hidden = themes.length < 2;
  theme = themes.includes(theme) ? theme : themes[0];
  themeSelect.value = theme;
  buildNav(spec, dir);
  if (screen) await openScreen(mine, screen, bp ?? Object.keys(spec.breakpoints)[0]);
  else await arrange(mine);
}

/** Measures every rendered frame of the current theme, then lays the board out and fits it. */
async function arrange(mine: number) {
  themeSheets = sheets(loaded!.spec.themes[theme]);
  registerFonts(loaded!.spec.themes[theme]);
  const list = boardFrames().filter((f) => f.cell);
  let done = 0;
  for (const f of list) {
    if (mine !== opens) return;
    say(`Measuring ${++done}/${list.length}`);
    if (!sizes.has(f.key)) sizes.set(f.key, await measure(f));
  }
  if (mine !== opens) return;
  build();
  show(fit(board.size, viewportSize()));
  say("");
}

form.addEventListener("submit", (e) => {
  e.preventDefault();
  open(path.value).catch(report);
});
themeSelect.addEventListener("change", () => {
  theme = themeSelect.value;
  arrange(++opens).catch(report);
});

const centre = () => [viewport.clientWidth / 2, viewport.clientHeight / 2] as const;
$("zoom-in").addEventListener("click", () => show(zoomAt(view, STEP, ...centre())));
$("zoom-out").addEventListener("click", () => show(zoomAt(view, 1 / STEP, ...centre())));
$("fit").addEventListener("click", () => show(fit(board.size, viewportSize())));
$("actual").addEventListener("click", () => show(actual(board.size, viewportSize())));
document.addEventListener("keydown", (e) => {
  if (e.target instanceof HTMLInputElement || e.metaKey || e.ctrlKey) return;
  if (e.code === "Space") grab.classList.add("space");
  const keys: Record<string, () => View> = {
    "+": () => zoomAt(view, STEP, ...centre()),
    "=": () => zoomAt(view, STEP, ...centre()),
    "-": () => zoomAt(view, 1 / STEP, ...centre()),
    "0": () => fit(board.size, viewportSize()),
    "1": () => actual(board.size, viewportSize()),
  };
  if (keys[e.key]) show(keys[e.key]());
});
document.addEventListener("keyup", (e) => {
  if (e.code === "Space") grab.classList.remove("space");
});

grab.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    const box = viewport.getBoundingClientRect();
    show(zoomAt(view, wheelFactor(e.ctrlKey ? e.deltaY * 4 : e.deltaY), e.clientX - box.left, e.clientY - box.top));
  },
  { passive: false },
);
grab.addEventListener("pointerdown", (e) => {
  grab.setPointerCapture(e.pointerId);
  grab.classList.add("dragging");
});
grab.addEventListener("pointermove", (e) => {
  if (grab.hasPointerCapture(e.pointerId)) show(panBy(view, e.movementX, e.movementY));
});
grab.addEventListener("pointerup", () => grab.classList.remove("dragging"));
window.addEventListener("resize", () => show(view));

const DEFAULT_SPEC = "spacex";
const params = new URLSearchParams(location.search);
const dir = params.get("spec") ?? DEFAULT_SPEC;
const urlScreen = params.get("screen") ?? undefined;
const urlBp = params.get("bp") ?? undefined;
path.value = dir;
open(dir, urlScreen, urlBp).catch((e) => {
  if (params.has("spec")) return report(e);
  path.value = "";
  say("");
});
show(view);
