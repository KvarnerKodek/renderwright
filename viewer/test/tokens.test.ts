import { describe, expect, it } from "vitest";
import { dimension, families, fontFamily, sheetSize, sheets, tokens } from "../src/tokens";

const theme = {
  color: {
    $type: "color",
    bg: { $value: "#050506", $description: "Page background" },
    accent: { $value: "#34e7b8" },
    "on-accent": { $value: "{color.bg}" },
  },
  brand: { $value: "{color.accent}" },
  font: { $type: "fontFamily", mono: { $value: ["JetBrains Mono", "monospace"] } },
  space: { $type: "dimension", "1": { $value: { value: 4, unit: "px" } }, "2": { $value: { value: 8, unit: "px" } } },
  radius: { $type: "dimension", full: { $value: { value: 999, unit: "px" } } },
  type: {
    $type: "typography",
    label: { $value: { fontFamily: "{font.mono}", fontSize: { value: 12, unit: "px" }, fontWeight: 400, lineHeight: 1.5 } },
  },
  duration: { $type: "duration", fast: { $value: { value: 100, unit: "ms" } } },
};

describe("tokens", () => {
  const all = tokens(theme);

  it("resolve aliases, at any depth, and keep what they point to", () => {
    expect(all.find((t) => t.path === "color.on-accent")).toEqual({ path: "color.on-accent", type: "color", value: "#050506", alias: "color.bg" });
    const label = all.find((t) => t.path === "type.label")!;
    expect((label.value as Record<string, unknown>).fontFamily).toEqual(["JetBrains Mono", "monospace"]);
  });

  it("take their type from the alias target when neither they nor their group set one", () => {
    expect(all.find((t) => t.path === "brand")).toMatchObject({ type: "color", value: "#34e7b8" });
  });

  it("keep descriptions", () => {
    expect(all.find((t) => t.path === "color.bg")?.description).toBe("Page background");
  });
});

describe("sheets", () => {
  it("are colours, the type scale, then one per top-level dimension group, leaving other types out", () => {
    const list = sheets(theme);
    expect(list.map((s) => [s.name, s.type, s.tokens.map((t) => t.path)])).toEqual([
      ["colors", "color", ["color.bg", "color.accent", "color.on-accent", "brand"]],
      ["type", "typography", ["type.label"]],
      ["space", "dimension", ["space.1", "space.2"]],
      ["radius", "dimension", ["radius.full"]],
    ]);
  });

  it("are sized to hold every token", () => {
    const [colors, type, space] = sheets(theme);
    const five = { ...colors, tokens: [...colors.tokens, colors.tokens[0]] };
    expect(sheetSize(colors)).toEqual({ width: 64 + 4 * 200 + 3 * 24, height: 64 + 176 });
    expect(sheetSize(five).height).toBe(64 + 2 * 176 + 24);
    expect(sheetSize(type).height).toBe(64 + 88);
    expect(sheetSize(space).height).toBe(64 + 2 * 56);
  });
});

describe("css values", () => {
  it("format dimensions and font families", () => {
    expect(dimension({ value: 12, unit: "px" })).toBe("12px");
    expect(fontFamily(["JetBrains Mono", "monospace"])).toBe('"JetBrains Mono", monospace');
    expect(families(theme)).toEqual(["JetBrains Mono"]);
  });

  it("requests vendored first-choice faces and skips system fallback families", () => {
    const fonts = { font: { $type: "fontFamily", sans: { $value: ["Geist", "system-ui", "-apple-system", "Segoe UI", "Roboto", "sans-serif"] }, mono: { $value: ["Geist Mono", "ui-monospace", "Menlo", "monospace"] } } };
    expect(families(fonts)).toEqual(["Geist", "Geist Mono"]);
  });
});
