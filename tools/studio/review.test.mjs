import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, writeFile, readFile, mkdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { prepare, reviewServer } from "./review.mjs";
test("Review keeps old images out of the candidate and only publishes once", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "compare-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const [current, old, view] = ["current", "old", "view"].map((x) =>
    join(dir, x),
  );
  for (const folder of [old, current]) {
    await mkdir(folder);
    await writeFile(
      join(folder, "catalog.json"),
      JSON.stringify({
        items: [
          { id: "one", pages: ["preview.png"] },
          { id: folder === old ? "removed" : "new", cover: "preview.png" },
        ],
      }),
    );
    await writeFile(
      join(folder, "preview.png"),
      folder === old ? "before" : "after",
    );
  }
  const diff = await prepare(current, old, view);
  assert.equal(diff.review, "1 new · 1 changed · 1 removed");
  assert.equal(
    await readFile(join(view, diff.items[0].previous[0]), "utf8"),
    "before",
  );
  assert.equal(
    JSON.parse(await readFile(join(current, "catalog.json"))).review,
    undefined,
  );
  let count = 0;
  const { server, url } = await reviewServer(view, () => {
    count++;
  });
  t.after(() => server.close());
  const headers = { Origin: new URL(url).origin, "X-Studio-Action": "publish" };
  const post = async (h) =>
    (await fetch(url + "publish", { method: "POST", headers: h })).status;
  assert.equal((await fetch(new URL("/catalog.json", url))).status, 401);
  assert.equal(await post({}), 403);
  assert.equal(await post({ ...headers, Origin: "https://example.test" }), 403);
  assert.equal(await post(headers), 204);
  assert.equal(await post(headers), 409);
  assert.equal(count, 1);
});
test("A linked review entry point runs its argument checks", async (t) => {
  const { symlink } = await import("node:fs/promises");
  const { spawnSync } = await import("node:child_process");
  const dir = await mkdtemp(join(tmpdir(), "entry-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const file = join(dir, "review.mjs");
  await symlink(new URL("./review.mjs", import.meta.url), file);
  const result = spawnSync(process.execPath, [file], { encoding: "utf8" });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /Provide candidate/);
});
