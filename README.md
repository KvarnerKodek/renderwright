# renderwright

A design spec in text files, rendered by the backend in a real browser and exported as a compact
component tree that agents can read. It is self-contained: nothing here imports from the rest of
the repository, and the platform runs no git commands.

## Layout

| Path | What it is |
|---|---|
| `crates/spec` | The spec model: `spec.yaml` manifest, W3C DTCG tokens per theme, component and screen YAML. Canonical load/save, validation with `file:path: expected X, found Y` errors, semantic diff. |
| `crates/render` | HTML/CSS for the production primitives, the DOM/computed-style importer (`renderwright-import`), the render matrix, deterministic headless Chromium render, the L0/L1/L2 tree export, scoped to a node, the nodes of a component (variant, state), a depth or the issues alone, and measured issues (contrast, overflow, overlap). |
| `crates/server` | The `/v1` HTTP API (axum) with its OpenAPI document at `/v1/openapi.json`; serves the viewer at `/`. |
| `crates/mcp` | A stdio MCP server whose tools (load, get, matrix, edit, validate, render, export, snapshot, diff, save) each call `/v1`. |
| `viewer/` | Read-only viewer: loads a saved spec, shows the rendered HTML, zoom, pan, switch screen/state/breakpoint/theme. |
| `examples/` | `minimal` and `spacex` (a SpaceX-style launch homepage). |
| `tools/chromium.sh` | Prints the pinned chrome-headless-shell (build 1243), installing it when missing. |
| `PERFORMANCE.md`, `TOKENS.md` | The render threshold and machine; the token-efficiency table, which a test regenerates and compares. |

## Running

```
cd renderwright
RENDERWRIGHT_ROOT=examples RENDERWRIGHT_CHROME=$(tools/chromium.sh) cargo run --release -p renderwright-server   # http://localhost:8097
```

The server reads `RENDERWRIGHT_ROOT` (specs are loaded and saved only under it), `RENDERWRIGHT_CHROME`,
`RENDERWRIGHT_VIEWER` (a built `viewer/dist`) and `RENDERWRIGHT_ADDR` (default `0.0.0.0:8097`).
The MCP server reaches the API at `RENDERWRIGHT_API` (default `http://127.0.0.1:8097`).
Renders run concurrently across up to one Chrome process per two CPUs, pages are reused between
renders, and each process keeps at most a couple of idle pages pooled.

To draft a spec from an existing page, capture its DOM and computed styles at one breakpoint:

```
RENDERWRIGHT_CHROME=$(tools/chromium.sh) cargo run -p renderwright-render --bin renderwright-import -- \
  https://example.com --out examples/site --screen home --breakpoint desktop
```

Every colour, spacing, radius and type style becomes a `light` token named by its value
(`color.0b7a5e`, `space.16`, `type.16-400`); elements with exactly the same primitive and styles,
seen twice or more, become one component (`button-1`).

## Testing

`bash check.sh` runs every cargo test in the workspace and the viewer's tests and build; the root
`jinni.yml` check runs it. `RENDERWRIGHT_BLESS=1` rewrites the export goldens and `TOKENS.md`.

Nothing here is deployed.
