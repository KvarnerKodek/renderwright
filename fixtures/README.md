# Fixture index

Each fixture starts with a `spec.yaml` manifest. Keep source inputs here and write generated previews to a temporary directory.

| Directory                                                    | Purpose                                          | Consumer                                |
| ------------------------------------------------------------ | ------------------------------------------------ | --------------------------------------- |
| [application/minimal](application/minimal)                   | Small screen and component edits                 | Application viewer and validation tests |
| [application/layout](application/layout)                     | Responsive layout, media and themes              | Browser and Flutter layout tests        |
| [application/mantine-contract](application/mantine-contract) | Stable TypeScript and CSS output in `expected`   | Mantine generator contract tests        |
| [design-systems/base](design-systems/base)                   | Shared tokens, components and gallery            | Document CLI and Flutter                |
| [documents/report](documents/report)                         | Localized summary and details with print layouts | Studio and PDF tests                    |

The report inherits `base` through the sibling `design-systems` directory. Preserve that relationship when copying it. The application server reads the direct children of `application`. Point the document CLI at an individual specification.

Regenerate Flutter test bundles and browser measurements with `bash tools/gen-flutter-fixtures.sh` from the repository root. Review the generated diff alongside the authored changes. See the [application guide](../docs/application.md) and [Studio guide](../docs/studio.md) for commands.
