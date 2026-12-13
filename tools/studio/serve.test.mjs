import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, writeFile, rm, symlink, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { studio } from "./serve.mjs";

test("All files require authorization and stay inside the mount", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "library-"));
  const root = join(dir, "public");
  await mkdir(root);
  await writeFile(join(root, "index.html"), "Library");
  await writeFile(join(dir, "private.html"), "Private");
  await symlink(join(dir, "private.html"), join(root, "escape.html"));
  const server = await studio(root, {
    prefix: "/app/",
    authorize: (req) => req.headers["x-identity"] === "reader",
  });
  t.after(async () => {
    server.close();
    await rm(dir, { recursive: true });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const url = "http://127.0.0.1:" + server.address().port;
  const headers = { "x-identity": "reader" };
  assert.equal((await fetch(url + "/app/index.html")).status, 401);
  for (const path of [
    "/",
    "/app/escape.html",
    "/app/..%2fprivate.html",
    "/app/.hidden.html",
  ]) {
    assert.equal((await fetch(url + path, { headers })).status, 404);
  }
  const r = await fetch(url + "/app/", { headers });
  assert.match(r.headers.get("cache-control"), /no-store/);
  assert.equal(await r.text(), "Library");
});
