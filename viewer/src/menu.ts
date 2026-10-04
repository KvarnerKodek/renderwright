import type { SpecEntry } from "./api";

/** Opened when no `?spec=` names one and the listing carries it. */
export const DEFAULT_SPEC = "jinni/design";

/** The spec a fresh load opens: the `?spec=` link's, else jinni/design when listed, else the first listed. */
export function initialSpec(params: URLSearchParams, specs: SpecEntry[]): string | undefined {
  const named = params.get("spec");
  if (named) return named;
  return specs.some((s) => s.path === DEFAULT_SPEC) ? DEFAULT_SPEC : specs[0]?.path;
}

/** The menu's entries: the listing, plus `dir` when a link names a spec the listing lacks. */
export function entries(specs: SpecEntry[], dir: string | undefined): SpecEntry[] {
  if (dir === undefined || specs.some((s) => s.path === dir)) return specs;
  return [...specs, { path: dir, name: dir }];
}

/** `dir`, labelled by its spec's name when the listing carries one. */
export function label(dir: string, specs: SpecEntry[]): string {
  const found = specs.find((s) => s.path === dir);
  if (!found) return dir;
  return specs.filter((s) => s.name === found.name).length > 1
    ? `${found.name} (${found.path})`
    : found.name;
}

/** The query string `current` becomes once it selects `dir`. */
export function withSpec(current: string, dir: string): string {
  const params = new URLSearchParams(current);
  params.set("spec", dir);
  return `?${params}`;
}
