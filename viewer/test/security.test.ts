import { describe, expect, it } from "vitest";
import { cellKey, sections } from "../src/board";
import { choose } from "../src/cells";
import { pngFilename, zipFilename } from "../src/download";
import { fitFrame } from "../src/scope";
import { tokens } from "../src/tokens";
import { clampScale, fit } from "../src/view";

describe("security and soundness invariants", () => {
  it("distinguishes variant-only and state-only cellKey values", () => {
    const v = cellKey({ component: "btn", variant: "hover", breakpoint: "desktop", theme: "dark" });
    const s = cellKey({ component: "btn", state: "hover", breakpoint: "desktop", theme: "dark" });
    expect(v).not.toBe(s);
  });

  it("terminates sections() on cyclic unvalidated components", () => {
    const out = sections({
      name: "cyc",
      breakpoints: {},
      themes: {},
      components: {
        a: { primitive: "stack", children: [{ component: "a" }] },
      },
      screens: {
        home: { title: "Home", body: [{ component: "a" }] },
      },
    });
    expect(out).toEqual(["a"]);
  });

  it("handles empty cells in choose() without throwing", () => {
    expect(choose([], {})).toBeUndefined();
  });

  it("keeps fit, fitFrame and clampScale finite on zero sizes and NaN", () => {
    expect(clampScale(Number.NaN)).toBe(1);
    const v1 = fit({ width: 0, height: 0 }, { width: 48, height: 48 });
    expect(Number.isFinite(v1.scale) && Number.isFinite(v1.x) && Number.isFinite(v1.y)).toBe(true);
    const v2 = fitFrame(
      { key: "k", region: "Components", group: "g", title: "t", page: false, x: 0, y: 0, width: 0, height: 0 },
      { width: 800, height: 600 },
    );
    expect(Number.isFinite(v2.scale) && Number.isFinite(v2.x) && Number.isFinite(v2.y)).toBe(true);
  });

  it("sanitizes degenerate download filenames", () => {
    expect(zipFilename({ name: "", breakpoints: {}, themes: {}, components: {}, screens: {} })).toBe("spec.zip");
    expect(zipFilename({ name: "..", breakpoints: {}, themes: {}, components: {}, screens: {} })).toBe("spec.zip");
    expect(
      pngFilename({ key: "...hidden", region: "Pages", group: "g", title: "t", page: true }),
    ).toBe("hidden.png");
  });

  it("does not resolve Object.prototype keys via token aliases", () => {
    const out = tokens({ a: { $type: "color", $value: "{constructor}" } });
    expect(out[0].value).toBe("{constructor}");
  });
});
