import { test } from "node:test";
import assert from "node:assert/strict";
import { graph } from "./graph.mjs";
test("Shared dependencies, derived records and reference-only designs", () => {
  const { related } = graph([
    { id: "root" },
    { id: "a", dependencies: ["root"] },
    { id: "b", dependencies: ["root"] },
    { id: "doc", parent: "a", dependencies: ["b"] },
    { id: "study", parent: "a", reference: true },
  ]);
  assert.deepEqual(
    related("root", "usedBy", true).map((x) => x.id),
    ["a", "b", "doc"],
  );
  assert.equal(related("doc", "uses", true).length, 3);
  assert.equal(related("study", "uses").length, 0);
});
test("Reject dangling, duplicate and cyclical definitions", () => {
  for (const data of [
    [{ id: "a", parent: "b" }],
    [{ id: "a" }, { id: "a" }],
    [
      { id: "a", parent: "b" },
      { id: "b", dependencies: ["a"] },
    ],
  ])
    assert.throws(() => graph(data));
});
