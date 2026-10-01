import type { SpecEntry } from "./api";

/** Opened when no `?spec=` names one. */
export const DEFAULT_SPEC = "jinni/design";

/** The spec a fresh load with these query params opens. */
export function initialSpec(params: URLSearchParams): string {
  return params.get("spec") ?? DEFAULT_SPEC;
}

/** `dir`, labelled by its spec's name when the listing carries one. */
export function label(dir: string, specs: SpecEntry[]): string {
  const found = specs.find((s) => s.path === dir);
  return found ? `${found.name} (${found.path})` : dir;
}

/** The query string `current` becomes once it selects `dir`. */
export function withSpec(current: string, dir: string): string {
  const params = new URLSearchParams(current);
  params.set("spec", dir);
  return `?${params}`;
}
