import type { TokenGroup } from "./api";

export type Token = {
  path: string;
  type: string;
  /** The value with every alias, at any depth, replaced by what it points to. */
  value: unknown;
  /** The `{path}` the token's own value points to, when it is an alias. */
  alias?: string;
  description?: string;
};

export type Sheet = { name: string; type: "color" | "typography" | "dimension"; tokens: Token[] };

const ALIAS = /^\{([^{}]+)\}$/;
const isGroup = (v: unknown): v is TokenGroup => typeof v === "object" && v !== null && !Array.isArray(v);

function lookup(root: TokenGroup, path: string): TokenGroup | undefined {
  let node: unknown = root;
  for (const part of path.split(".")) {
    node = isGroup(node) && Object.hasOwn(node, part) ? node[part] : undefined;
  }
  return isGroup(node) && Object.hasOwn(node, "$value") ? node : undefined;
}

/** Every token in `root`, depth first, typed as DTCG says: its own `$type`, its alias target's, then its group's. */
export function tokens(root: TokenGroup): Token[] {
  const out: Token[] = [];
  const typeOf = (path: string, inherited: string | undefined, seen: string[]): string | undefined => {
    const token = lookup(root, path);
    if (!token) return inherited;
    if (typeof token.$type === "string") return token.$type;
    const alias = typeof token.$value === "string" ? token.$value.match(ALIAS)?.[1] : undefined;
    if (alias && !seen.includes(alias)) return typeOf(alias, groupType(alias), [...seen, alias]) ?? inherited;
    return inherited;
  };
  const groupType = (path: string) => {
    let node: unknown = root;
    let found: string | undefined;
    for (const part of path.split(".").slice(0, -1)) {
      node = isGroup(node) && Object.hasOwn(node, part) ? node[part] : undefined;
      if (isGroup(node) && typeof node.$type === "string") found = node.$type;
    }
    return found;
  };
  const resolve = (value: unknown, seen: string[]): unknown => {
    const alias = typeof value === "string" ? value.match(ALIAS)?.[1] : undefined;
    if (alias) {
      const target = lookup(root, alias);
      return target && !seen.includes(alias) ? resolve(target.$value, [...seen, alias]) : value;
    }
    if (isGroup(value)) return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, resolve(v, seen)]));
    return value;
  };
  const walk = (group: TokenGroup, path: string, inherited: string | undefined) => {
    const type = typeof group.$type === "string" ? group.$type : inherited;
    for (const [key, node] of Object.entries(group)) {
      if (key.startsWith("$") || !isGroup(node)) continue;
      const at = path ? `${path}.${key}` : key;
      if (!("$value" in node)) {
        walk(node, at, type);
        continue;
      }
      const alias = typeof node.$value === "string" ? node.$value.match(ALIAS)?.[1] : undefined;
      out.push({
        path: at,
        type: typeOf(at, type, [at]) ?? "unknown",
        value: resolve(node.$value, [at]),
        ...(alias ? { alias } : {}),
        ...(typeof node.$description === "string" ? { description: node.$description } : {}),
      });
    }
  };
  walk(root, "", undefined);
  return out;
}

/** The token region's sheets: colours, the type scale, then one per top-level group of dimensions. */
export function sheets(root: TokenGroup): Sheet[] {
  const all = tokens(root);
  const out: Sheet[] = [];
  const colors = all.filter((t) => t.type === "color");
  if (colors.length) out.push({ name: "colors", type: "color", tokens: colors });
  const type = all.filter((t) => t.type === "typography");
  if (type.length) out.push({ name: "type", type: "typography", tokens: type });
  const groups = new Map<string, Token[]>();
  for (const t of all.filter((t) => t.type === "dimension")) {
    const group = t.path.split(".")[0];
    groups.set(group, [...(groups.get(group) ?? []), t]);
  }
  for (const [name, list] of groups) out.push({ name, type: "dimension", tokens: list });
  return out;
}

/** A DTCG dimension as CSS, e.g. `16px`. */
export function dimension(value: unknown): string {
  if (isGroup(value) && typeof value.value === "number" && typeof value.unit === "string") return `${value.value}${value.unit}`;
  return String(value);
}

/** A DTCG font family (a name or a list of names) as a CSS font-family. */
export function fontFamily(value: unknown): string {
  const names = Array.isArray(value) ? value : [value];
  const generic = new Set(["serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui"]);
  return names.map((n) => (generic.has(String(n)) ? String(n) : JSON.stringify(String(n)))).join(", ");
}

/** The family names in the spec's font tokens that are not generic keywords. */
export function families(root: TokenGroup): string[] {
  const vendored = new Set(["Geist", "Geist Mono", "Inter", "JetBrains Mono"]);
  const names = tokens(root)
    .filter((t) => t.type === "fontFamily")
    .map((t) => (Array.isArray(t.value) ? String(t.value[0]) : String(t.value)));
  return [...new Set(names)].filter((n) => vendored.has(n));
}

export const SWATCH = { width: 200, height: 176, columns: 4, gap: 24 };
export const TYPE_ROW = 88;
export const DIMENSION_ROW = 56;
export const SHEET_PADDING = 32;
export const SHEET_WIDTH = 960;

/** The size a sheet is drawn at. */
export function sheetSize(sheet: Sheet): { width: number; height: number } {
  const n = sheet.tokens.length;
  if (sheet.type === "color") {
    const rows = Math.ceil(n / SWATCH.columns);
    return {
      width: SHEET_PADDING * 2 + SWATCH.columns * SWATCH.width + (SWATCH.columns - 1) * SWATCH.gap,
      height: SHEET_PADDING * 2 + rows * SWATCH.height + (rows - 1) * SWATCH.gap,
    };
  }
  const row = sheet.type === "typography" ? TYPE_ROW : DIMENSION_ROW;
  return { width: SHEET_WIDTH, height: SHEET_PADDING * 2 + n * row };
}
