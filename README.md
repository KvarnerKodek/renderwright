# renderwright

[Studio, review and platform exports](docs/studio.md)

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
| `crates/cli` | The `renderwright` command: `html`, `pdf`, `png`, `check`, `fmt`, `diff` and `bundle` over a spec directory, without the server. |
| `design-systems/korsar` | The shared base spec: Korsar tokens, type scale, spacing and the common components. Specs extend it. |
| `design-systems/jinni` | The base of the jinni pages: the violet palette and the page, tab, tile, card and table components. It stands alone (no `extends`), because korsar carries a dark theme that every child would inherit. |
| `flutter/renderwright_flutter` | The Flutter runtime that renders a bundle: the same spec as an iPad app. |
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

A screen with `pages: N` prints on N sheets of the paper breakpoint: put N sibling nodes, each as tall as
the page, in its body. Content below the Nth page is an overflow issue.

`examples/korsar-docs` is the template: one theme in light and dark, shared components, and two
three-page screens, `hull-grp` and `hull-alu`, in English and Croatian. `tools/korsar-docs/gen.py`
regenerates them from the hull geometry.

### Locales

`strings/<locale>.yaml` holds the texts of a locale, as nested names. A node reads one as `{{t.name.key}}` in
`text`, in any string prop and in the screen `title`. `--locale NAME` picks the locale of `html`, `png`, `pdf`
and `check`; without it the first locale alphabetically is used. `t.meta.locale` is the usual place for the
locale code, so a figure can name `assets/drawings/plan-{{t.meta.locale}}.svg`. `check` reports as lint a key
missing in any locale, a `{{t.key}}` no locale defines, a figure `src` that has no file in some locale, and a
screen or component that holds letters outside `{{...}}` in `text`, `title`, `alt`, `label` or `placeholder`.
Numbers: `{{x | number}}` and `{{x | fixed:N}}` group thousands and mark decimals as the locale does (Croatian
is a thin space and a comma); `t.format.thousands` and `t.format.decimal` in the strings override it.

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

## One source for every output

renderwright is a typesetting engine and a design reference: one spec renders documents, web pages and
the Flutter apps, so a change to a token shows in all three. A spec is built from a shared base.

### Inheritance and the design system

`design-systems/korsar/` holds the Korsar tokens (colour, type scale, spacing, radii, rules), the
breakpoints and the common components: `page`, `header`, `tile`, `card`, `table`, `list`, `badge`,
`chip`, `button`, `tabs`, `details`, `callout`, `figure`, `footer`, `chart` and `shell`. It is a spec
like any other. A spec extends it instead of copying it:

```yaml
name: bearing
extends: [../../design-systems/korsar]   # a path from this directory, or a name under design-systems/
themes: [light, dark]                    # tokens merge over the base theme of the same name
components: [statusbar]                  # components this spec adds
overrides:
  components: [button]                   # components of a base this spec replaces
  breakpoints: [desktop]
screens: [today, plan]
```

- A spec inherits the tokens per theme, the breakpoints, the components and the screens of every base,
  and `page` unless it sets its own. With several bases the later one wins on a clash.
- A child theme file holds only the tokens it changes; they merge over the base theme by path.
- A component, screen or breakpoint of the child that has the name of one in a base is an error unless
  it is listed under `overrides`; an `overrides` name that no base defines is an error too. An override
  replaces the base component as a whole.
- `renderwright diff <spec-dir>` lists every override and shows which props, variants, states and
  children differ from the base. The saved spec keeps only the child's own files.
- The Flutter bundle (below) is the resolved spec, so inherited tokens and components reach HTML, PDF
  and Flutter alike.

A bare name resolves under `design-systems/` of the repository, or of any ancestor of the spec, or of
`RENDERWRIGHT_DESIGN_SYSTEMS`. `tools/render-jinni.sh` sets it and regenerates the jinni pages that
extend `design-systems/jinni`.

### Responsive layers and reveal

- `at: {"max-width:800": {prop: value}}` on a component replaces props under that viewport width and
  becomes an `@media` rule after the base rules. A dimension token may take `{"value": "clamp(32px,5vw,54px)",
  "unit": "css"}` (letters, digits and `.,%()+-*/` only). `display: none` hides a component. The
  Flutter runtime ignores `at` and css-unit tokens.
- `reveal` holds triggers and named panels anywhere inside it. A node with `shows: <name>` (button, row)
  shows the descendant `panel` whose `name` is `<name>`; `initial` names the panel open first. Use it
  where `tabs` cannot, for example rows that open an inspector.
- `padding_left`, `padding_bottom` and `margin_right` are dimension props like the other spacing props.

### Consistency lint

`renderwright check` also reports, as `lint` issues: a raw colour (`#hex`, `rgb()`), a raw font size, or
a raw spacing or radius value in a prop or in an asset where a token exists; and an override that has the
same look as the base component. Fix by using the token or by deleting the override.

### Data-bound specs (apps)

A screen can declare data sources and parameters, and nodes can repeat, hide and act:

```yaml
title: Goals
params: [id]                                   # values given by navigate, used as {{param.id}}
data:
  goals: {get: "/api/v1/records?kind=goal", fixture: fixtures/goals.json}
  goal:  {get: "/api/v1/records/{{param.id}}", fixture: fixtures/goal.json}
body:
- component: list
  each: goals.records                          # repeats the node; on a stack, list, grid or table it repeats the children
  as: item                                     # the name, item by default; {{index}} is the 0-based position
  children:
  - component: item
    text: "{{item.title}} | default:Untitled"
    action: {navigate: goal, params: {id: "{{item.id}}"}}
  - component: badge
    text: "{{item.status}}"
    when: item.status != done
```

- A source is a GET with a bearer token supplied by the app. `fixture` is a JSON file in the spec
  directory; the Chromium renderer (html, pdf, png, check) and the tests read it, so every screen is
  verifiable offline. A source without a fixture, an unknown source or screen, or a path that is not a
  string of names and indexes is a validation error.
- Paths are dotted names and indexes: `goals.records.0.title`. Roots are a source name, the `each` name,
  `param`, `form` (inputs by their `name`) and `ui` (set by actions). A missing path is empty text.
- `{{path | filter}}` interpolates in `text` and in every string prop and in `get` and `body`. Filters:
  `date` (an ISO timestamp as `2026-09-01`), `number` (grouped, at most 2 decimals), `default:x`.
- `when` is `path` (not null, false, 0, empty), or `path == v`, `path != v`, `path > n`, `path < n`.
- `action` on a button, link, card, row or item is one of `{navigate: screen, params: {...}}`,
  `{open: url}`, `{post: {url, body}, then: refresh | back | {navigate: screen, params}}`,
  `{refresh: true}`, `{set: {name: value}}`. An `input` with a `name` writes `form.<name>`.
- `shell` is the app frame: its first `nav` child lists the screens as `link` or `button` nodes with
  `navigate` actions (the one for the current screen takes the `selected` state), the other children
  are the content. At 900 px wide or more the nav is a left sidebar, below that a bottom bar.
- `chart` draws `kind: line | bar | sparkline` from `series` (a path to an array of points), `x` and `y`
  (paths inside a point), `color` (a token) and `height`; an optional `label`.

`docs/data-binding.md` is the reference and `docs/bundle.schema.json` the schema of the bundle.

### Bundle and the Flutter runtime

`renderwright bundle <spec-dir> -o spec.json` writes the resolved spec as one JSON file: breakpoints,
tokens per theme with every alias resolved, components, screens, the fixtures and the assets as base64.
`flutter/renderwright_flutter` is a Flutter package that loads a bundle and renders every primitive,
the props, the themes (light and dark), the data sources, `each`, `when`, interpolation, actions, local
state and navigation. An app supplies a `DataSource` (HTTP with a bearer token) and an
`ActionHandler`; tests use fixtures. It is built for an iPad first: wide layouts use the sidebar shell.

## Testing

`bash check.sh` runs every cargo test in the workspace and the viewer's tests and build; the root
`jinni.yml` check runs it. `RENDERWRIGHT_BLESS=1` rewrites the export goldens and `TOKENS.md`.

Nothing here is deployed.

### Export theme variables

Run `renderwright css examples/korsar-docs --theme light -o light.css` to
export a standalone stylesheet with the renderer’s resolved custom properties,
including inherited tokens. The default is the first theme in the spec.
No browser or screen is required. Load the fonts separately and reference
tokens with escaped dots, e.g. `body { font: var(--rw-type\.body); }`.
