import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, writeFile, readFile, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { PDFDocument, degrees } from "pdf-lib";
import { compose } from "./compose.mjs";

test("Overlay alignment and atomic output", async (t) => {
  const temp = await mkdtemp(join(tmpdir(), "rw-test-"));
  t.after(() => rm(temp, { recursive: true, force: true }));
  const [base, overlay, out] = ["base", "overlay", "output"].map((s) =>
    join(temp, s + ".pdf"),
  );
  async function make(path, width = 960, count = 2, rotate = 0) {
    const pdf = await PDFDocument.create();
    pdf.setTitle("Example");
    for (let i = 0; i < count; i++) {
      const page = pdf.addPage([width, 600]);
      page.setRotation(degrees(rotate));
      if (path === overlay)
        page.drawRectangle({ x: 10 * i, y: 5, width: 10, height: 20 });
    }
    await writeFile(path, await pdf.save());
  }
  await make(base);
  await make(overlay, 960.4);
  await compose(base, overlay, out);
  const previous = await readFile(out);
  const result = await PDFDocument.load(previous);
  assert.equal(result.getTitle(), "Example");
  assert.equal(result.getPageCount(), 2);
  for (const page of result.getPages()) {
    assert.equal(page.getWidth(), 960);
    assert.equal(page.node.normalizedEntries().XObject.keys().length, 1);
  }
  await assert.rejects(compose(base, overlay, overlay), /separate/);
  for (const args of [[600], [960, 1], [960, 2, 90]]) {
    await make(overlay, ...args);
    await assert.rejects(
      compose(base, overlay, out),
      /Mismatched|overlay per page|unrotated/,
    );
    assert.deepEqual(await readFile(out), previous);
  }
});
