import type { Spec } from "./api";
import type { Frame } from "./board";

/** A frame can be downloaded as a PNG only when it renders a cell, not a token sheet. */
export function canDownloadPng(frame: Frame): boolean {
  return frame.cell !== undefined;
}

/** The filename for a frame's PNG: its key, made safe for a filesystem, ending `.png`. */
export function pngFilename(frame: Frame): string {
  return `${safe(frame.key)}.png`;
}

/** The filename for the open spec's zip: its name, ending `.zip`. */
export function zipFilename(spec: Spec): string {
  return `${safe(spec.name)}.zip`;
}

const safe = (name: string) => {
  const cleaned = name
    .replace(/[^a-z0-9._-]+/gi, "-")
    .replace(/^[.-]+/, "")
    .slice(0, 120);
  return cleaned || "spec";
};
