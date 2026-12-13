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

## Verify the runtime

From the repository root, use a Flutter SDK compatible with [pubspec.yaml](pubspec.yaml).

```sh
cd flutter/renderwright_flutter
flutter pub get
flutter analyze
flutter test
```

The parity tests compare layout with Chromium measurements. To refresh bundles and measurements, run `bash tools/gen-flutter-fixtures.sh` from the repository root. See the [fixture index](../../fixtures/README.md). Set `RENDERWRIGHT_TEST_BUNDLE` to an absolute bundle path to include the optional external test.
