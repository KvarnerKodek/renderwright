import 'dart:convert';
import 'dart:math' as math;

import 'bundle.dart';

typedef Scope = Map<String, Object?>;

const localeKey = r'$locale';

const containers = {'stack', 'list', 'grid', 'table'};

final _name = RegExp(r'^[A-Za-z_][A-Za-z0-9_-]*$');
final _digits = RegExp(r'^[0-9]+$');

bool isPath(String s) =>
    s.isNotEmpty &&
    s.split('.').every((seg) => _name.hasMatch(seg) || _digits.hasMatch(seg));

Object? valueAt(Object? value, String path) {
  var v = value;
  for (final seg in path.split('.')) {
    if (v is Map) {
      v = v[seg];
    } else if (v is List) {
      final i = int.tryParse(seg);
      v = (i == null || i < 0 || i >= v.length) ? null : v[i];
    } else {
      return null;
    }
  }
  return v;
}

Object? lookup(Scope scope, String path) {
  final dot = path.indexOf('.');
  final root = dot < 0 ? path : path.substring(0, dot);
  if (!scope.containsKey(root)) return null;
  return dot < 0 ? scope[root] : valueAt(scope[root], path.substring(dot + 1));
}

bool truthy(Object? v) {
  if (v == null || v == false) return false;
  if (v is String) return v.isNotEmpty;
  if (v is num) return v != 0;
  if (v is List) return v.isNotEmpty;
  if (v is Map) return v.isNotEmpty;
  return true;
}

String numberText(num n) {
  final d = n.toDouble();
  if (d == d.truncateToDouble() && d.abs() < 1e15) return d.toInt().toString();
  return d.toString();
}

String text(Object? v) {
  if (v is String) return v;
  if (v is bool) return v.toString();
  if (v is num) return numberText(v);
  return '';
}

num? asNumber(Object? v) {
  if (v is num) return v;
  if (v is String) return num.tryParse(v.trim());
  return null;
}

const _commaDecimal = {
  'hr',
  'sr',
  'bs',
  'sl',
  'de',
  'fr',
  'it',
  'es',
  'pt',
  'nl',
};

(String, String) _separators(Scope scope) {
  final locale = text(scope[localeKey]);
  final comma = _commaDecimal.contains(locale.split(RegExp('[-_]')).first);
  String pick(String key, String fallback) {
    final v = lookup(scope, 't.format.$key');
    return v is String ? v : fallback;
  }

  return (
    pick('thousands', comma ? '\u202f' : ','),
    pick('decimal', comma ? ',' : '.'),
  );
}

String _group(num n, int? decimals, (String, String) seps) {
  final (thousands, point) = seps;
  final places = decimals ?? 2;
  final scale = math.pow(10, places).toDouble();
  final rounded = (n.abs() * scale).round() / scale;
  final digits = rounded.truncate().toString();
  final out = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) out.write(thousands);
    out.write(digits[i]);
  }
  var frac = places == 0
      ? ''
      : (rounded - rounded.truncate()).toStringAsFixed(places).substring(2);
  if (decimals == null) frac = frac.replaceAll(RegExp(r'0+$'), '');
  if (frac.isNotEmpty)
    out
      ..write(point)
      ..write(frac);
  return (n < 0 && rounded > 0 ? '-' : '') + out.toString();
}

final _iso = RegExp(r'^\d{4}-\d{2}-\d{2}');

Object? _apply(String filter, Object? value, (String, String) seps) {
  final colon = filter.indexOf(':');
  final name = (colon < 0 ? filter : filter.substring(0, colon)).trim();
  final arg = colon < 0 ? null : filter.substring(colon + 1).trim();
  switch (name) {
    case 'date':
      final s = text(value);
      return _iso.hasMatch(s) ? s.substring(0, 10) : s;
    case 'number':
      final n = asNumber(value);
      return n == null ? text(value) : _group(n, null, seps);
    case 'fixed':
      final n = asNumber(value);
      final places = int.tryParse(arg ?? '');
      return n == null || places == null
          ? text(value)
          : _group(n, places, seps);
    case 'default':
      return truthy(value) ? value : (arg ?? '');
  }
  return value;
}

(String, List<String>) parts(String expr) {
  final it = expr.split('|');
  return (it.first.trim(), [for (final f in it.skip(1)) f.trim()]);
}

String interpolate(String template, Scope scope) {
  final out = StringBuffer();
  var rest = template;
  final seps = _separators(scope);
  while (true) {
    final start = rest.indexOf('{{');
    if (start < 0) break;
    out.write(rest.substring(0, start));
    final after = rest.substring(start + 2);
    final end = after.indexOf('}}');
    if (end < 0) {
      out.write(rest.substring(start));
      return out.toString();
    }
    final (path, filters) = parts(after.substring(0, end));
    Object? value = lookup(scope, path);
    for (final f in filters) {
      value = _apply(f, value, seps);
    }
    out.write(text(value));
    rest = after.substring(end + 2);
  }
  out.write(rest);
  return out.toString();
}

bool hasTemplate(String s) => s.contains('{{');

const _operators = [' == ', ' != ', ' > ', ' < '];

(String, (String, String)?) condition(String expr) {
  for (final op in _operators) {
    final at = expr.indexOf(op);
    if (at >= 0) {
      return (
        expr.substring(0, at).trim(),
        (op.trim(), expr.substring(at + op.length).trim()),
      );
    }
  }
  return (expr.trim(), null);
}

Object? _literal(String rhs) {
  final quoted =
      rhs.length >= 2 &&
      ((rhs.startsWith('"') && rhs.endsWith('"')) ||
          (rhs.startsWith("'") && rhs.endsWith("'")));
  if (quoted) return rhs.substring(1, rhs.length - 1);
  if (rhs == 'true') return true;
  if (rhs == 'false') return false;
  if (rhs == 'null') return null;
  return num.tryParse(rhs) ?? rhs;
}

bool _equal(Object? v, Object? rhs) {
  if (rhs == null) return v == null;
  if (v == null) return false;
  if (v is num && rhs is num) return v == rhs;
  if (v is bool && rhs is bool) return v == rhs;
  return text(v) == text(rhs);
}

bool evalWhen(String expr, Scope scope) {
  final (path, op) = condition(expr);
  final v = lookup(scope, path);
  if (op == null) return truthy(v);
  final rhs = _literal(op.$2);
  switch (op.$1) {
    case '==':
      return _equal(v, rhs);
    case '!=':
      return !_equal(v, rhs);
    case '>':
      final a = asNumber(v);
      final b = asNumber(rhs);
      return a != null && b != null && a > b;
  }
  final a = asNumber(v);
  final b = asNumber(rhs);
  return a != null && b != null && a < b;
}

Object? _interpolateValue(Object? v, Scope scope) {
  if (v is String && hasTemplate(v)) return interpolate(v, scope);
  if (v is List) return [for (final e in v) _interpolateValue(e, scope)];
  if (v is Map)
    return v.map((k, e) => MapEntry(k as String, _interpolateValue(e, scope)));
  return v;
}

Json _props(Json props, Scope scope) => props.map(
  (k, v) =>
      MapEntry(k, v is String && hasTemplate(v) ? interpolate(v, scope) : v),
);

Action interpolateAction(Action a, Scope scope) => Action(
  navigate: a.navigate == null ? null : interpolate(a.navigate!, scope),
  params: _props(a.params, scope),
  open: a.open == null ? null : interpolate(a.open!, scope),
  post: a.post == null
      ? null
      : Post(
          interpolate(a.post!.url, scope),
          _interpolateValue(a.post!.body, scope),
          a.post!.method,
        ),
  then: _interpolateValue(a.then, scope),
  refresh: a.refresh,
  back: a.back,
  set: _props(a.set, scope),
);

Scope fixtureScope(Bundle bundle, Screen screen) {
  final locale = bundle.activeLocale;
  return {
    for (final e in screen.data.entries)
      e.key: e.value.fixture == null ? null : bundle.fixtures[e.value.fixture],
    if (locale != null) localeKey: locale,
    if (locale != null) 't': bundle.strings[locale],
  };
}

String primitiveOf(Bundle b, Node n) =>
    b.components[n.component]?.primitive ?? n.component;

List<Node> childrenOf(Bundle b, Node n) => n.children.isEmpty
    ? (b.components[n.component]?.children ?? const [])
    : n.children;

Json mergedProps(Bundle b, Node n) {
  final c = b.components[n.component];
  final props = <String, Object?>{};
  if (c != null) {
    props.addAll(c.props);
    final v = n.variant;
    final s = n.state;
    if (v != null && c.variants[v] != null) props.addAll(c.variants[v]!);
    if (s != null && c.states[s] != null) props.addAll(c.states[s]!);
    if (v != null && s != null && c.variantStates[v]?[s] != null) {
      props.addAll(c.variantStates[v]![s]!);
    }
  }
  props.addAll(n.props);
  return props;
}

List<Node> expand(Bundle bundle, String screen, List<Node> nodes, Scope scope) {
  final out = <Node>[];
  _expandInto(bundle, screen, nodes, scope, out);
  return out;
}

List<(String, Object?)> _items(String path, Node node, Scope scope) {
  final name = node.as ?? 'item';
  final v = lookup(scope, path);
  return v is List ? [for (final e in v) (name, e)] : const [];
}

Scope _withItem(Scope scope, (String, Object?) item, int index) => {
  ...scope,
  item.$1: item.$2,
  'index': index,
};

void _expandInto(
  Bundle b,
  String screen,
  List<Node> nodes,
  Scope scope,
  List<Node> out,
) {
  for (final node in nodes) {
    final each = node.each;
    if (each != null && !containers.contains(primitiveOf(b, node))) {
      var i = 0;
      for (final item in _items(each, node, scope)) {
        _one(b, screen, node, _withItem(scope, item, i++), true, out);
      }
    } else {
      _one(b, screen, node, scope, false, out);
    }
  }
}

void _one(
  Bundle b,
  String screen,
  Node node,
  Scope scope,
  bool repeated,
  List<Node> out,
) {
  if (node.when != null && !evalWhen(node.when!, scope)) return;
  final children = <Node>[];
  var template = childrenOf(b, node);
  if (node.children.any((n) => n.props.containsKey('fill'))) {
    final fills = {
      for (final child in node.children) child.props['fill']: child,
    };
    template = [
      for (final child in b.components[node.component]?.children ?? <Node>[])
        fills[child.props['slot']] ?? child,
    ];
  }
  if (node.each != null && !repeated) {
    var i = 0;
    for (final item in _items(node.each!, node, scope)) {
      _expandInto(b, screen, template, _withItem(scope, item, i++), children);
    }
  } else {
    _expandInto(b, screen, template, scope, children);
  }
  final action = node.action == null
      ? null
      : interpolateAction(node.action!, scope);
  final component = b.components[node.component];
  final selected =
      action?.navigate == screen &&
      node.state == null &&
      (component?.states.containsKey('selected') ?? false);
  final props = _props(node.props, scope);
  if (primitiveOf(b, node) == 'chart') {
    final merged = mergedProps(b, node);
    props['points'] = jsonEncode(
      chartPoints(
        scope,
        merged['series'] as String?,
        merged['x'] as String?,
        merged['y'] as String?,
      ),
    );
  }
  out.add(
    Node(
      component: node.component,
      id: node.id == null ? null : interpolate(node.id!, scope),
      action: action,
      variant: node.variant,
      state: selected ? 'selected' : node.state,
      text: node.text == null ? null : interpolate(node.text!, scope),
      props: props,
      children: children,
    ),
  );
}

List<List<Object?>> chartPoints(
  Scope scope,
  String? series,
  String? x,
  String? y,
) {
  final points = series == null ? null : lookup(scope, series);
  if (points is! List) return const [];
  final out = <List<Object?>>[];
  for (var i = 0; i < points.length; i++) {
    final p = points[i];
    final yv = asNumber(y == null ? p : (valueAt(p, y) ?? p));
    if (yv == null) continue;
    final xv = x == null ? null : valueAt(p, x);
    out.add([xv == null ? i.toString() : text(xv), yv]);
  }
  return out;
}
