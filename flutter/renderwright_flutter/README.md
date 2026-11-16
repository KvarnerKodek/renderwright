# renderwright_flutter

Runs a renderwright bundle as a Flutter app. The bundle is the resolved spec (`renderwright bundle <spec> -o app.json`, schema in `docs/bundle.schema.json`), so a token change in the shared design system shows in HTML, PDF and the app.

```dart
final bundle = Bundle.parse(await rootBundle.loadString('assets/app.json'));
final data = HttpDataSource(baseUrl: 'https://example.com', token: token);
runApp(RenderwrightApp(
  bundle: bundle,
  data: data,
  actions: HttpActionHandler(data: data),
  initial: 'home',
));
```

- `DataSource` loads each screen source (`HttpDataSource` with a bearer token, `FixtureDataSource` for previews and tests).
- `ActionHandler` performs `post` and `open` (`HttpActionHandler`, `RecordingActionHandler` for tests).
- Interpolation, `each`, `when`, filters, `param`, `form` and `ui` follow `crates/spec/src/bind.rs` and `docs/data-binding.md`.
- The `shell` primitive is a sidebar from 900 px wide and a bottom bar below.
- Inter, Space Grotesk and JetBrains Mono ship with the package.

Tests: `flutter test`. `test/parity_test.dart` compares the layout against the Chromium export tree; regenerate fixtures with `tools/gen-flutter-fixtures.sh` and `tools/gen-flutter-parity.py`.
