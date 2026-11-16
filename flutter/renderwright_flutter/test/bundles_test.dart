import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/renderwright_flutter.dart';

import 'support.dart';

const sizes = {
  'ipad': Size(820, 1180),
  'ipad-landscape': Size(1180, 820),
  'phone': Size(390, 844),
};

void main() {
  setUpAll(loadFonts);

  for (final name in ['korsar', 'harbor', 'korsar-docs', 'minimal']) {
    final bundle = fixture(name);
    for (final screen in bundle.screens.keys) {
      for (final size in sizes.entries) {
        for (final brightness in Brightness.values) {
          testWidgets(
            '$name/$screen renders at ${size.key} ${brightness.name}',
            (tester) async {
              if (name == 'korsar-docs' && size.key != 'ipad') return;
              await pump(
                tester,
                bundle,
                screen,
                size: size.value,
                brightness: brightness,
                params: {'id': '1'},
              );
              expect(tester.takeException(), isNull);
              expect(find.byType(ScreenView), findsOneWidget);
            },
          );
        }
      }
    }
  }

  testWidgets(
    'the gallery lists the fixture goals and navigates to the detail',
    (tester) async {
      final bundle = fixture('korsar');
      final c = await pump(tester, bundle, 'gallery', size: sizes['ipad']!);
      expect(find.byKey(const ValueKey('rw:.0')), findsOneWidget);
      expect(c.top.data.keys, isNotEmpty);
      await c.navigate('detail', {'id': '1'});
      await tester.pumpAndSettle();
      expect(c.top.screen, 'detail');
      expect(tester.takeException(), isNull);
    },
  );
}
