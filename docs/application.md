# Application screens

Run `bash tools/preview.sh` from the repository root to browse the [application fixtures](../fixtures/application). Open [the viewer](http://127.0.0.1:8097) after the server starts. The script disables saving.

| Environment variable  | Purpose                                     | Preview default         |
| --------------------- | ------------------------------------------- | ----------------------- |
| `RENDERWRIGHT_ROOT`   | Parent directory of application specs       | `fixtures/application`  |
| `RENDERWRIGHT_ADDR`   | Server address                              | `127.0.0.1:8097`        |
| `RENDERWRIGHT_VIEWER` | Compiled viewer directory set by the script | `viewer/dist`           |
| `RENDERWRIGHT_API`    | Server URL for the MCP client               | `http://127.0.0.1:8097` |

## Adapt a component to the viewport

The [minimal manifest](../fixtures/application/minimal/spec.yaml) declares a width and height for each breakpoint. A breakpoint applies from its width up to the next wider breakpoint. Use the same names in the component or node’s `at` map.

```yaml
- component: card
  props: { direction: row }
  at:
    mobile: { direction: column }
```

A node’s responsive properties override the component, including variants and states. Use `hidden: true` to remove a node in that range. Set `width` to a dimension token, `auto` or `full`. Validation rejects undeclared breakpoints.

## Select a child

When a node inherits its children from a component, `select` activates one direct child by ID. The [selection test](../crates/render/tests/select.rs) defines a tab group with an `active` variant on each tab.

```yaml
- component: project_tabs
  select: tab-plan
```

Validation rejects a selection if the node supplies its own children, the ID is missing or the selected child lacks an `active` variant.

## Generate Mantine styles

Run this from the repository root.

```sh
OUT="$(mktemp -d)"
cargo run --locked -p renderwright-codegen -- mantine "$PWD/fixtures/application/mantine-contract" "$OUT"
```

- `theme.generated.ts` exports `generatedTheme` with typography, colors, spacing, shadows, breakpoints and Mantine component defaults.
- `tokens.generated.css` defines token variables, dark theme overrides and component rules. Pass `--no-components` after `mantine` to omit the component rules.

Each file starts with a SHA-256 digest of the manifest and its inputs. The [contract test](../crates/codegen/tests/contract.rs) compares both files byte for byte with the [expected output](../fixtures/application/mantine-contract/expected).

## Review screens

The render endpoint accepts `format=pdf`. See the [API schema](../viewer/openapi.json) for request fields. The MCP review tool takes a loaded application spec ID and one to six viewport and theme combinations. Each result includes issues and a PNG in request order. MCP PDF output requires a new file path.
