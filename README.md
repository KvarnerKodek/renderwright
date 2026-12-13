# Renderwright

Renderwright turns YAML specifications into responsive screens, printable documents and reusable design tokens. Use the document CLI for Studio, PDF and bundle exports. Use the application server for interactive previews and the Mantine generator for application styles.

## Render a report

Start at the repository root with stable Rust, Node.js 22 or later, npm and Bash. The Chromium helper downloads a pinned headless browser on first use. To supply an existing executable, set `RENDERWRIGHT_CHROME` before running the helper.

```sh
ROOT="$PWD"
SPEC="$ROOT/fixtures/documents/report"
OUT="$(mktemp -d)"
cargo build --locked -p renderwright-cli
export PATH="$ROOT/target/debug:$PATH"
export RENDERWRIGHT_CHROME="$(bash "$ROOT/tools/chromium.sh")"
renderwright studio "$SPEC" -o "$OUT/studio.html"
renderwright pdf "$SPEC" summary --breakpoint a4-portrait -o "$OUT/summary.pdf"
printf '%s\n' "$OUT"
```

Open the HTML file in a browser to inspect the design. Keep the shell variables for the [Studio guide](docs/studio.md).

## Find the right entry point

| Task                                           | Guide                                                   | Implementation                                                                                        |
| ---------------------------------------------- | ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Choose a working specification                 | [Fixture index](fixtures/README.md)                     | [Shared design system](fixtures/design-systems/base)                                                  |
| Inspect, compare and export documents          | [Studio and PDF workflows](docs/studio.md)              | [CLI](crates/cli), [document spec](crates/document-spec), [document renderer](crates/document-render) |
| Preview application screens or generate styles | [Application guide](docs/application.md)                | [Viewer](viewer), [server](crates/server), [MCP](crates/mcp), [code generator](crates/codegen)        |
| Bind data and actions                          | [Binding reference](docs/data-binding.md)               | [Application spec](crates/spec), [application renderer](crates/render)                                |
| Run a bundle in Flutter                        | [Flutter guide](flutter/renderwright_flutter/README.md) | [Bundle schema](docs/bundle.schema.json)                                                              |

## Run locally

Run `bash tools/preview.sh` and visit [the local viewer](http://127.0.0.1:8097). For a container, run `docker build -t renderwright .` followed by `docker run --rm -p 127.0.0.1:8097:8097 renderwright`.

Use trusted specifications and assets. Keep the preview service private. Studio files and bundles can contain source data and embedded assets. Review exports before sharing them.

## Verify changes

Run `bash check.sh` for repository checks, Rust workspace tests, PDF composition tests and the viewer tests and build. For runtime changes, also run the [Flutter checks](flutter/renderwright_flutter/README.md). Read the [contribution rules](AGENTS.md) before adding fixtures or generated files.

### Hosting a design library

Generate the standalone Studio as usual. Link directly to an item with
`studio.html#screen/home` or `studio.html#component/button`.
For a searchable library copy `index.html`, `library.css`, `library.js` and `graph.mjs` from `tools/studio` to a
dedicated public directory with your generated Studio, previews, theme.css
and catalog.json. Use trusted build outputs only. A minimal catalog looks like

```json
{"brand":"Example","title":"Library","editor":"studio.html","items":[
  {"title":"Home","group":"Web","detail":"Screen","cover":"home.png","href":"studio.html#screen/home"},
  {"title":"Sample","group":"Print","detail":"PDF","pages":["page.jpg"],"href":"sample.pdf"}
]}
```

Serve the directory with your authenticated static host, or run
`STUDIO_HEADER=X-Identity STUDIO_PREFIX=/library/ node tools/studio/serve.mjs public`
behind a trusted reverse proxy on the same host. The server binds to loopback
on PORT (default 8080). The proxy must authenticate and authorize every request,
strip client identity headers and set the configured header itself. All local
processes that can reach the port must be trusted. For custom authentication,
import studio from serve.mjs and supply an async authorize(request) callback.
Missing authorization denies access. Keep secrets and source files outside the root.

For a hierarchy, define `sections` as a map from section names to descriptions,
choose a default `home` section and give every item a matching `section`.
Groups filter within the selected section. Assign unique `id` values to
documents and point each derived document's `parent` to its template ID.
The preview links both directions. The publisher builds the documents and
their previews before serving them. The viewer does not edit published files.

### Library relationships and review

Use `areas` to map top-level names to ordered arrays of section names. The
optional `aliases` map preserves old links. Use `#item/<encoded ID>` for a
specific design. Each item's `dependencies` array names the other designs
it consumes. A parent counts as a dependency unless `reference` is true.
The graph rejects duplicate IDs, missing dependencies and cycles. Supply a
`source` URL and optional `themes`, `devices`, `states` and `variants` arrays
for an interactive editor item. Set `interactive` to true for its editor link.
The embedded preview ignores saved proposals. Compare accepts a second
catalog item or a local raster image that stays in the browser.

For an optional gated review, run
`node tools/studio/review.mjs candidate baseline review-directory command [args...]`
with private directories containing static builds. The third directory must
be new. Compare uses matching IDs and page images. Only the temporary review
copy contains the baseline comparisons. The private link binds to loopback
and expires when the process exits. Keep the link private. The host command
must validate and publish the frozen candidate and handle rollback. The
normal static host provides no publication handler.

### Native Flutter constants

Use `node tools/flutter/tokens.mjs source.json tokens.g.dart` for existing
Flutter widgets that consume compile-time constants. The input maps Dart class
names to fields, each with a type and value. For example,
`{"Surface":{"ink":{"type":"color","value":"#112233ff"}}}`.
Supported types are color (CSS RGB or RGBA hex), number (double), string,
strings and weight (100 to 900 in steps of 100). Resolve aliases in the
source project before generating. No runtime package is needed.

For native screen previews, set `pages` to an array of image paths and `views`
to a corresponding array of viewport labels. The viewer offers size switching,
keyboard navigation and an original-size image link. Use `startPage` to choose
the initial view and `cover` for a separate gallery thumbnail.

Open `studio.html?theme=dark&device=mobile#screen/home` to select an available theme and device for a screen.
