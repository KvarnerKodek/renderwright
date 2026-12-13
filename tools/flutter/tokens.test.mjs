import { test } from "node:test";
import assert from "node:assert/strict";
import { generate } from "./tokens.mjs";
test("Flutter constants preserve CSS alpha and escape interpolation", () => {
  const source = generate({
    ThemeTokens: {
      background: { type: "color", value: "#112233AA" },
      label: { type: "string", value: "Cost $5" },
      size: { type: "number", value: 12 },
      weight: { type: "weight", value: 600 },
    },
  });
  assert.ok(source.includes("Color(0xAA112233)"));
  assert.ok(source.includes("Cost \\$5"));
  assert.ok(source.includes("12.0"));
  assert.ok(source.includes("FontWeight.w600"));
});
test("Reject invalid code and values", () => {
  for (const [type, value] of [
    ["color", "#123"],
    ["weight", 550],
    ["number", "10"],
    ["unknown", null],
  ])
    assert.throws(() => generate({ Sample: { field: { type, value } } }));
  assert.throws(() => generate({ "bad.class": {} }));
});
