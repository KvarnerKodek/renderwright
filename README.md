# renderwright

A design spec in text files, rendered by the backend in a real browser and exported as a compact
component tree that agents can read. The same spec renders web screens and paper documents, as HTML,
PNG or PDF. It is self-contained: nothing here imports from the rest of
the repository, and the platform runs no git commands.

## Layout

| Path | What it is |
|---|---|
| `crates/spec` | The spec model: `spec.yaml` manifest, W3C DTCG tokens per theme, component and screen YAML. Canonical load/save, validation with `file:path: expected X, found Y` errors, semantic diff. |
| `crates/render` | HTML/CSS for the production primitives, the render matrix, deterministic headless Chromium render, the L0/L1/L2 tree export, scoped to a node, the nodes of a component (variant, state), a depth or the issues alone, and measured issues (contrast, overflow, overlap). |
| `crates/server` | The `/v1` HTTP API (axum) with its OpenAPI document at `/v1/openapi.json`; serves the viewer at `/`. |
| `crates/mcp` | A stdio MCP server whose tools (load, get, matrix, edit, validate, render, export, diff, save) each call `/v1`. |
| `crates/cli` | The `renderwright` command: `html`, `pdf`, `png`, `check` and `fmt` over a spec directory, without the server. |
| `viewer/` | Read-only viewer: loads a saved spec, shows the rendered HTML, zoom, pan, switch screen/state/breakpoint/theme. |
| `examples/` | `minimal`, `harbor`, a fictional marine product demo, and `korsar-docs`, Korsar d.o.o. hull specifications as A4 documents. |
| `skills/renderwright-artifacts` | A Claude skill for writing a spec and publishing its render as an artifact or a PDF. |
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

## Documents and PDF

A breakpoint with `paper: true` is a page of paper: `a4-portrait` is 794x1123 and `a4-landscape`
1123x794 CSS pixels. A PDF of it has exactly that page size, margins 0 and its backgrounds printed, and
content running below the page is an `overflow` issue on the page's root node.

Besides the web primitives a document uses `table` (`row`, `cell`, with `head: true` for a header
cell), `list` (`item`) and `figure`, whose `src` is an SVG under the spec's `assets/`. A figure is
inlined, so its styles reach the theme: inside the SVG, `var(--rw-color\.ink)` is the token `color.ink`.
A `media` `src` may name any file under `assets/`. Layout props are `span` (1 to 12 grid columns),
`width`, `textalign`, `rule` (a border token on the bottom edge) and `rule_top`.

`examples/korsar-docs` is the template: one theme in light and dark, shared components, and two
screens, `hull-grp` and `hull-alu`, that differ only in content.

```
cargo build --release -p renderwright-cli
RENDERWRIGHT_CHROME=$(tools/chromium.sh) target/release/renderwright pdf examples/korsar-docs hull-grp -o hull-grp.pdf
renderwright check examples/korsar-docs hull-grp --outline L1   # measured issues, exit 1 when any
renderwright html|png <spec-dir> <screen> [--theme NAME] [--breakpoint NAME] -o FILE
renderwright fmt <spec-dir>                                      # canonical files
```

Without `RENDERWRIGHT_CHROME` the CLI tries Google Chrome and chromium in their usual places. The
server renders the same with `GET /v1/specs/{id}/render?...&format=pdf` and the MCP `render` tool with
`format: pdf` and `out`.

## Pages with panels

A fluid breakpoint (`fluid: true`) renders a page that reflows to the window, so a shipped HTML file
declares `width=device-width` and its grids, `basis` and `fixed` columns and wrapping rows do the
responsive work. `tabs` holds `panel` nodes, each with a `label`, and shows one at a time with a small
built-in script; a `tab` prop names the button component (its `selected` state styles the active tab)
and the bar is either a `tablist` prop naming a stack component or a `tablist` node among the children,
which puts it between other content. Other children stay visible. `details` takes its summary from
`text` and `open: true`, `pre` keeps its whitespace, `inline`, `strong`, `code`, `sub` and `link`
are the inline primitives, and `\n` in the text of any other node is a line break.

More props: `padding_x`, `padding_y`, `padding_top`, `margin_top`, `margin_bottom`, `rule_left`,
`rule_right`, `maxwidth`, `basis` (a growing column), `fixed` (a column of that width that shrinks),
`gradient`, `center: inline`, `clip: hidden|auto` and `whitespace: nowrap|normal`. Generic font
families (`sans-serif`, `-apple-system`...) are written unquoted, so a spec can use a system stack.

`tools/render-jinni.sh` regenerates the pages of `../jinni/output` from their specs
(`<page>.renderwright/`): the architecture page, the two Board evidence pages, the spec-core
implementation page and the company implementation page.

## Testing

`bash check.sh` runs every cargo test in the workspace and the viewer's tests and build; the root
`jinni.yml` check runs it. `RENDERWRIGHT_BLESS=1` rewrites the export goldens and `TOKENS.md`.

Nothing here is deployed.
