import { describe, expect, it } from "vitest";
import type { CellRef, Spec } from "../src/api";
import {
  COMPONENT_SIZE,
  FRAME_TITLE,
  type Frame,
  type Placed,
  cellKey,
  frameAt,
  frameMode,
  frames,
  layout,
  live,
  screenFrame,
  sections,
} from "../src/board";

const node = (component: string, children?: Spec["screens"][string]["body"]) => ({ component, children });

const spec: Spec = {
  name: "fixture",
  breakpoints: { desktop: { width: 1280, height: 800 }, mobile: { width: 390, height: 844 } },
  themes: { dark: {}, light: {} },
  components: {
    page: { primitive: "stack" },
    header: { primitive: "stack", children: [node("brand"), node("button")] },
    pricing: { primitive: "stack", children: [node("title"), node("tiers")] },
    tiers: { primitive: "grid", children: [node("card"), node("card")] },
    footer: { primitive: "stack", children: [node("cta")] },
    cta: { primitive: "stack", children: [node("button")] },
    brand: { primitive: "link" },
    title: { primitive: "heading" },
    card: { primitive: "card" },
    button: { primitive: "button", variants: { primary: {}, ghost: {} }, states: { default: {}, hover: {} } },
  },
  screens: { home: { title: "Home", body: [node("header"), node("main", [node("pricing")]), node("footer")] } },
};

const cells: CellRef[] = [];
for (const theme of ["dark", "light"]) {
  for (const breakpoint of ["desktop", "mobile"]) {
    cells.push({ screen: "home", breakpoint, theme });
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

const overlaps = (a: Placed, b: Placed) =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y - FRAME_TITLE < b.y + b.height && b.y - FRAME_TITLE < a.y + a.height;

describe("sections", () => {
  it("are the components that hold children, in the order the screens render them", () => {
    expect(sections(spec)).toEqual(["header", "pricing", "tiers", "footer", "cta"]);
  });
});

describe("frames", () => {
  const list = frames(spec, cells, "dark", ["colors"]);

  it("give every page, section and component cell of the theme a frame, once", () => {
    const rendered = list.filter((f) => f.cell).map((f) => cellKey(f.cell!));
    const theme = cells.filter((c) => c.theme === "dark").map(cellKey);
    expect(new Set(rendered)).toEqual(new Set(theme));
    expect(rendered).toHaveLength(theme.length);
  });

  it("put screens under Pages, components that hold children under Sections, the rest under Components", () => {
    const region = (group: string) => new Set(list.filter((f) => f.group === group).map((f) => f.region));
    expect(region("home")).toEqual(new Set(["Pages"]));
    for (const s of ["header", "pricing", "tiers", "footer", "cta"]) expect(region(s)).toEqual(new Set(["Sections"]));
    for (const c of ["page", "brand", "title", "card", "button"]) expect(region(c)).toEqual(new Set(["Components"]));
    expect(list.filter((f) => f.group === "button")).toHaveLength(8);
    expect(list.at(-1)).toMatchObject({ region: "Tokens", sheet: "colors" });
  });
});

describe("layout", () => {
  const board = layout(frames(spec, cells, "dark", ["colors", "type"]), (f) => (f.cell ? sized(f) : { width: 600, height: 400 }));

  it("keeps every frame and its title clear of every other", () => {
    for (const [i, a] of board.frames.entries()) {
      for (const b of board.frames.slice(i + 1)) expect(overlaps(a, b), `${a.key} / ${b.key}`).toBe(false);
    }
  });

  it("stacks the regions top to bottom, each holding only its frames", () => {
    expect(board.regions.map((r) => r.region)).toEqual(["Pages", "Sections", "Components", "Tokens"]);
    for (const [i, r] of board.regions.entries()) {
      if (i) expect(r.y).toBeGreaterThan(board.regions[i - 1].y + board.regions[i - 1].height);
      for (const f of board.frames.filter((f) => f.region === r.region)) {
        expect(f.y).toBeGreaterThanOrEqual(r.y);
        expect(f.y + f.height).toBeLessThanOrEqual(r.y + r.height);
      }
    }
  });

  it("sizes pages and sections to their breakpoint and fits the board around everything", () => {
    const desktop = board.frames.find((f) => f.key === "component:pricing/desktop/dark")!;
    expect([desktop.width, desktop.height]).toEqual([1280, 800]);
    for (const f of board.frames) {
      expect(f.x + f.width).toBeLessThanOrEqual(board.size.width);
      expect(f.y + f.height).toBeLessThanOrEqual(board.size.height);
    }
  });

  it("finds the frame under a point, title band included, and brings only readable frames to life", () => {
    const f = board.frames[0];
    expect(frameAt(board, f.x + 1, f.y - FRAME_TITLE + 1)?.key).toBe(f.key);
    expect(frameAt(board, -10, -10)).toBeUndefined();
    const viewport = { width: 1600, height: 900 };
    expect(live(board, { x: 0, y: 0, scale: 0.02 }, viewport)).toEqual([]);
    const close = live(board, { x: -f.x, y: -f.y, scale: 1 }, viewport);
    expect(close[0].key).toBe(f.key);
  });
});

describe("screenFrame", () => {
  it("gives the one frame a deep link names, and nothing for a screen or breakpoint the spec lacks", () => {
    const f = screenFrame(spec, "home", "mobile", "dark");
    expect(f?.cell).toEqual({ screen: "home", breakpoint: "mobile", theme: "dark" });
    expect(f?.page).toBe(true);
    expect(screenFrame(spec, "missing", "mobile", "dark")).toBeUndefined();
    expect(screenFrame(spec, "home", "watch", "dark")).toBeUndefined();
  });
});

describe("frameMode", () => {
  it("a frame shows a failed or rendering state immediately, never sitting in indefinite skeleton hatching", () => {
    expect(frameMode({ live: false, thumb: false, failed: false, near: false })).toBe("skeleton");
    expect(frameMode({ live: false, thumb: false, failed: false, near: true })).toBe("rendering");
    expect(frameMode({ live: false, thumb: false, failed: true, near: true })).toBe("failed");
    expect(frameMode({ live: false, thumb: true, failed: false, near: true })).toBe("thumb");
    expect(frameMode({ live: true, thumb: true, failed: true, near: true })).toBe("live");
  });
});
