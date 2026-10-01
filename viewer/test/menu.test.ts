import { describe, expect, it } from "vitest";
import type { SpecEntry } from "../src/api";
import { DEFAULT_SPEC, initialSpec, label, withSpec } from "../src/menu";

const specs: SpecEntry[] = [
  { path: "jinni/design", name: "jinni" },
  { path: "renderwright/examples/spacex", name: "spacex" },
];

describe("initialSpec", () => {
  it("opens jinni/design when the query names none", () => {
    expect(initialSpec(new URLSearchParams(""))).toBe(DEFAULT_SPEC);
  });

  it("opens the spec a ?spec= link names", () => {
    expect(initialSpec(new URLSearchParams("spec=renderwright/examples/spacex"))).toBe("renderwright/examples/spacex");
  });
});

describe("label", () => {
  it("names a listed spec by its name and path", () => {
    expect(label("jinni/design", specs)).toBe("jinni (jinni/design)");
  });

  it("falls back to the path alone for a spec the listing does not carry", () => {
    expect(label("some/other", specs)).toBe("some/other");
  });
});

describe("withSpec", () => {
  it("rewrites the link to select the spec picked from the menu", () => {
    expect(withSpec("", "jinni/design")).toBe("?spec=jinni%2Fdesign");
  });

  it("replaces an existing spec without disturbing other params", () => {
    expect(withSpec("?spec=old&zoom=2", "jinni/design")).toBe("?spec=jinni%2Fdesign&zoom=2");
  });
});
