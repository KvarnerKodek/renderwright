# renderwright

A design spec in text files, rendered by the backend in a real browser and exported as a compact
component tree that agents can read. It is self-contained: nothing here imports from the rest of
the repository, and the platform runs no git commands.

## Layout

| Path | What it is |
|---|---|
| `crates/spec` | The spec model: `spec.yaml` manifest, W3C DTCG tokens per theme, component and screen YAML. Canonical load/save, validation with `file:path: expected X, found Y` errors, semantic diff. |
| `crates/render` | HTML/CSS for the production primitives, the render matrix, deterministic headless Chromium render, the L0/L1/L2 tree export, scoped to a node, the nodes of a component (variant, state), a depth or the issues alone, and measured issues (contrast, overflow, overlap). |
| `crates/server` | The `/v1` HTTP API (axum) with its OpenAPI document at `/v1/openapi.json`; serves the viewer at `/`. |
| `crates/codegen` | `renderwright-gen`: a spec's tokens and components as a Mantine theme and CSS variables. |
| `crates/mcp` | A stdio MCP server whose tools (load, get, matrix, edit, validate, render, export, snapshot, diff, save) each call `/v1`. |
| `viewer/` | Read-only viewer: loads a saved spec, shows the rendered HTML, zoom, pan, switch screen/state/breakpoint/theme. |
| `examples/` | `minimal`, `spacex` (a SpaceX-style launch homepage) and `mantine-contract`, the generator's fixture with its expected output. |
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

## Breakpoints

`spec.yaml` names each breakpoint with its `width` and `height`. A node or a component takes an
`at` map from breakpoint to props that apply only inside that breakpoint's band, from its width up
to the next one's:

```yaml
- component: card
  props: {direction: row}
  at:
    phone: {direction: column}
```

`hidden: true` removes the node in that band, and `width` takes a dimension token, `auto` or
`full`. A breakpoint the manifest does not name fails validation. A node's `at` wins over its
component's rules, its variants and states included.

## Selecting a child

A node that lists no children of its own renders its component's. `select` names the id of one
of those direct children, which then takes the `active` variant; the others render as written:

```yaml
- component: project_tabs
  select: tab-plan
```

A `select` on a node with its own children, one naming no direct child, or one whose child's
component defines no `active` variant fails validation.

## Generating styling

```
cargo run -p renderwright-codegen -- mantine [--no-components] <spec-dir> <out-dir>   # renderwright-gen
```

writes `theme.generated.ts`, exporting `generatedTheme`, a Mantine `createTheme` (colours,
fonts, headings, radius, spacing, shadows, breakpoints and each component's `mantine`
defaultProps), and `tokens.generated.css`, with every token as a `--<name>-*` variable in `:root`,
the dark theme's differences under `[data-mantine-color-scheme=dark]`, and `.<name>-<component>`
rules for each component's props, variants and states, which `--no-components` leaves out for
a consumer that styles its components through the Mantine theme alone. The first line of each is
`sha256:` over `spec.yaml` and every file it names, so a consumer can tell when its copy is
stale. The format is fixed by `examples/mantine-contract`, which `--test contract` regenerates
and compares byte for byte.

## Testing

`bash check.sh` runs every cargo test in the workspace and the viewer's tests and build; the root
`jinni.yml` check runs it. `RENDERWRIGHT_BLESS=1` rewrites the export goldens and `TOKENS.md`.

Nothing here is deployed.
