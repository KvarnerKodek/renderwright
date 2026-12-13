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
