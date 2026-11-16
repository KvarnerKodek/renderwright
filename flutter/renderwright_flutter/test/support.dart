import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/renderwright_flutter.dart';

Future<void> loadFonts() async {
  for (final (family, file) in [
    ('Inter', 'Inter.ttf'),
    ('Space Grotesk', 'SpaceGrotesk.ttf'),
    ('JetBrains Mono', 'JetBrainsMono.ttf'),
  ]) {
    final bytes = File('fonts/$file').readAsBytesSync();
    final loader = FontLoader(family)
      ..addFont(Future.value(ByteData.view(bytes.buffer)));
    await loader.load();
  }
}

Bundle fixture(String name) =>
    Bundle.parse(File('test/fixtures/$name.json').readAsStringSync());

Bundle inline(Map<String, Object?> json) => Bundle.fromJson({
  'renderwright': 1,
  'name': 'inline',
  'breakpoints': {
    'd': {'width': 800, 'height': 600},
  },
  'page': null,
  'themes': {'light': _tokens},
  'components': const {},
  'screens': const {},
  'fixtures': const {},
  'assets': const {},
  ...json,
});

const _tokens = {
  'color.ink': {'type': 'color', 'value': '#102030'},
  'color.panel': {'type': 'color', 'value': '#eef2f5'},
  'color.teal': {'type': 'color', 'value': '#0a7f93'},
  'space.1': {
    'type': 'dimension',
    'value': {'value': 4, 'unit': 'px'},
  },
  'space.2': {
    'type': 'dimension',
    'value': {'value': 8, 'unit': 'px'},
  },
  'size.w': {
    'type': 'dimension',
    'value': {'value': 120, 'unit': 'px'},
  },
  'radius.r': {
    'type': 'dimension',
    'value': {'value': 6, 'unit': 'px'},
  },
  'border.line': {
    'type': 'border',
    'value': {
      'color': '#c9d4da',
      'width': {'value': 1, 'unit': 'px'},
      'style': 'solid',
    },
  },
  'type.body': {
    'type': 'typography',
    'value': {
      'fontFamily': ['Inter', 'sans-serif'],
      'fontSize': {'value': 14, 'unit': 'px'},
      'fontWeight': 'normal',
      'lineHeight': 1.4,
    },
  },
};

Json comp(
  String primitive, [
  Json props = const {},
  List<Object?> children = const [],
]) => {'primitive': primitive, 'props': props, 'children': children};

Json node(
  String component, {
  String? text,
  Json? props,
  List<Object?>? children,
  Json? extra,
}) => {
  'component': component,
  if (text != null) 'text': text,
  if (props != null) 'props': props,
  if (children != null) 'children': children,
  ...?extra,
};

Future<RenderwrightController> pump(
  WidgetTester tester,
  Bundle bundle,
  String screen, {
  Size size = const Size(800, 600),
  Brightness brightness = Brightness.light,
  DataSource? data,
  ActionHandler? actions,
  Json params = const {},
  Map<String, SlotBuilder> slots = const {},
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.resetPhysicalSize);
  await tester.pumpWidget(
    RenderwrightApp(
      bundle: bundle,
      data: data ?? FixtureDataSource(bundle),
      actions: actions ?? RecordingActionHandler(),
      initial: screen,
      initialParams: params,
      slots: slots,
      themeMode: brightness == Brightness.dark
          ? ThemeMode.dark
          : ThemeMode.light,
    ),
  );
  await tester.pumpAndSettle();
  return ControllerScope.of(tester.element(find.byType(ScreenView).first));
}

Rect rectOf(WidgetTester tester, String path) =>
    tester.getRect(find.byKey(ValueKey('rw:$path')));
