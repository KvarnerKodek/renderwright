import { PDFDocument, PDFName } from "pdf-lib";
import { execFileSync } from "node:child_process";
import {
  mkdtemp,
  readFile,
  realpath,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

function dimensions(page, number) {
  const box = page.getMediaBox(),
    crop = page.getCropBox();
  const unit = page.node.get(PDFName.of("UserUnit"));
  if (
    page.getRotation().angle !== 0 ||
    (unit && unit.toString() !== "1") ||
    Object.keys(box).some((key) => box[key] !== crop[key])
  ) {
    throw Error(
      "Page " + number + " must be unrotated, uncropped and in points",
    );
  }
  return box;
}

export async function compose(base, overlay, output) {
  const sources = await Promise.all([base, overlay].map((p) => realpath(p)));
  const dest = await realpath(output).catch((error) => {
    if (error.code !== "ENOENT") throw error;
    return resolve(output);
  });
  if (sources.includes(dest)) throw Error("Choose a separate output file");
  const [report, art] = await Promise.all(
    sources.map(async (file) =>
      PDFDocument.load(await readFile(file), { updateMetadata: false }),
    ),
  );
  if (!report.getPageCount() || report.getPageCount() !== art.getPageCount())
    throw Error("Expected one overlay per page");
  for (const [index, sheet] of report.getPages().entries()) {
    const layer = art.getPage(index);
    const a = dimensions(sheet, index + 1),
      b = dimensions(layer, index + 1);
    if (Math.abs(a.width - b.width) > 1 || Math.abs(a.height - b.height) > 1)
      throw Error("Mismatched dimensions on page " + (index + 1));
    if (layer.node.Contents()) {
      const image = await report.embedPage(layer, {
        left: b.x,
        bottom: b.y,
        right: b.x + b.width,
        top: b.y + b.height,
      });
      sheet.drawPage(image, { x: a.x, y: a.y });
    }
  }
  const temp = await mkdtemp(join(dirname(output), ".report-"));
  try {
    const path = join(temp, "out.pdf");
    await writeFile(path, await report.save());
    await rename(path, output);
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}

async function main() {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      output: { type: "string", short: "o" },
      theme: { type: "string" },
      breakpoint: { type: "string" },
      locale: { type: "string" },
      rw: { type: "string" },
    },
  });
  if (positionals.length !== 3 || !values.output)
    throw Error("Usage: node compose.mjs SPEC SCREEN OVERLAY -o OUTPUT");
  const [spec, screen, overlay] = positionals;
  const temp = await mkdtemp(join(tmpdir(), "rw-"));
  try {
    const base = join(temp, "screen.pdf");
    const args = ["pdf", spec, screen, "-o", base];
    for (const key of ["theme", "breakpoint", "locale"])
      if (values[key]) args.push("--" + key, values[key]);
    execFileSync(values.rw || process.env.RW || "renderwright", args, {
      stdio: "inherit",
    });
    await compose(base, overlay, values.output);
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
