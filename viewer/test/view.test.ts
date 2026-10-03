import { describe, expect, it } from "vitest";
import {
  MARGIN,
  MAX_SCALE,
  MIN_SCALE,
  actual,
  fit,
  onionSkin,
  panBy,
  toContent,
  wheelFactor,
  zoomAt,
  type View,
} from "../src/view";

const start: View = { x: 40, y: -120, scale: 0.5 };

describe("zoom", () => {
  it.each([
    [2, 300, 200],
    [0.5, 0, 0],
    [1.25, 1000, 750],
    [wheelFactor(-120), 17.5, 903],
  ])("by %f keeps the content point under (%f, %f) fixed", (factor, px, py) => {
    const before = toContent(start, px, py);
    const after = toContent(zoomAt(start, factor, px, py), px, py);
    expect(after[0]).toBeCloseTo(before[0], 9);
    expect(after[1]).toBeCloseTo(before[1], 9);
  });

  it("in then out by the same factor returns to the start", () => {
    const back = zoomAt(zoomAt(start, 1.25, 300, 200), 1 / 1.25, 300, 200);
    expect(back.x).toBeCloseTo(start.x, 9);
    expect(back.y).toBeCloseTo(start.y, 9);
    expect(back.scale).toBeCloseTo(start.scale, 9);
  });

  it("stops at its limits and keeps the point fixed there", () => {
    const big = zoomAt(start, 1e6, 300, 200);
    expect(big.scale).toBe(MAX_SCALE);
    expect(toContent(big, 300, 200)[0]).toBeCloseTo(toContent(start, 300, 200)[0], 9);
    expect(zoomAt(start, 1e-6, 300, 200).scale).toBe(MIN_SCALE);
  });

  it("from the wheel is symmetric", () => {
    expect(wheelFactor(100) * wheelFactor(-100)).toBeCloseTo(1, 12);
    expect(wheelFactor(100)).toBeLessThan(1);
    expect(wheelFactor(0)).toBe(1);
  });
});

describe("pan", () => {
  it("moves the content with the pointer at any scale", () => {
    const moved = panBy(start, 30, -12);
    expect(moved).toEqual({ x: 70, y: -132, scale: 0.5 });
    const [cx, cy] = toContent(start, 100, 100);
    expect(toContent(moved, 130, 88)).toEqual([cx, cy]);
  });
});

describe("fit", () => {
  const viewport = { width: 1200, height: 700 };

  it("shows a tall page whole, centred, inside the margin", () => {
    const view = fit({ width: 1280, height: 4000 }, viewport);
    expect(view.scale).toBeCloseTo((700 - 2 * MARGIN) / 4000, 12);
    expect(view.x + (1280 * view.scale) / 2).toBeCloseTo(600, 9);
    expect(view.y).toBe(MARGIN);
    expect(view.y + 4000 * view.scale).toBeCloseTo(700 - MARGIN, 9);
  });

  it("never enlarges a small render", () => {
    const view = fit({ width: 390, height: 300 }, viewport);
    expect(view).toEqual({ x: (1200 - 390) / 2, y: MARGIN, scale: 1 });
  });

  it("at actual size centres the page", () => {
    expect(actual({ width: 1280, height: 4000 }, viewport)).toEqual({ x: -40, y: MARGIN, scale: 1 });
  });
});

describe("onion-skin compare", () => {
  it("onion-skin compare overlays source and rendered frames aligned to the same frame size", () => {
    const frame = { width: 390, height: 844 };
    const skin = onionSkin(frame, 0.4);
    expect(skin.source).toEqual({ width: 390, height: 844, opacity: 1 });
    expect(skin.rendered).toEqual({ width: 390, height: 844, opacity: 0.4 });
  });

  it("clamps opacity to [0, 1]", () => {
    const frame = { width: 100, height: 200 };
    expect(onionSkin(frame, 1.5).rendered.opacity).toBe(1);
    expect(onionSkin(frame, -0.2).rendered.opacity).toBe(0);
  });
});
