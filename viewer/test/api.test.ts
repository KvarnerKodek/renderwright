import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, load, spec } from "../src/api";

describe("evicted specs", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("reloads the original path and retries after a cached id expires", async () => {
    const fetch = vi.fn()
      .mockResolvedValueOnce(Response.json({ id: "old", name: "fixture" }))
      .mockResolvedValueOnce(Response.json({ errors: ["no spec `old`"] }, { status: 404 }))
      .mockResolvedValueOnce(Response.json({ id: "new", name: "fixture" }))
      .mockResolvedValueOnce(Response.json({ name: "fixture" }));
    vi.stubGlobal("fetch", fetch);

    const loaded = await load("sample/design");
    await expect(spec(loaded.id)).resolves.toEqual({ name: "fixture" });
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([
      "/v1/specs",
      "/v1/specs/old",
      "/v1/specs",
      "/v1/specs/new",
    ]);
  });

  it("does not retry unrelated 404 responses", async () => {
    const fetch = vi.fn().mockResolvedValue(Response.json({ errors: ["bad cell"] }, { status: 404 }));
    vi.stubGlobal("fetch", fetch);
    await expect(spec("untracked")).rejects.toBeInstanceOf(ApiError);
    expect(fetch).toHaveBeenCalledTimes(1);
  });
});
