export type View = { x: number; y: number; scale: number };
export type Size = { width: number; height: number };

export const MIN_SCALE = 0.01;
export const MAX_SCALE = 8;
export const STEP = 1.25;
export const MARGIN = 24;
const WHEEL_RATE = 0.002;

export const clampScale = (scale: number) =>
  Number.isFinite(scale) ? Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale)) : 1;

/** The content point under viewport point (px, py). */
export function toContent(view: View, px: number, py: number): [number, number] {
  return [(px - view.x) / view.scale, (py - view.y) / view.scale];
}

/** Scales by `factor` about viewport point (px, py), which stays over the same content point. */
export function zoomAt(view: View, factor: number, px: number, py: number): View {
  const scale = clampScale(view.scale * factor);
  const k = scale / view.scale;
  return { x: px - (px - view.x) * k, y: py - (py - view.y) * k, scale };
}

export function panBy(view: View, dx: number, dy: number): View {
  return { ...view, x: view.x + dx, y: view.y + dy };
}

/** A wheel delta as a zoom factor; opposite deltas cancel. */
export const wheelFactor = (deltaY: number) => Math.exp(-deltaY * WHEEL_RATE);

/** The largest scale up to 1 that shows all of `content` inside `viewport`, centred horizontally, at the top. */
export function fit(content: Size, viewport: Size): View {
  if (content.width <= 0 || content.height <= 0 || viewport.width <= 0 || viewport.height <= 0) {
    return { x: MARGIN, y: MARGIN, scale: 1 };
  }
  const scale = clampScale(
    Math.min(1, (viewport.width - 2 * MARGIN) / content.width, (viewport.height - 2 * MARGIN) / content.height),
  );
  return { x: (viewport.width - content.width * scale) / 2, y: MARGIN, scale };
}

/** Actual size, centred horizontally, at the top. */
export function actual(content: Size, viewport: Size): View {
  return { x: (viewport.width - content.width) / 2, y: MARGIN, scale: 1 };
}
