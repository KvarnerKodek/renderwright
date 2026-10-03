import type { CellRef, Node, Spec } from "./api";
import type { Size, View } from "./view";

export const REGIONS = ["Pages", "Sections", "Components", "Tokens"] as const;
export type Region = (typeof REGIONS)[number];

export type Frame = {
  key: string;
  region: Region;
  group: string;
  title: string;
  /** The matrix cell it renders; token frames have none. */
  cell?: CellRef;
  /** Which token sheet it shows. */
  sheet?: string;
  /** Sized to the page (pages and sections) rather than to its content. */
  page: boolean;
};

export type Placed = Frame & { x: number; y: number; width: number; height: number };
export type RegionBox = { region: Region; x: number; y: number; width: number; height: number };
export type Board = { frames: Placed[]; regions: RegionBox[]; size: Size };

export const FRAME_GAP = 80;
export const GROUP_GAP = 200;
export const REGION_GAP = 480;
export const REGION_TITLE = 160;
export const FRAME_TITLE = 40;
export const MAX_ROW = 9000;
export const MAX_GROUP_ROW = 3200;
export const COMPONENT_SIZE: Size = { width: 320, height: 120 };

export const cellKey = (c: CellRef) =>
  [c.screen ? `screen:${c.screen}` : `component:${c.component}`, c.variant, c.state, c.breakpoint, c.theme]
    .filter(Boolean)
    .join("/");

const titleOf = (c: CellRef) =>
  [c.screen ?? c.component, c.variant, c.state, c.breakpoint].filter(Boolean).join(" · ");

/** Components that hold children, in the order a depth-first walk of the screens first renders them. */
export function sections(spec: Spec): string[] {
  const out: string[] = [];
  const walk = (nodes: Node[]) => {
    for (const node of nodes) {
      const component = spec.components[node.component];
      const body = node.children?.length ? node.children : (component?.children ?? []);
      if (!node.children?.length && component?.children?.length && !out.includes(node.component)) {
        out.push(node.component);
      }
      walk(body);
    }
  };
  for (const screen of Object.values(spec.screens)) walk(screen.body);
  for (const [name, c] of Object.entries(spec.components)) {
    if (c.children?.length && !out.includes(name)) out.push(name);
  }
  return out;
}

/** Every frame of the board for `theme`: pages, sections, components, then token sheets. */
export function frames(spec: Spec, cells: CellRef[], theme: string, sheets: string[]): Frame[] {
  const mine = cells.filter((c) => c.theme === theme);
  const held = sections(spec);
  const out: Frame[] = [];
  const add = (region: Region, group: string, cell: CellRef, page: boolean) =>
    out.push({ key: cellKey(cell), region, group, title: titleOf(cell), cell, page });
  for (const cell of mine.filter((c) => c.screen)) add("Pages", cell.screen!, cell, true);
  for (const name of held) {
    for (const cell of mine.filter((c) => c.component === name)) add("Sections", name, cell, true);
  }
  for (const name of Object.keys(spec.components).filter((n) => !held.includes(n))) {
    for (const cell of mine.filter((c) => c.component === name)) add("Components", name, cell, false);
  }
  for (const sheet of sheets) {
    out.push({ key: `tokens:${sheet}`, region: "Tokens", group: "tokens", title: sheet, sheet, page: false });
  }
  return out;
}

/** The sole frame for `screen` at `breakpoint`, for a URL that deep-links to one screen alone. */
export function screenFrame(spec: Spec, screen: string, breakpoint: string, theme: string): Frame | undefined {
  if (!spec.screens[screen] || !spec.breakpoints[breakpoint]) return undefined;
  const cell: CellRef = { screen, breakpoint, theme };
  return { key: cellKey(cell), region: "Pages", group: screen, title: screen, cell, page: true };
}

/** The size a frame shows at before it is measured. */
export function defaultSize(frame: Frame, spec: Spec): Size {
  const bp = frame.cell && spec.breakpoints[frame.cell.breakpoint];
  if (frame.page && bp) return { width: bp.width, height: bp.height };
  return COMPONENT_SIZE;
}

/**
 * Regions top to bottom, each under its title; in a region, groups left to right in rows of at
 * most MAX_ROW; in a group, frames left to right in rows of at most MAX_GROUP_ROW, each under its title.
 */
export function layout(list: Frame[], size: (f: Frame) => Size): Board {
  const placed: Placed[] = [];
  const regions: RegionBox[] = [];
  let top = 0;
  let width = 0;
  for (const region of REGIONS) {
    const mine = list.filter((f) => f.region === region);
    if (!mine.length) continue;
    const groups = [...new Set(mine.map((f) => f.group))];
    let x = 0;
    let y = top + REGION_TITLE;
    let rowHeight = 0;
    let regionWidth = 0;
    for (const group of groups) {
      const block = groupLayout(
        mine.filter((f) => f.group === group),
        size,
      );
      if (x > 0 && x + block.width > MAX_ROW) {
        x = 0;
        y += rowHeight + GROUP_GAP;
        rowHeight = 0;
      }
      for (const f of block.frames) placed.push({ ...f, x: f.x + x, y: f.y + y });
      x += block.width + GROUP_GAP;
      rowHeight = Math.max(rowHeight, block.height);
      regionWidth = Math.max(regionWidth, x - GROUP_GAP);
    }
    const height = y + rowHeight - top;
    regions.push({ region, x: 0, y: top, width: regionWidth, height });
    width = Math.max(width, regionWidth);
    top += height + REGION_GAP;
  }
  return { frames: placed, regions, size: { width, height: Math.max(0, top - REGION_GAP) } };
}

function groupLayout(list: Frame[], size: (f: Frame) => Size) {
  const frames: Placed[] = [];
  let x = 0;
  let y = 0;
  let rowHeight = 0;
  let width = 0;
  for (const frame of list) {
    const s = size(frame);
    if (x > 0 && x + s.width > MAX_GROUP_ROW) {
      x = 0;
      y += rowHeight + FRAME_GAP;
      rowHeight = 0;
    }
    frames.push({ ...frame, x, y: y + FRAME_TITLE, width: s.width, height: s.height });
    x += s.width + FRAME_GAP;
    rowHeight = Math.max(rowHeight, s.height + FRAME_TITLE);
    width = Math.max(width, x - FRAME_GAP);
  }
  return { frames, width, height: y + rowHeight };
}

/** A frame's box in viewport pixels. */
export function onScreen(f: Placed, view: View) {
  return { x: view.x + f.x * view.scale, y: view.y + f.y * view.scale, width: f.width * view.scale, height: f.height * view.scale };
}

/** Frames whose box comes within `margin` px of the viewport. */
export function near(board: Board, view: View, viewport: Size, margin = 200): Placed[] {
  return board.frames.filter((f) => {
    const b = onScreen(f, view);
    return b.x < viewport.width + margin && b.x + b.width > -margin && b.y < viewport.height + margin && b.y + b.height > -margin;
  });
}

export const LIVE_MIN_PX = 240;
export const MAX_LIVE = 6;

/** The rendered frames near the viewport big enough to read, closest to its centre first, at most MAX_LIVE. */
export function live(board: Board, view: View, viewport: Size): Placed[] {
  const cx = viewport.width / 2;
  const cy = viewport.height / 2;
  const distance = (f: Placed) => {
    const b = onScreen(f, view);
    return Math.hypot(b.x + b.width / 2 - cx, b.y + b.height / 2 - cy);
  };
  return near(board, view, viewport, 0)
    .filter((f) => f.cell && f.width * view.scale >= LIVE_MIN_PX)
    .sort((a, b) => distance(a) - distance(b))
    .slice(0, MAX_LIVE);
}

/** The frame under board point (x, y), if any. */
export function frameAt(board: Board, x: number, y: number): Placed | undefined {
  return board.frames.find((f) => x >= f.x && x <= f.x + f.width && y >= f.y - FRAME_TITLE && y <= f.y + f.height);
}

export type FrameMode = "skeleton" | "rendering" | "thumb" | "live" | "failed";

/**
 * What a frame shows right now: live or a thumbnail once fetched, a failure as soon as one is
 * known, otherwise rendering as soon as it is near enough to be worth fetching, so a frame never
 * sits in indefinite, unexplained hatching.
 */
export function frameMode(flags: { live: boolean; thumb: boolean; failed: boolean; near: boolean }): FrameMode {
  if (flags.live) return "live";
  if (flags.thumb) return "thumb";
  if (flags.failed) return "failed";
  if (flags.near) return "rendering";
  return "skeleton";
}
