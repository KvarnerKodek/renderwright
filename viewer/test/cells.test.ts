import { describe, expect, it } from "vitest";
import type { CellRef } from "../src/api";
import { choose, options, screens } from "../src/cells";

const cells: CellRef[] = [];
for (const [variant, state] of [
  ["primary", "default"],
  ["primary", "hover"],
  ["ghost", "default"],
  ["ghost", "hover"],
]) {
  for (const breakpoint of ["desktop", "mobile"]) {
    for (const theme of ["dark", "light"]) cells.push({ component: "button", variant, state, breakpoint, theme });
  }
}
for (const breakpoint of ["desktop", "mobile"]) {
  for (const theme of ["dark", "light"]) {
    cells.push({ component: "card", breakpoint, theme }, { screen: "home", breakpoint, theme });
  }
}

describe("screens", () => {
  it("lists every screen of the served spec", () => {
    const served: CellRef[] = [
      { component: "button", variant: "primary", breakpoint: "desktop", theme: "dark" },
      { screen: "www", breakpoint: "desktop", theme: "dark" },
      { screen: "www", breakpoint: "mobile", theme: "light" },
      { screen: "design", breakpoint: "desktop", theme: "dark" },
      { screen: "biases", breakpoint: "desktop", theme: "dark" },
      { screen: "biases", breakpoint: "mobile", theme: "light" },
    ];
    expect(screens(served)).toEqual(["www", "design", "biases"]);
  });

  it("is empty when the spec has no screens", () => {
    expect(screens(cells.filter((c) => c.component))).toEqual([]);
  });
});

describe("options", () => {
  it("lists every target and what the chosen one renders in", () => {
    expect(options(cells, "component:button")).toEqual({
      targets: ["component:button", "component:card", "screen:home"],
      variants: ["primary", "ghost"],
      states: ["default", "hover"],
      breakpoints: ["desktop", "mobile"],
      themes: ["dark", "light"],
    });
  });

  it("offers no variant or state for a screen", () => {
    const o = options(cells, "screen:home");
    expect([o.variants, o.states]).toEqual([[], []]);
  });
});

describe("choose", () => {
  it("returns the exact cell when it exists", () => {
    const wanted = { target: "component:button", variant: "ghost", state: "hover", breakpoint: "mobile", theme: "light" };
    expect(choose(cells, wanted)).toEqual({ component: "button", variant: "ghost", state: "hover", breakpoint: "mobile", theme: "light" });
  });

  it("keeps breakpoint and theme when switching to a screen, dropping variant and state", () => {
    const wanted = { target: "screen:home", variant: "ghost", state: "hover", breakpoint: "mobile", theme: "light" };
    expect(choose(cells, wanted)).toEqual({ screen: "home", breakpoint: "mobile", theme: "light" });
  });

  it("falls back to the first screen for an unknown or missing target, and the first value of anything else", () => {
    const home = { screen: "home", breakpoint: "desktop", theme: "dark" };
    expect(choose(cells, { target: "screen:nope", theme: "sepia" })).toEqual(home);
    expect(choose(cells, {})).toEqual(home);
    const components = cells.filter((c) => c.component);
    expect(choose(components, {})).toEqual(components[0]);
    expect(choose([], {})).toBeUndefined();
  });
});
