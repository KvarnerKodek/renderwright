import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as api from "../src/api";
import { operation, undocumented, type Api } from "./conformance";

const root = join(import.meta.dirname, "..");
const document: Api = JSON.parse(readFileSync(join(root, "openapi.json"), "utf8"));

function sources(): Record<string, string> {
  const out: Record<string, string> = {};
  for (const file of readdirSync(join(root, "src"), { recursive: true, encoding: "utf8" })) {
    if (/\.(ts|js)$/.test(file)) out[relative(root, join(root, "src", file))] = readFileSync(join(root, "src", file), "utf8");
  }
  out["index.html"] = readFileSync(join(root, "index.html"), "utf8");
  return out;
}

describe("the viewer calls only documented /v1 operations", () => {
  it("in its sources", () => {
    expect(Object.keys(sources())).toContain("src/api.ts");
    expect(undocumented(sources(), document)).toEqual([]);
  });

  it.each([
    ["an undocumented path in the api module", "src/api.ts", 'request("GET", `/v1/specs/${seg(id)}/tree`);'],
    ["an undocumented method on a documented path", "src/api.ts", 'request("DELETE", `/v1/specs/${seg(id)}`);'],
    ["a path outside /v1", "src/api.ts", 'request("GET", "/health");'],
    ["a computed path", "src/api.ts", "request(method, path);"],
    ["a second fetch in the api module", "src/api.ts", 'fetch("/v1/health");'],
    ["a fetch elsewhere", "src/main.ts", 'fetch("/v1/specs/1/tree");'],
    ["a fetch to a documented path elsewhere", "src/main.ts", 'fetch("/v1/health");'],
    ["an XMLHttpRequest", "src/main.ts", "new XMLHttpRequest();"],
    ["an iframe pointed at the API", "src/main.ts", 'frame.src = "/v1/specs/1/render?format=html";'],
    ["a script loaded from the API", "index.html", '<script src="/v1/specs/1/viewer.js"></script>'],
    ["a new file with a fetch", "src/extra.ts", 'export const x = () => fetch("/v1/nope");'],
  ])("fails on %s", (_, file, added) => {
    const tree = sources();
    tree[file] = `${tree[file] ?? ""}\n${added}\n`;
    expect(undocumented(tree, document)).not.toEqual([]);
  });
});

describe("every api function requests what it names", () => {
  const cell: api.CellRef = { component: "button", variant: "primary", state: "hover", breakpoint: "desktop", theme: "dark" };
  const calls: Record<keyof typeof api, (() => Promise<unknown>) | undefined> = {
    load: () => api.load("spacex"),
    specs: () => api.specs(),
    spec: () => api.spec("1"),
    matrix: () => api.matrix("1"),
    renderHtml: () => api.renderHtml("1", cell),
    renderPng: () => api.renderPng("1", cell),
    zip: () => api.zip("1"),
    ApiError: undefined,
    fontUrl: undefined,
  };
  const fetch = vi.fn(async () => new Response("{}", { status: 200 }));
  vi.stubGlobal("fetch", fetch);
  afterEach(() => fetch.mockClear());

  it("covers every export", () => expect(Object.keys(calls).sort()).toEqual(Object.keys(api).sort()));

  it.each(Object.entries(calls).filter(([, call]) => call))("%s", async (_, call) => {
    await call!();
    expect(fetch).toHaveBeenCalledOnce();
    const [input, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
    const url = new URL(input, "http://viewer");
    const op = operation(document, init.method!, url.pathname);
    expect(op, `${init.method} ${url.pathname}`).toBeDefined();
    const params = new Set(op!.parameters?.filter((p) => p.in === "query").map((p) => p.name));
    for (const key of url.searchParams.keys()) expect(params, key).toContain(key);
  });

  it("points fonts at a documented path", () => {
    expect(operation(document, "GET", api.fontUrl("Inter.woff2"))).toBeDefined();
  });

  it("names a documented reply's errors in ApiError", async () => {
    fetch.mockResolvedValueOnce(new Response('{"errors":["spec.yaml:name: expected a string"]}', { status: 422 }));
    await expect(api.load("bad")).rejects.toMatchObject({ status: 422, errors: ["spec.yaml:name: expected a string"] });
  });
});
