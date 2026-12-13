import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Frame } from "../src/board";
import { canDownloadPng, pngFilename, zipFilename } from "../src/download";

const document = JSON.parse(readFileSync(join(import.meta.dirname, "..", "openapi.json"), "utf8"));

const pageFrame: Frame = {
  key: "screen:coordinate/phone/dark",
  region: "Pages",
  group: "coordinate",
  title: "coordinate · phone",
  cell: { screen: "coordinate", breakpoint: "phone", theme: "dark" },
  page: true,
};

const tokenFrame: Frame = {
  key: "tokens:light",
  region: "Tokens",
  group: "tokens",
  title: "light",
  sheet: "light",
  page: false,
};

describe("GET /v1/specs/{id}/zip in openapi.json", () => {
  it("is documented", () => {
    const op = document.paths["/v1/specs/{id}/zip"]?.get;
    expect(op).toBeDefined();
    expect(Object.keys(op.responses)).toContain("200");
  });
});

describe("canDownloadPng", () => {
  it("is true for a frame that renders a cell", () => {
    expect(canDownloadPng(pageFrame)).toBe(true);
  });

  it("is false for a token-sheet frame, which has no cell", () => {
    expect(canDownloadPng(tokenFrame)).toBe(false);
  });
});

describe("pngFilename", () => {
  it("names the file after the frame's key, made filesystem-safe", () => {
    expect(pngFilename(pageFrame)).toBe("screen-coordinate-phone-dark.png");
  });

  it("differs for frames that differ only in theme or breakpoint", () => {
    const desktopLight: Frame = {
      ...pageFrame,
      key: "screen:coordinate/desktop/light",
      cell: { screen: "coordinate", breakpoint: "desktop", theme: "light" },
    };
    expect(pngFilename(desktopLight)).not.toBe(pngFilename(pageFrame));
  });
});

describe("zipFilename", () => {
  it("names the file after the spec", () => {
    expect(zipFilename({ name: "sample", breakpoints: {}, themes: {}, components: {}, screens: {} })).toBe(
      "sample.zip",
    );
  });
});
