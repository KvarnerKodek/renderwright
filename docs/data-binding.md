# Data binding

The Flutter runtime loads data through a data source. Chromium uses local JSON fixtures to render the same screen offline. Paths under `fixtures/` in a screen are relative to its own specification directory.

## Screen

```yaml
title: Records
params: [id]
data:
  result: { get: "/api/v1/records/{{param.id}}", fixture: fixtures/result.json }
body:
  - component: title
    text: "{{result.records.0.title}}"
```

| Field                 | Meaning                                                                                            |
| --------------------- | -------------------------------------------------------------------------------------------------- |
| `params`              | Names `navigate` gives the screen. Read as `{{param.id}}`.                                         |
| `data.<name>.get`     | A GET. A path on the app's API base, or an absolute URL. May interpolate `param`, `form` and `ui`. |
| `data.<name>.fixture` | Required. A JSON file under `fixtures/` standing in for the response when rendering offline.       |

## Scope and paths

Roots: a data source name, an `each` name (`item` by default), `index` (0-based, inside `each`), `param`,
`form` (inputs by `name`) and `ui` (written by `set` actions). A path is dotted names and indexes:
`result.records.0.title`. A path that does not resolve is empty text, `null` in a condition.

## Interpolation

`{{path | filter | filter}}` in `text`, in every string prop that is not a token reference, in an
`action`, in `id` and in `get`. Filters:

| Filter      | Result                                                                       |
| ----------- | ---------------------------------------------------------------------------- |
| `date`      | An ISO timestamp as `YYYY-MM-DD`; other text unchanged.                      |
| `number`    | A number grouped by thousands with at most 2 decimals; other text unchanged. |
| `fixed:N`   | A number grouped by thousands with exactly N decimals.                       |
| `default:x` | `x` when the value is null, false, 0 or empty.                               |

## Locales

`strings/<locale>.yaml` files, nested names, reach every screen as the root `t`: `{{t.heading}}`. The bundle
carries them as `strings`, a map from locale to the nested texts. The renderer, the CLI (`--locale`) and the
Flutter runtime (`Bundle.locale`, else the first locale) read the same `t`, and `t.meta.locale` is the locale code
by convention. The `title` of a screen and every string prop is interpolated, so a figure `src` may be
`assets/drawings/plan-{{t.meta.locale}}.svg`. The filters `number` and `fixed:N` use the separators of the locale
(`hr`, `sr`, `bs`, `sl`, `de`, `fr`, `it`, `es`, `pt`, `nl`: thin space and comma; otherwise comma and point),
which `t.format.thousands` and `t.format.decimal` override. A runtime that renders a bundle must provide `t`,
the `$locale` scope entry for the filters, and `fixed`.

## each

`each: <path>` with `as: <name>` repeats a node once per array element. On a `stack`, `list`, `grid` or
`table` the container renders once and its children repeat. Elsewhere the node itself repeats. A component's own
children repeat in the same way. A non-array repeats nothing.

## when

`when: <path>` shows the node when the value is not null, false, 0, empty text or an empty array. With an
operator: `path == v`, `path != v`, `path > n`, `path < n`. `v` is a number, `true`, `false`, `null`, a
quoted text or bare text.

## Actions

On a `button`, `link`, `card`, `row` or `item`. Exactly one verb:

| Verb                                | Effect                                                                           |
| ----------------------------------- | -------------------------------------------------------------------------------- |
| `navigate: screen`, `params: {...}` | Opens the screen; params are interpolated.                                       |
| `open: url`                         | Opens a URL outside the app.                                                     |
| `post: {url, body}`                 | POSTs JSON, then runs `then`: `refresh`, `back` or `{navigate: screen, params}`. |
| `refresh: true`                     | Fetches the screen's sources again.                                              |
| `back: true`                        | Pops the navigation stack.                                                       |
| `set: {name: value}`                | Writes `ui.<name>`.                                                              |

A node whose component has a `selected` state takes it when its `navigate` names the current screen.

## Primitives added for apps

`shell`: the app frame. Its one `nav` child lists screens as `link` or `button` nodes; the other children
are the content. From 900 px wide the nav is a sidebar of `navwidth`, below it a bottom bar.
`chart`: `kind: line | bar | sparkline`, `series` (a path to an array), `x` and `y` (paths inside a
point), `color` and `height` (tokens). The last point of a line is marked.
`grid` takes `track: {size.tile}` for as many columns of at least that width as fit.

## Inheritance

`extends: [path-or-name]`, `overrides: {components, screens, breakpoints}`. See the [report and its base system](../fixtures/README.md).
