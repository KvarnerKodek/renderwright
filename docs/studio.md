# Renderwright Studio

Compile a trusted local project into an offline review surface. The CLI embeds the renderer, component samples, responsive rules, theme values, fonts and assets. Anyone with the resulting HTML can read its fixtures and source data. Use sample data when sharing.

## Author a project

Use the existing spec directory and bundle format. A component child with `props.slot` names a default region. Supply a child with the matching `props.fill` at the call site to replace that region. Unfilled regions keep their defaults. Use direct children and keep fills separate from ordinary child lists.

For the web renderer, set `container: inline-size` on a parent and use `container:max-width:600` in a descendant's responsive rules. Text controls include `textwrap`, `optical` and `numerals`. The duration token controls CSS transitions and respects reduced motion. Hover, focus and pressed states map to browser interaction. Disabled and loading controls block input.

An optional `fixtures/studio.json` supplies review information. Asset names in the model must match bundle keys.

```json
{
  "home": "dashboard",
  "components": {
    "button": {"group": "Controls", "use": "Commit an action.", "example": "Save"}
  },
  "models": {
    "case": {"width": 155, "height": 108, "depth": 37, "radius": 14, "logo": "assets/logo.svg"}
  }
}
```

## Inspect and share

```sh
renderwright studio "$SPEC" -o "$OUT/studio.html"
renderwright catalog "$SPEC" -o "$OUT/catalog.json"
```

Open the HTML in a current desktop browser. Search with /, choose a viewport and compare themes. Select a layer to see its implementation and measurements. Use the inspector for token overrides, copy, spacing and the first path of an SVG. The enclosure study supports rotation, lighting and material previews. Local edits and comments are scoped to this project and URL. Export edits downloads a JSON review record. Apply accepted changes to the authored files and regenerate. Clearing browser storage removes local drafts.

## Compare and release

Use Node 22 or later. Run the following in a project with playwright-core, axe-core and pngjs installed. Set RENDERWRIGHT_CHROME to the Chromium executable. Use a fresh output directory for each run.

```sh
renderwright explore "$SPEC" --component button --variations 10 -o "$OUT/ideas"
renderwright compare "$SPEC" --screen dashboard -o "$OUT/before"
renderwright review "$SPEC" --screen dashboard --against "$OUT/before" --threshold 0.001 -o "$OUT/after"
renderwright audit "$SPEC" -o "$OUT/audit"
renderwright export "$SPEC" -o "$OUT/release"
```

Compare captures the viewport and theme matrix. Explore cycles through existing states, variants and themes, then varies radius, padding and tracking. Review compares corresponding PNGs. A pixel counts when any RGB channel changes by more than eight. The default allowed fraction is zero. Missing baselines and changes over threshold fail review. Inspect the HTML gallery and machine-readable review.json together. Audit checks rendered geometry, controls, images and axe violations with network access blocked. Test real interactions and assistive technology separately.

Export produces standalone HTML, stylesheets, themed assets, registry hashes, studio, a Flutter runtime bundle and a React adapter. Add --all for PNGs and paper PDFs. The React adapter provides primitives, slots and state attributes. Supply product logic and event handlers in the application. Browser-specific layout, typography and effects can differ in Flutter. To test a project bundle, set RENDERWRIGHT_TEST_BUNDLE to its absolute path and run the external bundle test in the Flutter package.
