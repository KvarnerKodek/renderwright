import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/renderwright_flutter.dart';
import 'package:renderwright_flutter/src/render.dart' show ChartPainter;

import 'support.dart';

const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';

Bundle app(
  List<Object?> body, {
  Json components = const {},
  Json data = const {},
  Json fixtures = const {},
  Json assets = const {},
  List<String> params = const [],
}) => inline({
  'components': {
    'box': comp('stack', {'gap': '{space.2}'}),
    'row': comp('stack', {'direction': 'row', 'gap': '{space.2}'}),
    'chip': comp('badge', {
      'padding_x': '{space.2}',
      'padding_y': '{space.1}',
      'background': '{color.panel}',
      'radius': '{radius.r}',
    }),
    'btn': {
      'primitive': 'button',
      'props': {
        'padding_x': '{space.2}',
        'padding_y': '{space.2}',
        'background': '{color.teal}',
      },
      'states': {
        'disabled': {'opacity': '{space.1}'},
      },
    },
    ...components,
  },
  'screens': {
    'home': {'title': 'Home', 'params': params, 'data': data, 'body': body},
    'other': {
      'title': 'Other',
      'body': [node('text', text: 'other page')],
    },
  },
  'fixtures': fixtures,
  'assets': assets,
});

void main() {
  setUpAll(loadFonts);

  testWidgets('a column stacks its children with the gap between them', (
    tester,
  ) async {
    final b = app([
      node(
        'box',
        children: [
          node('text', text: 'one'),
          node('text', text: 'two'),
        ],
      ),
    ]);
    await pump(tester, b, 'home');
    final one = rectOf(tester, '.0.0');
    final two = rectOf(tester, '.0.1');
    expect(two.top - one.bottom, closeTo(8, 0.5));
    expect(one.width, closeTo(800, 0.5));
  });

  testWidgets('a row lays its children side by side with the gap', (
    tester,
  ) async {
    final b = app([
      node(
        'row',
        children: [
          node('text', text: 'left'),
          node('text', text: 'right'),
        ],
      ),
    ]);
    await pump(tester, b, 'home');
    final l = rectOf(tester, '.0.0');
    final r = rectOf(tester, '.0.1');
    expect(r.left - l.right, closeTo(8, 0.5));
    expect(l.top, r.top);
  });

  testWidgets('justify between pushes the last child to the edge', (
    tester,
  ) async {
    final b = app([
      node(
        'row',
        props: {'justify': 'between'},
        children: [
          node('text', text: 'a'),
          node('text', text: 'b'),
        ],
      ),
    ]);
    await pump(tester, b, 'home');
    expect(rectOf(tester, '.0.1').right, closeTo(800, 0.5));
    expect(rectOf(tester, '.0.0').left, 0);
  });

  testWidgets('a grid of three columns gives each cell a third of the width', (
    tester,
  ) async {
    final b = app(
      [
        node(
          'grid',
          props: {'columns': 3, 'gap': '{space.2}'},
          children: [for (var i = 0; i < 4; i++) node('text', text: 'c$i')],
        ),
      ],
      components: {'grid': comp('grid')},
    );
    await pump(tester, b, 'home');
    final w = (800 - 16) / 3;
    expect(rectOf(tester, '.0.0').width, closeTo(w, 0.5));
    expect(rectOf(tester, '.0.1').left, closeTo(w + 8, 0.5));
    expect(
      rectOf(tester, '.0.3').top,
      greaterThan(rectOf(tester, '.0.0').bottom),
    );
  });

  testWidgets('a grid track fits as many columns as the width allows', (
    tester,
  ) async {
    final b = app(
      [
        node(
          'grid',
          props: {'track': '{size.w}', 'gap': '{space.2}'},
          children: [for (var i = 0; i < 9; i++) node('text', text: 'c$i')],
        ),
      ],
      components: {'grid': comp('grid')},
    );
    await pump(tester, b, 'home');
    expect(rectOf(tester, '.0.5').top, rectOf(tester, '.0.0').top);
    expect(rectOf(tester, '.0.6').top, greaterThan(rectOf(tester, '.0.0').top));
  });

  testWidgets('a span makes a cell wider', (tester) async {
    final b = app(
      [
        node(
          'grid',
          props: {'columns': 4},
          children: [
            node('text', text: 'wide', props: {'span': 3}),
            node('text', text: 'narrow'),
          ],
        ),
      ],
      components: {'grid': comp('grid')},
    );
    await pump(tester, b, 'home');
    expect(rectOf(tester, '.0.0').width, closeTo(600, 0.5));
    expect(rectOf(tester, '.0.1').width, closeTo(200, 0.5));
  });

  testWidgets('text takes its colour and typography from tokens', (
    tester,
  ) async {
    final b = app([
      node(
        'text',
        text: 'hello',
        props: {
          'color': '{color.teal}',
          'typography': '{type.body}',
          'case': 'uppercase',
        },
      ),
    ]);
    await pump(tester, b, 'home');
    final text = tester.widget<Text>(find.text('HELLO'));
    final style = DefaultTextStyle.of(tester.element(find.text('HELLO'))).style;
    expect(text.data ?? text.textSpan?.toPlainText(), 'HELLO');
    expect(style.color, const Color(0xFF0A7F93));
    expect(style.fontSize, 14);
    expect(style.fontFamily, 'Inter');
  });

  testWidgets('padding, margin, radius and border size the box', (
    tester,
  ) async {
    final b = app([
      node(
        'box',
        props: {
          'padding': '{space.2}',
          'margin': '{space.1}',
          'border': '{border.line}',
          'radius': '{radius.r}',
          'background': '{color.panel}',
        },
        children: [node('text', text: 'x')],
      ),
    ]);
    await pump(tester, b, 'home');
    final r = rectOf(tester, '.0');
    expect(r.left, 0);
    expect(r.width, 800);
    final inner = rectOf(tester, '.0.0');
    expect(inner.left, closeTo(4 + 1 + 8, 0.5));
  });

  testWidgets('width and maxwidth with centre constrain a node', (
    tester,
  ) async {
    final b = app([
      node(
        'box',
        props: {'width': '{size.w}'},
        children: [node('text', text: 'fixed')],
      ),
      node(
        'box',
        props: {'maxwidth': '{size.w}', 'center': 'inline'},
        children: [node('text', text: 'centred')],
      ),
    ]);
    await pump(tester, b, 'home');
    expect(rectOf(tester, '.0').width, 120);
    final c = rectOf(tester, '.1');
    expect(c.width, 120);
  });

  testWidgets('a button runs its navigate action and a disabled one does not', (
    tester,
  ) async {
    final b = app([
      node(
        'btn',
        text: 'Go',
        extra: {
          'action': {'navigate': 'other'},
        },
      ),
      node(
        'btn',
        text: 'Off',
        extra: {
          'state': 'disabled',
          'action': {'navigate': 'other'},
        },
      ),
    ]);
    final c = await pump(tester, b, 'home');
    await tester.tap(find.text('Off'));
    await tester.pumpAndSettle();
    expect(c.top.screen, 'home');
    await tester.tap(find.text('Go'));
    await tester.pumpAndSettle();
    expect(c.top.screen, 'other');
    expect(find.text('other page'), findsOneWidget);
    c.back();
    await tester.pumpAndSettle();
    expect(c.top.screen, 'home');
  });

  testWidgets('a link with an href opens it', (tester) async {
    final actions = RecordingActionHandler();
    final b = app(
      [
        node('link', text: 'site', props: {'href': 'https://example.com'}),
      ],
      components: {'link': comp('link')},
    );
    await pump(tester, b, 'home', actions: actions);
    await tester.tap(find.text('site'));
    expect(actions.opened, ['https://example.com']);
  });

  testWidgets('a post action sends its body and then refreshes', (
    tester,
  ) async {
    final actions = RecordingActionHandler();
    final b = app(
      [
        node(
          'btn',
          text: 'Save',
          extra: {
            'action': {
              'post': {
                'url': '/api/x/{{param.id}}',
                'body': {'status': 'done', 'by': '{{param.id}}'},
              },
              'then': 'refresh',
            },
          },
        ),
      ],
      params: ['id'],
    );
    await pump(tester, b, 'home', actions: actions, params: {'id': '7'});
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    expect(actions.posts.single.$1, '/api/x/7');
    expect(actions.posts.single.$2, {'status': 'done', 'by': '7'});
  });

  testWidgets('a set action writes ui state that when reads', (tester) async {
    final b = app([
      node(
        'btn',
        text: 'Open',
        extra: {
          'action': {
            'set': {'panel': 'yes'},
          },
        },
      ),
      node('text', text: 'revealed', extra: {'when': 'ui.panel == yes'}),
    ]);
    await pump(tester, b, 'home');
    expect(find.text('revealed'), findsNothing);
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    expect(find.text('revealed'), findsOneWidget);
  });

  testWidgets('an input writes form state', (tester) async {
    final b = app(
      [
        node('input', props: {'name': 'q', 'placeholder': 'search'}),
        node('text', text: 'you typed {{form.q}}'),
      ],
      components: {'input': comp('input')},
    );
    final c = await pump(tester, b, 'home');
    await tester.enterText(find.byType(TextField), 'sample');
    await tester.pumpAndSettle();
    expect(c.form['q'], 'sample');
    expect(find.text('you typed sample'), findsOneWidget);
  });

  testWidgets('each, when and interpolation render the fixture', (
    tester,
  ) async {
    final b = app(
      [
        node(
          'list',
          props: {'gap': '{space.1}'},
          extra: {'each': 'goals.records', 'as': 'g'},
          children: [
            node(
              'item',
              text: '{{g.title | default:Untitled}} {{g.n | number}}',
              children: [
                node(
                  'chip',
                  text: '{{g.status}}',
                  extra: {'when': 'g.status != done'},
                ),
              ],
            ),
          ],
        ),
      ],
      components: {'list': comp('list'), 'item': comp('item')},
      data: {
        'goals': {'get': '/g', 'fixture': 'fixtures/g.json'},
      },
      fixtures: {
        'fixtures/g.json': {
          'records': [
            {'title': 'Ship', 'status': 'open', 'n': 1500},
            {'title': null, 'status': 'done', 'n': 2},
          ],
        },
      },
    );
    await pump(tester, b, 'home');
    expect(
      find.textContaining('Ship 1,500', findRichText: true),
      findsOneWidget,
    );
    expect(
      find.textContaining('Untitled 2', findRichText: true),
      findsOneWidget,
    );
    expect(find.text('open'), findsOneWidget);
    expect(find.text('done'), findsNothing);
    expect(find.text('•'), findsNWidgets(2));
  });

  testWidgets('a two column list puts items side by side', (tester) async {
    final b = app(
      [
        node(
          'list',
          props: {'columns': 2},
          children: [for (var i = 0; i < 3; i++) node('item', text: 'i$i')],
        ),
      ],
      components: {'list': comp('list'), 'item': comp('item')},
    );
    await pump(tester, b, 'home');
    expect(
      tester.getTopLeft(find.text('i1')).dy,
      tester.getTopLeft(find.text('i0')).dy,
    );
    expect(
      tester.getTopLeft(find.text('i2')).dy,
      greaterThan(tester.getTopLeft(find.text('i0')).dy),
    );
  });

  testWidgets('inline children style a run of text', (tester) async {
    final b = app(
      [
        node(
          'text',
          text: 'a ',
          children: [
            node('strong', text: 'bold'),
            node('code', text: 'mono'),
          ],
        ),
      ],
      components: {'strong': comp('strong'), 'code': comp('code')},
    );
    await pump(tester, b, 'home');
    final rich = tester.widget<RichText>(
      find.byWidgetPredicate(
        (w) => w is RichText && w.text.toPlainText() == 'a boldmono',
      ),
    );
    final spans = ((rich.text as TextSpan).children!.single as TextSpan)
        .children!
        .cast<TextSpan>();
    expect(spans[0].style?.fontWeight, FontWeight.w700);
    expect(spans[1].style?.fontFamily, 'JetBrains Mono');
  });

  testWidgets('a media node shows its asset and lays children over it', (
    tester,
  ) async {
    final b = app(
      [
        node(
          'media',
          props: {'src': 'assets/x.png', 'scrim': '{color.panel}'},
          children: [node('text', text: 'caption')],
        ),
      ],
      components: {'media': comp('media')},
      assets: {
        'assets/x.png': {'type': 'image/png', 'base64': png},
      },
    );
    await pump(tester, b, 'home');
    expect(find.byType(Image), findsOneWidget);
    expect(find.text('caption'), findsOneWidget);
    expect(rectOf(tester, '.0').width, 800);
  });

  testWidgets('a figure draws its svg with theme colours', (tester) async {
    const svg =
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><rect width="100" height="50" fill="var(--rw-color\\.teal)"/></svg>';
    final b = app(
      [
        node('figure', props: {'src': 'assets/f.svg'}),
      ],
      components: {'figure': comp('figure')},
      assets: {
        'assets/f.svg': {
          'type': 'image/svg+xml',
          'base64': base64Encode(utf8.encode(svg)),
        },
      },
    );
    await pump(tester, b, 'home');
    expect(find.byType(SvgPicture), findsOneWidget);
    final r = rectOf(tester, '.0');
    expect((r.width, r.height), (800.0, 400.0));
  });

  testWidgets('a table fixes the column width a cell names', (tester) async {
    final b = app(
      [
        node(
          'table',
          children: [
            node(
              'tr',
              children: [
                node('th', text: 'Name'),
                node('plain', text: 'Value'),
              ],
            ),
            node(
              'tr',
              children: [
                node('td', text: 'a'),
                node('td', text: 'b'),
              ],
            ),
          ],
        ),
      ],
      components: {
        'table': comp('table'),
        'tr': comp('row'),
        'th': comp('cell', {
          'head': true,
          'width': '{size.w}',
          'rule': '{border.line}',
        }),
        'td': comp('cell', {'padding': '{space.1}'}),
        'plain': comp('cell', {'head': true}),
      },
    );
    await pump(tester, b, 'home');
    expect(rectOf(tester, '.0.0.0').width, 120);
    expect(rectOf(tester, '.0.1.1').left, closeTo(120, 0.5));
  });

  testWidgets('tabs show the selected panel and switch on tap', (tester) async {
    final b = app(
      [
        node(
          'tabs',
          children: [
            node(
              'panel',
              props: {'label': 'One'},
              children: [node('text', text: 'first body')],
            ),
            node(
              'panel',
              props: {'label': 'Two'},
              children: [node('text', text: 'second body')],
            ),
          ],
        ),
      ],
      components: {
        'tabs': comp('tabs', {'tab': 'tab', 'tablist': 'tablist'}),
        'tab': {
          'primitive': 'button',
          'states': {
            'selected': {'color': '{color.teal}'},
          },
        },
        'tablist': comp('stack', {'direction': 'row'}),
        'panel': comp('panel'),
      },
    );
    await pump(tester, b, 'home');
    expect(find.text('first body'), findsOneWidget);
    expect(find.text('second body'), findsNothing);
    await tester.tap(find.text('Two'));
    await tester.pumpAndSettle();
    expect(find.text('second body'), findsOneWidget);
    expect(find.text('first body'), findsNothing);
  });

  testWidgets('details open and close', (tester) async {
    final b = app(
      [
        node(
          'details',
          text: 'More',
          children: [node('text', text: 'hidden words')],
        ),
      ],
      components: {'details': comp('details')},
    );
    await pump(tester, b, 'home');
    expect(find.text('hidden words'), findsNothing);
    await tester.tap(find.text('More'));
    await tester.pumpAndSettle();
    expect(find.text('hidden words'), findsOneWidget);
  });

  testWidgets('a pre keeps its whitespace in a mono face', (tester) async {
    final b = app(
      [node('pre', text: 'a  b\nc')],
      components: {'pre': comp('pre')},
    );
    await pump(tester, b, 'home');
    expect(find.textContaining('a  b\nc', findRichText: true), findsOneWidget);
  });

  testWidgets('a chart paints the points of its series', (tester) async {
    final b = app(
      [
        node(
          'chart',
          props: {
            'kind': 'line',
            'series': 'm.series',
            'x': 'd',
            'y': 'v',
            'color': '{color.teal}',
            'height': '{size.w}',
          },
        ),
      ],
      components: {'chart': comp('chart')},
      data: {
        'm': {'get': '/m', 'fixture': 'fixtures/m.json'},
      },
      fixtures: {
        'fixtures/m.json': {
          'series': [
            {'d': 'a', 'v': 1},
            {'d': 'b', 'v': 4},
            {'d': 'c', 'v': 2},
          ],
        },
      },
    );
    await pump(tester, b, 'home');
    final painter =
        tester
                .widget<CustomPaint>(
                  find.byWidgetPredicate(
                    (w) => w is CustomPaint && w.painter is ChartPainter,
                  ),
                )
                .painter
            as ChartPainter;
    expect(painter.points, [1, 4, 2]);
    expect(painter.color, const Color(0xFF0A7F93));
    expect(rectOf(tester, '.0').height, 120);
  });

  testWidgets('a shell is a sidebar when wide and a bottom bar when narrow', (
    tester,
  ) async {
    final b = app(
      [
        node(
          'shell',
          children: [
            node(
              'nav',
              children: [
                node(
                  'navlink',
                  text: 'Home',
                  extra: {
                    'action': {'navigate': 'home'},
                  },
                ),
                node(
                  'navlink',
                  text: 'Other',
                  extra: {
                    'action': {'navigate': 'other'},
                  },
                ),
              ],
            ),
            node('text', text: 'content'),
          ],
        ),
      ],
      components: {
        'shell': comp('shell', {'navwidth': '{size.w}'}),
        'nav': comp('nav'),
        'navlink': {
          'primitive': 'link',
          'states': {
            'selected': {'color': '{color.teal}'},
          },
        },
      },
    );
    await pump(tester, b, 'home', size: const Size(1000, 700));
    expect(tester.getTopLeft(find.text('content')).dx, closeTo(120, 1));
    expect(
      tester.getTopLeft(find.text('Home')).dy,
      lessThan(tester.getTopLeft(find.text('Other')).dy),
    );
    await pump(tester, b, 'home', size: const Size(500, 700));
    expect(tester.getTopLeft(find.text('content')).dx, closeTo(0, 1));
    expect(tester.getTopLeft(find.text('Home')).dy, greaterThan(300));
    expect(
      tester.getTopLeft(find.text('Home')).dy,
      tester.getTopLeft(find.text('Other')).dy,
    );
  });

  testWidgets('dark theme tokens apply when the brightness is dark', (
    tester,
  ) async {
    final b = app([
      node('text', text: 'tone', props: {'color': '{color.ink}'}),
    ]);
    final dark = {
      for (final e in b.themes['light']!.entries) e.key: e.value,
      'color.ink': const Token('color', '#ffffff'),
    };
    final withDark = Bundle(
      name: b.name,
      breakpoints: b.breakpoints,
      page: b.page,
      themes: {...b.themes, 'dark': dark},
      components: b.components,
      screens: b.screens,
      fixtures: b.fixtures,
      assets: b.assets,
    );
    await pump(tester, withDark, 'home', brightness: Brightness.dark);
    expect(
      DefaultTextStyle.of(tester.element(find.text('tone'))).style.color,
      const Color(0xFFFFFFFF),
    );
  });

  testWidgets('a source that fails shows the error and refresh retries', (
    tester,
  ) async {
    final data = _Flaky();
    final b = app(
      [node('text', text: 'rows {{s.n}}')],
      data: {
        's': {'get': '/s', 'fixture': 'fixtures/s.json'},
      },
      fixtures: {
        'fixtures/s.json': {'n': 0},
      },
    );
    final c = await pump(tester, b, 'home', data: data);
    expect(find.textContaining('boom'), findsOneWidget);
    await c.refresh();
    await tester.pumpAndSettle();
    expect(find.text('rows 3'), findsOneWidget);
    expect(find.textContaining('boom'), findsNothing);
  });

  testWidgets('a delete action sends its method', (tester) async {
    final actions = RecordingActionHandler();
    final b = app([
      node(
        'btn',
        text: 'Remove',
        extra: {
          'action': {
            'post': {'url': '/api/x/1', 'method': 'delete'},
          },
        },
      ),
    ]);
    await pump(tester, b, 'home', actions: actions);
    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();
    expect(actions.methods, ['delete']);
    expect(actions.posts.single.$1, '/api/x/1');
  });

  testWidgets('a slot renders the host builder with its props', (tester) async {
    final b = app(
      [
        node('slot', props: {'name': 'map', 'zoom': 3}),
      ],
      components: {'slot': comp('slot')},
    );
    await pump(
      tester,
      b,
      'home',
      slots: {'map': (context, props, env) => Text('map ${props['zoom']}')},
    );
    expect(find.text('map 3'), findsOneWidget);
  });

  testWidgets('an input takes its keyboard from its type', (tester) async {
    final b = app(
      [
        node('input', props: {'name': 'mail', 'type': 'email'}),
      ],
      components: {'input': comp('input')},
    );
    await pump(tester, b, 'home');
    final field = tester.widget<TextField>(find.byType(TextField));
    expect(field.keyboardType, TextInputType.emailAddress);
    expect(field.obscureText, isFalse);
  });
}

class _Flaky implements DataSource {
  var calls = 0;

  @override
  Future<Object?> load(String screen, String name, String path) async {
    if (calls++ == 0) throw StateError('boom');
    return {'n': 3};
  }
}
