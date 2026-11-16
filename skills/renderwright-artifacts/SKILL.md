---
name: renderwright-artifacts
description: Generate artifacts, documents and PDFs from a renderwright design spec (tokens, components, screens) instead of hand-written HTML. Use when the user wants a one-pager, spec sheet, datasheet, report, landing page or any page that should share a theme with other pages, needs a PDF, or says renderwright.
---

# Artifacts from a renderwright spec

A spec is text files: tokens per theme, components, screens. The CLI renders it in a real browser to HTML,
PNG or PDF, and measures problems (contrast, overflow, overlap, content below the page). One spec gives
every page the same look, in light and dark, so several documents differ only in content.

## When
- A document or page that will be repeated, restyled or sit beside others: spec sheets, one-pagers,
  reports, marketing screens. Use `examples/korsar-docs` as the template for A4 documents and
  `examples/harbor` for web screens.
- A PDF of exactly one page or a fixed page size.
- Not for a one-off interactive tool or a chart-heavy dashboard: write HTML and use the Artifact tool.

## Layout of a spec directory
```
spec.yaml                 name, breakpoints, themes, page (component styling <body>), components, screens
tokens/<theme>.tokens.json  W3C DTCG: color, font, space, size, radius, type (typography), border
components/<name>.yaml    primitive, props, variants, states, at, children
screens/<name>.yaml       title, body: [nodes]
assets/                   svg figures and images, referenced as assets/<path>
```
Primitives: `stack grid text heading button link input card media nav badge table row cell list item
figure`. A component is a primitive plus design props; a node is `component`, `text`, `props`, `children`,
`variant`, `id`.

## Authoring rules
- Design values are token references only: `padding: '{space.3}'`, `typography: '{type.body}'`, `color:
  '{color.ink}'`. Literals fail validation. Props: color background padding margin gap radius typography
  shadow border opacity track scrim width rule rule_top (tokens); direction align justify wrap case
  textalign (keywords); level columns span (numbers); `src alt href head` (content).
- `columns: 12` on a grid with `span: N` on children gives unequal columns. `table > row > cell`, `cell`
  with `head: true` is a header. `list > item` takes `columns`.
- A breakpoint with `paper: true` is a page: `a4-portrait` 794x1123, `a4-landscape` 1123x794.
- A `figure` takes an SVG under `assets/` and inlines it. Inside the SVG, style with the page's tokens:
  `var(--rw-color\.ink)`, so the figure follows the theme.
- A `media` `src` may be `assets/render.png`.
- Fonts available offline: Inter, JetBrains Mono, Space Grotesk. Nothing loads from the network.
- Write generated specs as JSON-flavoured YAML if easier, then run `renderwright fmt <dir>` for canonical files.

## Locales and multi-page documents
- `strings/<locale>.yaml` (nested names) holds the texts; nodes use `{{t.group.key}}` in `text`, string props and
  the screen `title`. Never write literal words in a screen: `check` lints them. Same keys in every locale.
- `renderwright pdf|png|html|check <dir> <screen> --locale hr`. Keep `t.meta.locale` in each file and name locale
  figures `assets/drawings/x-{{t.meta.locale}}.svg`; every locale must have its file.
- `{{x | fixed:1}}` and `{{x | number}}` follow the locale (Croatian: thin space and comma); `t.format.thousands`
  and `t.format.decimal` override. Numbers inside a string are written per locale by hand.
- `pages: 3` on a screen: three sibling nodes as tall as the paper breakpoint (give the component `height`
  and `clip: hidden`), wrapped in a gapless stack. The PDF has that many pages.
- Have a native speaker review translated wording before it goes to a supplier.

## Pages with panels (web artifacts)
- A breakpoint with `fluid: true` makes a responsive page: its HTML declares `width=device-width`. Use
  `track`, `basis` (growing column), `fixed` (column of a width that shrinks) and `wrap` for layout.
- `tabs` holds `panel` nodes (each with `label`); `props.tab` names the button component, whose `selected`
  state styles the active tab; the bar is `props.tablist` (a stack component) or a `tablist` node among the
  children. Children that are not panels stay visible. A small script switches panels.
- Also `details` (`text` is the summary, `open: true`), `pre`, inline `inline strong code sub link`, and
  `\n` in text for a line break. Spacing props `padding_x padding_y padding_top margin_top margin_bottom`,
  `maxwidth`, `rule_left rule_right`, `gradient`, `center: inline`, `clip: hidden|auto`, `whitespace`.
- A system font stack as a token (`-apple-system`, `sans-serif`) is written unquoted and needs no font.
- `renderwright check` measures every panel, hidden ones too. Also drive the HTML in a browser at 390 and
  320 wide: click each tab and confirm one panel shows and the page does not scroll sideways.

## Inherit the shared design system
Start a new spec from the shared base instead of copying tokens and components:
```yaml
extends: [korsar]        # name under design-systems/, or a relative path
themes: [light, dark]
overrides:
  components: [tiles]    # a name the base also defines must be listed here, and defined in the child
```
- The child keeps only its own files. Token files merge over the base by path, so a child repeats only the
  groups it changes (`korsar-docs` replaces the type, space, size and radius groups with the print scale).
- `renderwright diff <dir>` shows where a child diverges from its base. `check` also lints raw colours in
  SVG assets and overrides or tokens that repeat the base.
- Change a base token once and every child, PDF, page and app follows.
- `design-systems/jinni` is the base of the jinni pages (violet palette, own tokens; it does not extend
  `korsar` because a base with a dark theme would force dark tokens on a light-only page). Export
  `RENDERWRIGHT_DESIGN_SYSTEMS=<repo>/design-systems` so a bare name resolves; `tools/render-jinni.sh` does.

## Responsive and interactive pages
- `at: {"max-width:800": {prop: value}}` on a component replaces props under that viewport width (media
  rule). A dimension token may be `{"value": "clamp(32px,5vw,54px)", "unit": "css"}`. `display: none` hides.
  The Flutter runtime ignores `at` and css-unit tokens.
- `reveal` holds triggers and named panels: any node with `shows: <name>` (button, row) shows the descendant
  `panel` with `name: <name>`; `initial` names the one open first (a name matching none hides all). Use it
  where `tabs` cannot, e.g. rows that open an inspector.

## Apps from the same spec
- Screens take `params`, `data` sources (`get` URL plus a `fixture` for rendering) and bind with
  `{{path | date|number|default:x}}`, `each`, `as`, `when`, and an `action` (`navigate`, `open`, `post` with
  `then`, `back`, `refresh`, `set`). `shell` (sidebar from 900 px, bottom bar below) and `chart`
  (`kind: line|bar|sparkline`, `series`, `x`, `y`) are primitives. Reference: `docs/data-binding.md`.
- `renderwright bundle <dir> -o app.json` writes the resolved spec (schema `docs/bundle.schema.json`).
- `flutter/renderwright_flutter` renders a bundle: `RenderwrightApp(bundle:, data:, actions:, initial:)`.
  Test with `flutter test`; the parity test checks layout against the Chromium export tree.

## Commands
```
renderwright check <dir> <screen> [--theme T] [--breakpoint B] [--outline L1]   # issues, exit 1 on any
renderwright pdf   <dir> <screen> [--theme T] [--breakpoint B] [--locale L] -o out.pdf
renderwright png   <dir> <screen> ... -o out.png
renderwright html  <dir> <screen> ... -o out.html
renderwright fmt   <dir>
renderwright diff  <dir>
renderwright bundle <dir> -o app.json
```
Build once in the renderwright repo: `cargo build --release -p renderwright-cli`; the binary is
`target/release/renderwright`. Set `RENDERWRIGHT_CHROME` to a Chrome or chrome-headless-shell binary
(on macOS `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome` is found by default).

## Verify, always
1. `check` prints `no issues` or each measured issue with its node. Fix every one: clipped or overflowing
   text, overlaps, contrast, and `overflow y N > H` on `doc` meaning the content is taller than the page.
2. Rasterise and look: `pdftoppm -r 130 -png out.pdf page`, then read the PNG. Check text size, drawings,
   alignment, both themes. Compare against the previous version when there is one.
3. For a PDF confirm the page count (`pdfinfo out.pdf | grep Pages`).

## Publish
- PDF: deliver the file with SendUserFile.
- Web page: `renderwright html ... -o page.html`, then publish the file with the Artifact tool (the
  HTML is self-contained; fonts are inlined by the renderer and nothing else is fetched).
- Keep the spec directory with the project so the next document reuses the theme.
