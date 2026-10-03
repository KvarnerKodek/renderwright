import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { SpecEntry } from "../src/api";
import { DEFAULT_SPEC, entries, initialSpec, label, withSpec } from "../src/menu";

const document = JSON.parse(readFileSync(join(import.meta.dirname, "..", "openapi.json"), "utf8"));

const specs: SpecEntry[] = [
  { path: "renderwright/examples/spacex", name: "spacex" },
  { path: "jinni/design", name: "jinni" },
];

describe("GET /v1/specs in openapi.json", () => {
  it("lists entries of {path, name}, the shape the menu reads", () => {
    const listed = document.paths["/v1/specs"].get.responses["200"].content["application/json"].schema;
    expect(listed).toEqual({ type: "array", items: { $ref: "#/components/schemas/SpecEntry" } });
    const entry = document.components.schemas.SpecEntry;
    expect([...entry.required].sort()).toEqual(["name", "path"]);
    expect(entry.properties).toEqual({ name: { type: "string" }, path: { type: "string" } });
    const sample: SpecEntry = { path: "", name: "" };
    expect(Object.keys(sample).sort()).toEqual(Object.keys(entry.properties).sort());
  });
});

describe("initialSpec", () => {
  it("opens jinni/design when the query names none and it is listed", () => {
    expect(initialSpec(new URLSearchParams(""), specs)).toBe(DEFAULT_SPEC);
  });

  it("opens the first listed spec when jinni/design is not listed", () => {
    expect(initialSpec(new URLSearchParams(""), [specs[0]])).toBe("renderwright/examples/spacex");
  });

  it("opens nothing when nothing is listed", () => {
    expect(initialSpec(new URLSearchParams(""), [])).toBeUndefined();
  });

  it("opens the spec a ?spec= link names", () => {
    expect(initialSpec(new URLSearchParams("spec=renderwright/examples/spacex"), specs)).toBe("renderwright/examples/spacex");
  });
});

describe("entries", () => {
  it("are the listing when the opened spec is listed", () => {
    expect(entries(specs, "renderwright/examples/spacex")).toEqual(specs);
  });

  it("gain the spec a link names that the listing lacks, so the menu shows what is open", () => {
    expect(entries(specs, "some/other").map((s) => s.path)).toEqual([...specs.map((s) => s.path), "some/other"]);
  });
});

describe("label", () => {
  it("names a listed spec by its name and path", () => {
    expect(label("jinni/design", specs)).toBe("jinni");
  });

  it("adds the path when names collide", () => {
    expect(label("jinni/design", [...specs, { path: "jinni/other", name: "jinni" }])).toBe("jinni (jinni/design)");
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

  it("round-trips through initialSpec, so a shared link opens what the menu shows", () => {
    expect(initialSpec(new URLSearchParams(withSpec("", "renderwright/examples/spacex")), specs)).toBe("renderwright/examples/spacex");
  });
});
