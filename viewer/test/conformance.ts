export type Api = { paths: Record<string, Record<string, { parameters?: { name: string; in: string }[] }>> };

const NETWORK = /\bfetch\s*\(|XMLHttpRequest|EventSource|WebSocket|sendBeacon|\bimport\s*\(|\/v1\b/g;
const CALL = /\brequest\s*\(/g;
const LITERAL_CALL = /^request\s*\(\s*"([A-Z]+)"\s*,\s*[`"]([^`"]*)[`"]/;

const shape = (path: string) => path.replace(/\$\{[^}]*\}|\{[^}]*\}/g, "{}");

/** The documented operation for `method` on a concrete or templated `path`, if any. */
export function operation(api: Api, method: string, path: string) {
  for (const [documented, item] of Object.entries(api.paths)) {
    const pattern = new RegExp(`^${shape(documented).split("{}").map(escape).join("[^/]+")}$`);
    if (shape(documented) === shape(path) || pattern.test(path)) return item[method.toLowerCase()];
  }
}

const escape = (s: string) => s.replace(/[.*+?^$()|[\]\\]/g, "\\$&");

/** Every network call in `sources` (file -> text) that the document does not list; `api` names the api module. */
export function undocumented(sources: Record<string, string>, api: Api, module = "src/api.ts"): string[] {
  const problems: string[] = [];
  for (const [file, text] of Object.entries(sources)) {
    const network = [...text.matchAll(NETWORK)];
    if (file !== module) {
      for (const m of network) problems.push(`${file}: ${m[0]} outside ${module}`);
      continue;
    }
    const fetches = network.filter((m) => m[0] !== "/v1");
    if (fetches.length !== 1 || !/fetch/.test(fetches[0][0])) {
      problems.push(`${file}: expected exactly one fetch, in request(), found ${fetches.map((m) => m[0]).join(", ")}`);
    }
    for (const m of text.matchAll(CALL)) {
      if (/function\s+$/.test(text.slice(0, m.index))) continue;
      const call = text.slice(m.index).match(LITERAL_CALL);
      if (!call) problems.push(`${file}: request() without a literal method and path`);
      else if (!operation(api, call[1], call[2])) problems.push(`${file}: ${call[1]} ${shape(call[2])} is undocumented`);
    }
  }
  return problems;
}
