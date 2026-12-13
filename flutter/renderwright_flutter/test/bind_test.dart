import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/src/bind.dart';
import 'package:renderwright_flutter/src/bundle.dart';

import 'support.dart';

Scope scope() => {
  'goals': {
    'records': [
      {'id': 1, 'title': 'A', 'status': 'done', 'n': 1234567.5},
      {'id': 2, 'title': null, 'status': 'open', 'n': 3},
    ],
  },
};

void main() {
  test('named slot overrides preserve siblings', () {
    final bundle = Bundle(
      name: 'slots',
      page: null,
      breakpoints: {},
      themes: {},
      screens: {},
      fixtures: {},
      assets: {},
      components: const {
        'card': Component(
          primitive: 'card',
          children: [
            Node(component: 'text', text: 'North', props: {'slot': 'label'}),
            Node(component: 'text', text: '12 kn'),
          ],
        ),
      },
    );
    final result = expand(bundle, 'home', const [
      Node(
        component: 'card',
        children: [
          Node(component: 'text', text: 'West', props: {'fill': 'label'}),
        ],
      ),
    ], {});
    expect(result.single.children.map((n) => n.text), ['West', '12 kn']);
  });

  test('paths resolve names and indexes', () {
    final s = scope();
    expect(text(lookup(s, 'goals.records.0.title')), 'A');
    expect(lookup(s, 'goals.records.9.title'), isNull);
    expect(isPath('goals.records.0.title'), isTrue);
    expect(isPath('goals..x'), isFalse);
    expect(isPath('a b'), isFalse);
  });

  test('interpolation applies filters in order', () {
    final s = scope();
    expect(interpolate('{{goals.records.0.n | number}}', s), '1,234,567.5');
    expect(
      interpolate('{{goals.records.1.title | default:Untitled}}', s),
      'Untitled',
    );
    expect(interpolate('x {{nope}} y', s), 'x  y');
    expect(
      interpolate('{{t | date}}', {'t': '2026-09-01T18:00:00Z'}),
      '2026-09-01',
    );
    expect(interpolate('{{n | number}}', {'n': 1420}), '1,420');
    expect(interpolate('{{n | number}}', {'n': -1234.5}), '-1,234.5');
  });

  test('when compares text, numbers and truth', () {
    final s = scope();
    expect(evalWhen('goals.records.0.status == done', s), isTrue);
    expect(evalWhen('goals.records.0.status != open', s), isTrue);
    expect(evalWhen('goals.records.0.n > 10', s), isTrue);
    expect(evalWhen('goals.records.1.n > 10', s), isFalse);
    expect(evalWhen('goals.records.1.n < 10', s), isTrue);
    expect(evalWhen('goals.records', s), isTrue);
    expect(evalWhen('goals.records.1.title', s), isFalse);
    expect(evalWhen('goals.records.1.title == null', s), isTrue);
  });

  Bundle small() => inline({
    'components': {
      'row': comp('stack'),
      'label': {
        'primitive': 'text',
        'states': {'selected': <String, Object?>{}},
      },
    },
  });

  test('each repeats a leaf node and the children of a container', () {
    final b = small();
    final leaf = Node.fromJson(
      node(
        'label',
        text: '{{index}} {{item.id}}',
        extra: {'each': 'goals.records', 'when': 'item.status != done'},
      ),
    );
    var out = expand(b, 'home', [leaf], scope());
    expect(out, hasLength(1));
    expect(out[0].text, '1 2');
    final container = Node.fromJson(
      node(
        'row',
        text: '',
        extra: {
          'each': 'goals.records',
          'children': [node('label', text: '{{item.id}}')],
        },
      ),
    );
    out = expand(b, 'home', [container], scope());
    expect(out, hasLength(1));
    expect(out[0].children, hasLength(2));
    expect(out[0].children[1].text, '2');
  });

  test('navigating to the current screen selects the node', () {
    final here = Node.fromJson(
      node(
        'label',
        text: 'Home',
        extra: {
          'action': {'navigate': 'home'},
        },
      ),
    );
    final out = expand(small(), 'home', [here], {});
    expect(out[0].state, 'selected');
  });

  test('a chart node carries its points', () {
    final b = inline({
      'components': {
        'chart': comp('chart', {'series': 'm.series', 'x': 'd', 'y': 'v'}),
      },
    });
    final n = Node.fromJson(node('chart'));
    final out = expand(
      b,
      'home',
      [n],
      {
        'm': {
          'series': [
            {'d': 'a', 'v': 1},
            {'d': 'b', 'v': 'x'},
            {'d': 'c', 'v': 3},
          ],
        },
      },
    );
    expect(out[0].props['points'], '[["a",1],["c",3]]');
  });
}
