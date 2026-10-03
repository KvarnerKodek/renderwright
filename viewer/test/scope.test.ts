import { describe, expect, it } from "vitest";
import type { Board, Placed } from "../src/board";
import { filterScope, fitFrame, initialFrame, scopeOf, withFrame } from "../src/scope";

const placed = (over: Partial<Placed>): Placed => ({
  key: "k",
  region: "Components",
  group: "button",
  title: "button",
  page: false,
  x: 0,
  y: 0,
  width: 100,
  height: 50,
  ...over,
});

const board: Board = {
  frames: [
    placed({ key: "screen:home/desktop/dark", region: "Pages", group: "home", title: "Home · desktop", page: true, x: 0, y: 0, width: 1280, height: 800 }),
    placed({ key: "component:button/primary/default", region: "Components", group: "button", title: "button · primary · default", x: 1400, y: 0 }),
    placed({ key: "component:button/ghost/hover", region: "Components", group: "button", title: "button · ghost · hover", x: 1600, y: 0 }),
    placed({ key: "tokens:colors", region: "Tokens", group: "tokens", title: "colors", x: 0, y: 1000, width: 400, height: 300 }),
  ],
  regions: [],
  size: { width: 2000, height: 1400 },
};

describe("scopeOf", () => {
  it("groups the board's frames by region then group, each counted", () => {
    const regions = scopeOf(board);
    expect(regions.map((r) => r.region)).toEqual(["Pages", "Components", "Tokens"]);
    const components = regions.find((r) => r.region === "Components")!;
    expect(components.count).toBe(2);
    expect(components.groups).toEqual([{ group: "button", frames: [
      { key: "component:button/primary/default", title: "button · primary · default" },
      { key: "component:button/ghost/hover", title: "button · ghost · hover" },
    ] }]);
  });
});

describe("filterScope", () => {
  it("keeps only groups and frames whose title or group matches, case-insensitively", () => {
    const narrowed = filterScope(scopeOf(board), "GHOST");
    expect(narrowed).toHaveLength(1);
    expect(narrowed[0].region).toBe("Components");
    expect(narrowed[0].groups[0].frames).toEqual([{ key: "component:button/ghost/hover", title: "button · ghost · hover" }]);
  });

  it("returns every region unchanged for a blank query", () => {
    expect(filterScope(scopeOf(board), "  ")).toEqual(scopeOf(board));
  });

  it("drops a group entirely once no frame of it matches", () => {
    const narrowed = filterScope(scopeOf(board), "colors");
    expect(narrowed).toEqual([{ region: "Tokens", count: 1, groups: [{ group: "tokens", frames: [{ key: "tokens:colors", title: "colors" }] }] }]);
  });
});

describe("initialFrame / withFrame", () => {
  it("reads the &frame= a link names", () => {
    expect(initialFrame(new URLSearchParams("spec=jinni/design&frame=tokens:colors"))).toBe("tokens:colors");
    expect(initialFrame(new URLSearchParams("spec=jinni/design"))).toBeUndefined();
  });

  it("sets frame= on the query string, keeping the rest, and clears it for undefined", () => {
    expect(withFrame("?spec=jinni/design", "tokens:colors")).toBe("?spec=jinni%2Fdesign&frame=tokens%3Acolors");
    expect(withFrame("?spec=jinni/design&frame=tokens:colors", undefined)).toBe("?spec=jinni%2Fdesign");
  });
});

describe("fitFrame", () => {
  it("centres the frame in the viewport at a scale that fits it", () => {
    const frame = board.frames[0];
    const view = fitFrame(frame, { width: 1600, height: 900 });
    const cx = view.x + (frame.x + frame.width / 2) * view.scale;
    const cy = view.y + (frame.y + frame.height / 2) * view.scale;
    expect(cx).toBeCloseTo(800);
    expect(cy).toBeCloseTo(450);
    expect(view.scale).toBeLessThanOrEqual(1);
  });

  it("never scales past 1 for a frame smaller than the viewport", () => {
    const small = board.frames[1];
    const view = fitFrame(small, { width: 1600, height: 900 });
    expect(view.scale).toBe(1);
  });
});
