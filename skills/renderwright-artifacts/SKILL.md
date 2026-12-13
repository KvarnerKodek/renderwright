---
name: renderwright-artifacts
description: Generate artifacts, documents and PDFs from a renderwright design spec (tokens, components, screens) instead of hand-written HTML. Use when the user wants a one-pager, spec sheet, datasheet, report, landing page or any page that should share a theme with other pages, needs a PDF, or says renderwright.
---

# Renderwright artifacts

Use the [fixture index](../../fixtures/README.md) to choose a starting specification. Work with synthetic inputs and keep project data outside this library.

1. Follow the [quick start](../../README.md) to build the CLI and locate Chromium.
2. Reuse shared components and tokens. Define screens in the manifest and keep translated strings and data fixtures separate. Consult the [binding reference](../../docs/data-binding.md).
3. Render the target screen at each required theme and breakpoint. Inspect page boundaries, text overflow and missing assets.
4. Follow the [Studio guide](../../docs/studio.md) for comparison, PDF composition and export. Review embedded source data before sharing.
