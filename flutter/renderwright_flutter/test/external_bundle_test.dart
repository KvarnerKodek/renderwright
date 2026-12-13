import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/renderwright_flutter.dart';

import 'support.dart';

void main() {
  final source = Platform.environment['RENDERWRIGHT_TEST_BUNDLE'];
  if (source == null) {
    test(
      'external design bundle',
      () {},
      skip: 'Set RENDERWRIGHT_TEST_BUNDLE to a bundle file',
    );
    return;
  }
  final bundle = Bundle.parse(File(source).readAsStringSync());
  setUpAll(loadFonts);
  for (final screen in bundle.screens.keys) {
    for (final size in [const Size(390, 844), const Size(1280, 900)]) {
      testWidgets('$screen at ${size.width}', (tester) async {
        await pump(tester, bundle, screen, size: size);
        expect(tester.takeException(), isNull);
        expect(find.byType(ScreenView), findsOneWidget);
      });
    }
  }
}
