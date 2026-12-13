export type CellRef = {
  screen?: string;
  component?: string;
  variant?: string;
  state?: string;
  breakpoint: string;
  theme: string;
};

export type Loaded = { id: string; name: string };

/** A directory under the root holding a spec the server can open. */
export type SpecEntry = { path: string; name: string };

export type Breakpoint = { width: number; height: number };

export type Scalar = string | number | boolean;

export type Node = {
  id?: string;
  component: string;
  variant?: string;
  state?: string;
  text?: string;
  props?: Record<string, Scalar>;
  children?: Node[];
};

export type Component = {
  primitive: string;
  props?: Record<string, Scalar>;
  variants?: Record<string, Record<string, Scalar>>;
  states?: Record<string, Record<string, Scalar>>;
  children?: Node[];
};

/** A DTCG token group: `$`-prefixed metadata, and child groups or tokens by name. */
export type TokenGroup = { [key: string]: unknown };

export type Spec = {
  name: string;
  breakpoints: Record<string, Breakpoint>;
  themes: Record<string, TokenGroup>;
  components: Record<string, Component>;
  screens: Record<string, { title: string; body: Node[] }>;
};

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly errors: string[],
  ) {
    super(errors.join("\n"));
  }
}

type Options = { query?: Record<string, string | undefined>; body?: unknown };

async function request(method: string, path: string, { query, body }: Options = {}): Promise<Response> {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value !== undefined) params.set(key, value);
  }
  const url = params.size ? `${path}?${params}` : path;
  const response = await fetch(url, {
    method,
    headers: body === undefined ? undefined : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) {
    const errors = await response.json().then(
      (reply: { errors?: string[] }) => reply.errors ?? [],
      () => [],
    );
    throw new ApiError(response.status, errors.length ? errors : [`${response.status} ${response.statusText}`]);
  }
  return response;
}

const seg = encodeURIComponent;
const pathById = new Map<string, string>();
const latestIdByPath = new Map<string, string>();
const inFlightLoads = new Map<string, Promise<Loaded>>();

function reloadPath(path: string): Promise<Loaded> {
  const existing = inFlightLoads.get(path);
  if (existing) return existing;
  const pending = load(path).finally(() => inFlightLoads.delete(path));
  inFlightLoads.set(path, pending);
  return pending;
}

async function withCurrent<T>(id: string, requestFor: (id: string) => Promise<T>): Promise<T> {
  const path = pathById.get(id);
  const current = path ? latestIdByPath.get(path) ?? id : id;
  try {
    return await requestFor(current);
  } catch (error) {
    if (
      !(error instanceof ApiError) ||
      error.status !== 404 ||
      !path ||
      !error.errors.some((e) => e.includes("no spec"))
    ) {
      throw error;
    }
    return requestFor((await reloadPath(path)).id);
  }
}

export async function load(path: string): Promise<Loaded> {
  const loaded: Loaded = await (await request("POST", "/v1/specs", { body: { path } })).json();
  pathById.set(loaded.id, path);
  latestIdByPath.set(path, loaded.id);
  return loaded;
}

export async function specs(): Promise<SpecEntry[]> {
  return (await request("GET", "/v1/specs")).json();
}

export async function spec(id: string): Promise<Spec> {
  return withCurrent(id, async (current) => (await request("GET", `/v1/specs/${seg(current)}`)).json());
}

export async function matrix(id: string): Promise<CellRef[]> {
  return withCurrent(id, async (current) => (await request("GET", `/v1/specs/${seg(current)}/matrix`)).json());
}

export async function renderHtml(id: string, cell: CellRef): Promise<string> {
  return withCurrent(id, async (current) => (await request("GET", `/v1/specs/${seg(current)}/render`, { query: { ...cell, format: "html" } })).text());
}

export async function renderPng(id: string, cell: CellRef): Promise<Blob> {
  return withCurrent(id, async (current) => (await request("GET", `/v1/specs/${seg(current)}/render`, { query: { ...cell, format: "png" } })).blob());
}

export async function zip(id: string): Promise<Blob> {
  return withCurrent(id, async (current) => (await request("GET", `/v1/specs/${seg(current)}/zip`)).blob());
}

/** Where the API serves a vendored font the rendered HTML uses. */
export const fontUrl = (name: string) => `/v1/fonts/${seg(name)}`;
