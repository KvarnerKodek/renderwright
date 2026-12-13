import { describe, expect, it } from "vitest";
import type { CellRef, Spec } from "../src/api";
import { type Board, COMPONENT_SIZE, type Frame, type Placed, frames, layout } from "../src/board";
import { filterScope, findFrame, fitFrame, frameId, initialFrame, initialTheme, scopeOf, withParam } from "../src/scope";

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

describe("initialFrame / initialTheme / withParam", () => {
  it("reads the &frame= a link names", () => {
    expect(initialFrame(new URLSearchParams("spec=sample/design&frame=tokens:colors"))).toBe("tokens:colors");
    expect(initialFrame(new URLSearchParams("spec=sample/design"))).toBeUndefined();
  });

  it("reads the &theme= a link names, else the first theme", () => {
    expect(initialTheme(new URLSearchParams("theme=dark"), ["light", "dark"])).toBe("dark");
    expect(initialTheme(new URLSearchParams("theme=sepia"), ["light", "dark"])).toBe("light");
    expect(initialTheme(new URLSearchParams(""), ["light", "dark"])).toBe("light");
  });

  it("sets a parameter on the query string, keeping the rest, and clears it for undefined", () => {
    expect(withParam("?spec=sample/design", "frame", "tokens:colors")).toBe("?spec=sample%2Fdesign&frame=tokens%3Acolors");
    expect(withParam("?spec=sample/design&frame=tokens:colors", "frame", undefined)).toBe("?spec=sample%2Fdesign");
  });
});

describe("a real board", () => {
  const spec: Spec = {
    name: "fixture",
    breakpoints: { desktop: { width: 1280, height: 800 }, phone: { width: 390, height: 844 } },
    themes: { light: {}, dark: {} },
    components: {
      header: { primitive: "stack", children: [{ component: "button" }] },
      card: { primitive: "card" },
      button: { primitive: "button", variants: { primary: {}, ghost: {} }, states: { default: {}, hover: {} } },
    },
    screens: { home: { title: "Home", body: [{ component: "header" }] }, about: { title: "About", body: [] } },
  };
  const cells: CellRef[] = [];
  for (const theme of Object.keys(spec.themes)) {
    for (const breakpoint of Object.keys(spec.breakpoints)) {
      for (const screen of Object.keys(spec.screens)) cells.push({ screen, breakpoint, theme });
      for (const [name, c] of Object.entries(spec.components)) {
        const variants = Object.keys(c.variants ?? {});
        const states = Object.keys(c.states ?? {});
        for (const variant of variants.length ? variants : [undefined]) {
          for (const state of states.length ? states : [undefined]) cells.push({ component: name, variant, state, breakpoint, theme });
        }
      }
    }
  }
  const sized = (f: Frame) => (f.page ? spec.breakpoints[f.cell!.breakpoint] : COMPONENT_SIZE);
  const boardOf = (theme: string) => layout(frames(spec, cells, theme, ["colors", "type"]), sized);
  const keys = (b: Board) => scopeOf(b).flatMap((r) => r.groups.flatMap((g) => g.frames.map((f) => f.key)));

  it("gives every frame on the board exactly one entry, in every theme", () => {
    for (const theme of ["light", "dark"]) {
      const b = boardOf(theme);
      const listed = keys(b);
      expect(new Set(listed).size).toBe(listed.length);
      expect([...listed].sort()).toEqual(b.frames.map(frameId).sort());
      expect(listed).toHaveLength(4 + 2 + 10 + 2);
    }
  });

  it("lists screens, components with each variant and state, and token sheets, counted", () => {
    const regions = scopeOf(boardOf("dark"));
    expect(regions.map((r) => [r.region, r.count])).toEqual([["Pages", 4], ["Sections", 2], ["Components", 10], ["Tokens", 2]]);
    const button = regions.find((r) => r.region === "Components")!.groups.find((g) => g.group === "button")!;
    expect(button.frames.map((f) => f.title)).toContain("button · ghost · hover · phone");
  });

  it("fits each entry's own frame, in the theme on show", () => {
    for (const theme of ["light", "dark"]) {
      const b = boardOf(theme);
      for (const key of keys(b)) {
        const frame = findFrame(b, key)!;
        expect(frameId(frame)).toBe(key);
        expect(frame.cell === undefined || frame.cell.theme === theme).toBe(true);
        const view = fitFrame(frame, { width: 1600, height: 900 });
        expect(view.x + (frame.x + frame.width / 2) * view.scale).toBeCloseTo(800);
        expect(view.y + (frame.y + frame.height / 2) * view.scale).toBeCloseTo(450);
      }
    }
  });

  it("opens a &frame= link on the frame it names, whichever theme it was shared from", () => {
    const dark = boardOf("dark");
    const picked = dark.frames.find((f) => f.cell?.component === "button" && f.cell.variant === "ghost" && f.cell.state === "hover")!;
    const link = withParam(withParam("?spec=sample/design", "theme", "dark"), "frame", frameId(picked));
    const params = new URLSearchParams(link);
    const theme = initialTheme(params, Object.keys(spec.themes));
    expect(theme).toBe("dark");
    expect(findFrame(boardOf(theme), initialFrame(params)!)).toEqual(picked);
    const light = findFrame(boardOf("light"), frameId(picked))!;
    expect(light.cell).toEqual({ ...picked.cell, theme: "light" });
  });

  it("finds no frame for a name the board lacks", () => {
    expect(findFrame(boardOf("dark"), "component:missing/desktop")).toBeUndefined();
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
