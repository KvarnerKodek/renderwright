import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support.dart';

void main() {
  setUpAll(loadFonts);

  final dir = Directory('test/fixtures');
  final files =
      dir
          .listSync()
          .whereType<File>()
          .where((f) => f.path.contains('parity-'))
          .toList()
        ..sort((a, b) => a.path.compareTo(b.path));

  for (final file in files) {
    final data = jsonDecode(file.readAsStringSync()) as Map<String, Object?>;
    final bundle = fixture(data['spec'] as String);
    final breakpoint = bundle.breakpoints[data['breakpoint']]!;
    testWidgets('${file.uri.pathSegments.last} matches the Chromium layout', (
      tester,
    ) async {
      await pump(
        tester,
        bundle,
        data['screen'] as String,
        size: Size(breakpoint.width.toDouble(), breakpoint.height.toDouble()),
        brightness: data['theme'] == 'dark'
            ? Brightness.dark
            : Brightness.light,
        params: {'id': '1'},
      );
      final rows = (data['rows'] as List).cast<Map<String, Object?>>();
      var matched = 0;
      final misses = <String>[];
      for (final row in rows) {
        final finder = find.byKey(ValueKey('rw:${row['key']}'));
        if (finder.evaluate().isEmpty) continue;
        final box = (row['box'] as List).cast<int>();
        final r = tester.getRect(finder.first);
        matched++;
        final dx = (r.left - box[0]).abs();
        final dw = (r.width - box[2]).abs();
        if (dx > 6 || dw > 8) {
          misses.add(
            '${row['key']} ${row['text'] ?? ''} chrome=$box flutter=${r.left.round()},${r.top.round()},${r.width.round()},${r.height.round()}',
          );
        }
      }
      expect(
        matched / rows.length,
        greaterThan(0.6),
        reason: 'only $matched of ${rows.length} rows are keyed',
      );
      expect(
        misses,
        isEmpty,
        reason: '${misses.length} of $matched rows differ in x or width',
      );
    });
  }
}
