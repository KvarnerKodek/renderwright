import "./style.css";
import * as api from "./api";
import { type Board, type Frame, type Placed, cellKey, defaultSize, frames, layout, live, near } from "./board";
import { canDownloadPng, pngFilename, zipFilename } from "./download";
import { entries, initialSpec, label, withSpec } from "./menu";
import { filterScope, findFrame, fitFrame, initialFrame, initialTheme, scopeOf, withParam } from "./scope";
import { SHEET_PADDING, SWATCH, type Sheet, dimension, families, fontFamily, sheetSize, sheets } from "./tokens";
import { STEP, actual, fit, panBy, wheelFactor, zoomAt, type Size, type View } from "./view";

const THUMB_WIDTH = 480;
const THUMB_WORKERS = 2;
/** Below this zoom frame titles are hidden, being wider than the frames they name. */
const FAR_SCALE = 0.1;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const specMenu = $<HTMLSelectElement>("spec-menu");
const themeSelect = $<HTMLSelectElement>("theme");
const viewport = $<HTMLElement>("viewport");
const stage = $<HTMLElement>("stage");
const grab = $<HTMLElement>("grab");
const measurer = $<HTMLIFrameElement>("measure");
const scaleOut = $<HTMLOutputElement>("scale");
const status = $<HTMLOutputElement>("status");
const scopePanel = $<HTMLElement>("scope-panel");
const scopeToggle = $<HTMLButtonElement>("scope-toggle");
const scopeFilter = $<HTMLInputElement>("scope-filter");
const scopeTree = $<HTMLElement>("scope-tree");
const downloadPng = $<HTMLButtonElement>("download-png");
const downloadZip = $<HTMLButtonElement>("download-zip");

type Loaded = { dir: string; id: string; spec: api.Spec; cells: api.CellRef[] };
type Shown = { el: HTMLElement; mode: "skeleton" | "thumb" | "live" | "" };

let loaded: Loaded | undefined;
let theme = "";
let board: Board = { frames: [], regions: [], size: { width: 0, height: 0 } };
let view: View = { x: 0, y: 0, scale: 1 };
let opens = 0;
let selected: string | undefined;
const sizes = new Map<string, Size>();
const htmls = new Map<string, Promise<string>>();
const thumbs = new Map<string, HTMLCanvasElement>();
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
  if (!htmls.has(key)) {
    const pending = api.renderHtml(loaded!.id, cell).catch((error) => {
      htmls.delete(key);
      throw error;
    });
    htmls.set(key, pending);
  }
  return htmls.get(key)!;
}

let measureQueue: Promise<unknown> = Promise.resolve();
let measureGen = 0;

/** Loads `doc` into the hidden iframe at the frame's breakpoint and reads the size it renders at. */
function measure(frame: Frame): Promise<Size> {
  const task = measureQueue.then(async (): Promise<Size> => {
    const gen = ++measureGen;
    const bp = loaded!.spec.breakpoints[frame.cell!.breakpoint];
    const doc = await html(frame.cell!);
    measurer.style.width = `${bp.width}px`;
    measurer.style.height = `${bp.height}px`;
    await new Promise<void>((done) => {
      measurer.onload = () => {
        if (gen === measureGen) done();
      };
      measurer.srcdoc = doc;
    });
    const inner = measurer.contentDocument!;
    await inner.fonts.ready;
    if (frame.page) return { width: Math.max(1, bp.width), height: Math.max(1, bp.height, inner.documentElement.scrollHeight) };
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
    return {
      width: Math.max(1, Math.min(bp.width, Math.ceil(right + left))),
      height: Math.max(1, Math.ceil(bottom + top)),
    };
  });
  measureQueue = task.catch(() => {});
  return task;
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
    label.dataset.key = f.key;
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
  applySelection();
}

function applySelection() {
  for (const node of stage.querySelectorAll<HTMLElement>(".frame.selected, .frame-title.selected")) {
    node.classList.remove("selected");
  }
  const frame = selected === undefined ? undefined : findFrame(board, selected);
  if (!frame) return;
  for (const node of stage.querySelectorAll<HTMLElement>(`[data-key="${CSS.escape(frame.key)}"]`)) {
    node.classList.add("selected");
  }
}

function renderScope() {
  const query = scopeFilter.value;
  const regions = filterScope(scopeOf(board), query);
  scopeTree.replaceChildren();
  for (const region of regions) {
    const details = el("details", "scope-region") as HTMLDetailsElement;
    details.open = true;
    const summary = document.createElement("summary");
    summary.textContent = `${region.region} (${region.count})`;
    details.append(summary);
    for (const group of region.groups) {
      const groupEl = el("div", "scope-group");
      if (group.frames.length > 1 || group.group !== group.frames[0]?.title) {
        groupEl.append(el("div", "scope-group-title", `${group.group} · ${group.frames.length}`));
      }
      for (const frame of group.frames) {
        const button = el("button", "scope-entry", frame.title) as HTMLButtonElement;
        button.type = "button";
        button.dataset.key = frame.key;
        button.classList.toggle("selected", frame.key === selected);
        button.addEventListener("click", () => selectFrame(frame.key));
        groupEl.append(button);
      }
      details.append(groupEl);
    }
    scopeTree.append(details);
  }
}

/** Selects, highlights and fits the frame `id` names, and links it; without such a frame, fits the board and unlinks it. */
function selectFrame(id: string | undefined) {
  const frame = id === undefined ? undefined : findFrame(board, id);
  selected = frame && id;
  applySelection();
  for (const button of scopeTree.querySelectorAll<HTMLButtonElement>(".scope-entry")) {
    button.classList.toggle("selected", button.dataset.key === selected);
  }
  history.replaceState(null, "", withParam(location.search, "frame", selected));
  show(frame ? fitFrame(frame, viewportSize()) : fit(board.size, viewportSize()));
  downloadPng.disabled = !frame || !canDownloadPng(frame);
}

const el = (tag: string, className: string, text?: string) => {
  const e = document.createElement(tag);
  e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
};

const HEX_COLOR = /^#(?:[0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
const CSS_LEN = /^-?\d+(?:\.\d+)?(?:px|rem|em|%)$/;

/** A token sheet drawn from the resolved tokens: swatches, type specimens or dimension bars. */
function drawSheet(sheet: Sheet): HTMLElement {
  const root = el("div", `sheet sheet-${sheet.type}`);
  root.style.padding = `${SHEET_PADDING}px`;
  for (const t of sheet.tokens) {
    if (sheet.type === "color") {
      const cell = el("div", "swatch");
      Object.assign(cell.style, { width: `${SWATCH.width}px`, height: `${SWATCH.height}px` });
      const chip = el("div", "chip");
      const raw = String(t.value);
      if (HEX_COLOR.test(raw)) chip.style.setProperty("--chip", raw);
      cell.append(chip, el("div", "name", t.path), el("div", "value", t.alias ? `${t.value} ← {${t.alias}}` : raw));
      root.append(cell);
    } else if (sheet.type === "typography") {
      const v = typeof t.value === "object" && t.value !== null && !Array.isArray(t.value) ? (t.value as Record<string, unknown>) : {};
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
      const dim = dimension(t.value);
      if (CSS_LEN.test(dim)) mark.style.setProperty("--size", dim);
      row.append(el("div", "name", t.path), mark, el("div", "value", dim));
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

/** Gives each frame its content: a live document when near and readable, else its thumbnail or a skeleton. */
function draw() {
  if (!loaded) return;
  const size = viewportSize();
  const liveKeys = new Set(live(board, view, size).map((f) => f.key));
  const nearKeys = new Set(near(board, view, size).map((f) => f.key));
  for (const f of board.frames.filter((f) => f.cell)) {
    const s = shown.get(f.key)!;
    const mode = liveKeys.has(f.key) ? "live" : thumbs.has(f.key) ? "thumb" : "skeleton";
    if (mode === s.mode) continue;
    s.mode = mode;
    s.el.classList.toggle("skeleton", mode === "skeleton");
    if (mode === "live") goLive(f, s.el);
    else if (mode === "thumb") s.el.replaceChildren(thumbs.get(f.key)!);
    else s.el.replaceChildren();
    if (mode === "skeleton" && nearKeys.has(f.key)) want(f);
  }
  for (const key of nearKeys) if (!thumbs.has(key)) want(board.frames.find((f) => f.key === key)!);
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
      if (opened === opens) report(error);
    },
  );
  el.replaceChildren(frame);
}

let working = 0;
function want(f: Placed) {
  if (!f.cell || thumbs.has(f.key) || wanted.has(f.key)) return;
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
          if (s && s.mode === "skeleton") {
            s.mode = "thumb";
            s.el.classList.remove("skeleton");
            s.el.replaceChildren(canvas);
          }
        },
        (error) => {
          if (opened === opens) report(error);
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
  const fw = Math.max(1, f.width);
  const fh = Math.max(1, f.height);
  const width = Math.min(THUMB_WIDTH, fw);
  const height = Math.max(1, Math.round((fh * width) / fw));
  const bitmap = await createImageBitmap(png, 0, 0, fw, fh, { resizeWidth: width, resizeHeight: height, resizeQuality: "medium" });
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  canvas.getContext("2d")!.drawImage(bitmap, 0, 0);
  bitmap.close();
  return canvas;
}

async function open(dir: string) {
  const mine = ++opens;
  say("Loading…");
  const { id } = await api.load(dir);
  const [spec, cells] = await Promise.all([api.spec(id), api.matrix(id)]);
  if (mine !== opens) return;
  loaded = { dir, id, spec, cells };
  sizes.clear();
  htmls.clear();
  thumbs.clear();
  wanted.clear();
  const themes = Object.keys(spec.themes);
  themeSelect.replaceChildren(...themes.map((t) => new Option(t, t)));
  themeSelect.hidden = themes.length < 2;
  theme = themes.length ? initialTheme(new URLSearchParams(location.search), themes) : "";
  themeSelect.value = theme;
  history.replaceState(null, "", withParam(location.search, "theme", theme || undefined));
  await arrange(mine);
}

/** Measures every rendered frame of the current theme, then lays the board out and fits it. */
async function arrange(mine: number) {
  const group = theme ? loaded!.spec.themes[theme] : undefined;
  themeSheets = group ? sheets(group) : [];
  if (group) registerFonts(group);
  const list = boardFrames().filter((f) => f.cell);
  let done = 0;
  for (const f of list) {
    if (mine !== opens) return;
    say(`Measuring ${++done}/${list.length}`);
    if (!sizes.has(f.key)) {
      const measured = await measure(f);
      if (mine !== opens) return;
      sizes.set(f.key, measured);
    }
  }
  if (mine !== opens) return;
  build();
  renderScope();
  selectFrame(selected);
  say("");
}

specMenu.addEventListener("change", () => {
  const dir = specMenu.value;
  selected = undefined;
  history.replaceState(null, "", withSpec(location.search, dir));
  open(dir).catch(report);
});
themeSelect.addEventListener("change", () => {
  theme = themeSelect.value;
  history.replaceState(null, "", withParam(location.search, "theme", theme));
  arrange(++opens).catch(report);
});
scopeFilter.addEventListener("input", renderScope);
scopeToggle.addEventListener("click", () => {
  const collapsed = scopePanel.classList.toggle("collapsed");
  scopeToggle.setAttribute("aria-expanded", String(!collapsed));
});

const centre = () => [viewport.clientWidth / 2, viewport.clientHeight / 2] as const;
$("zoom-in").addEventListener("click", () => show(zoomAt(view, STEP, ...centre())));
$("zoom-out").addEventListener("click", () => show(zoomAt(view, 1 / STEP, ...centre())));
$("fit").addEventListener("click", () => show(fit(board.size, viewportSize())));
$("actual").addEventListener("click", () => show(actual(board.size, viewportSize())));

function saveAs(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

downloadPng.addEventListener("click", async () => {
  const frame = selected === undefined ? undefined : findFrame(board, selected);
  if (!loaded || !frame?.cell) return;
  try {
    saveAs(await api.renderPng(loaded.id, frame.cell), pngFilename(frame));
  } catch (e) {
    report(e);
  }
});

downloadZip.addEventListener("click", async () => {
  if (!loaded) return;
  try {
    saveAs(await api.zip(loaded.id), zipFilename(loaded.spec));
  } catch (e) {
    report(e);
  }
});
document.addEventListener("keydown", (e) => {
  if (
    e.target instanceof HTMLSelectElement ||
    e.target instanceof HTMLInputElement ||
    e.target instanceof HTMLTextAreaElement ||
    (e.target instanceof HTMLElement && e.target.isContentEditable) ||
    e.metaKey ||
    e.ctrlKey
  ) {
    return;
  }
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
grab.addEventListener("pointercancel", () => grab.classList.remove("dragging"));
window.addEventListener("resize", () => show(view));

async function init() {
  const list = await api.specs();
  const dir = initialSpec(new URLSearchParams(location.search), list);
  specMenu.replaceChildren(...entries(list, dir).map((s) => new Option(label(s.path, list), s.path)));
  if (dir === undefined) return say("No specs under the root");
  specMenu.value = dir;
  history.replaceState(null, "", withSpec(location.search, dir));
  selected = initialFrame(new URLSearchParams(location.search));
  await open(dir);
}

init().catch(report);
show(view);
