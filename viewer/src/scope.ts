import { type Board, type Frame, type Placed, type Region, cellKey } from "./board";
import { clampScale, type Size, type View } from "./view";

export type ScopeFrame = { key: string; title: string };
export type ScopeGroup = { group: string; frames: ScopeFrame[] };
export type ScopeRegion = { region: Region; count: number; groups: ScopeGroup[] };

/** The theme-free name a link gives `frame`, so it names the same frame in every theme. */
export const frameId = (frame: Frame) => (frame.cell ? cellKey({ ...frame.cell, theme: "" }) : frame.key);

/** The frame of `board` that `id` names, if any. */
export const findFrame = (board: Board, id: string) => board.frames.find((f) => frameId(f) === id);

/** The board's frames grouped by region then group, each counted; token sheets keep their sheet frames. */
export function scopeOf(board: Board): ScopeRegion[] {
  const out: ScopeRegion[] = [];
  const regions = [...new Set(board.frames.map((f) => f.region))] as Region[];
  for (const region of regions) {
    const mine = board.frames.filter((f) => f.region === region);
    const groupNames = [...new Set(mine.map((f) => f.group))];
    const groups = groupNames.map((group) => ({
      group,
      frames: mine.filter((f) => f.group === group).map((f) => ({ key: frameId(f), title: f.title })),
    }));
    out.push({ region, count: mine.length, groups });
  }
  return out;
}

/** `regions` narrowed to groups and frames whose title or group name contains `query`, case-insensitively. */
export function filterScope(regions: ScopeRegion[], query: string): ScopeRegion[] {
  const q = query.trim().toLowerCase();
  if (!q) return regions;
  return regions
    .map((r) => {
      const groups = r.groups
        .map((g) => ({
          group: g.group,
          frames: g.frames.filter((f) => f.title.toLowerCase().includes(q) || g.group.toLowerCase().includes(q)),
        }))
        .filter((g) => g.frames.length > 0);
      return { region: r.region, groups, count: groups.reduce((n, g) => n + g.frames.length, 0) };
    })
    .filter((r) => r.groups.length > 0);
}

/** The `&frame=` a link opens on, if it names one. */
export function initialFrame(params: URLSearchParams): string | undefined {
  return params.get("frame") ?? undefined;
}

/** The `&theme=` a link names when `themes` has it, else the first theme. */
export function initialTheme(params: URLSearchParams, themes: string[]): string {
  const named = params.get("theme");
  return named !== null && themes.includes(named) ? named : themes[0];
}

/** The query string `current` becomes once `name` is `value`, or without `name` when `value` is undefined. */
export function withParam(current: string, name: string, value: string | undefined): string {
  const params = new URLSearchParams(current);
  if (value === undefined) params.delete(name);
  else params.set(name, value);
  return `?${params}`;
}

const FRAME_MARGIN = 80;

/** The view that zooms to and fits `frame`, centred in `viewport`. */
export function fitFrame(frame: Placed, viewport: Size): View {
  if (frame.width <= 0 || frame.height <= 0 || viewport.width <= 0 || viewport.height <= 0) {
    return { x: FRAME_MARGIN, y: FRAME_MARGIN, scale: 1 };
  }
  const scale = clampScale(
    Math.min(1, (viewport.width - 2 * FRAME_MARGIN) / frame.width, (viewport.height - 2 * FRAME_MARGIN) / frame.height),
  );
  return {
    x: viewport.width / 2 - (frame.x + frame.width / 2) * scale,
    y: viewport.height / 2 - (frame.y + frame.height / 2) * scale,
    scale,
  };
}
