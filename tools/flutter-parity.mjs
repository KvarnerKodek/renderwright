import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL("../", import.meta.url));
const rw =
  process.env.RENDERWRIGHT_BIN || resolve(root, "target/release/renderwright");
const base = "fixtures/design-systems/base";
for (const [dir, screen, breakpoint, theme] of [
  [base, "gallery", "tablet", "light"],
  [base, "gallery", "mobile", "dark"],
  [base, "detail", "tablet", "light"],
  ["fixtures/application/layout", "home", "desktop", "dark"],
]) {
  const spec = basename(dir);
  const outline = execFileSync(
    rw,
    [
      "check",
      resolve(root, dir),
      screen,
      "--breakpoint",
      breakpoint,
      "--theme",
      theme,
      "--outline",
      "L2",
    ],
    { encoding: "utf8" },
  );
  const rows = [],
    stack = [],
    counts = new Map();
  for (const line of outline.split("\n").slice(1)) {
    const match = line.match(
      /^(\s*)\S+.*? box=(-?\d+),(-?\d+),(\d+),(\d+)(?: "(.*)")?$/,
    );
    if (!match) continue;
    const depth = match[1].length / 2;
    if (depth > stack.length) throw Error("Invalid outline depth");
    stack.length = depth;
    const parent = stack.join(".");
    const position = counts.get(parent) ?? 0;
    stack.push(position);
    counts.set(parent, position + 1);
    rows.push({
      key: "." + stack.join("."),
      box: match.slice(2, 6).map(Number),
      text: match[6] ?? null,
    });
  }
  if (!rows.length) throw Error("Missing geometry for " + screen);
  writeFileSync(
    resolve(
      root,
      "flutter/renderwright_flutter/test/fixtures",
      ["parity", spec, screen, breakpoint, theme].join("-") + ".json",
    ),
    JSON.stringify({ spec, screen, breakpoint, theme, rows }) + "\n",
  );
}
