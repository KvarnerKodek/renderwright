import 'package:flutter/painting.dart';

import 'bundle.dart';

String? tokenPath(Object? v) {
  if (v is! String ||
      !v.startsWith('{') ||
      !v.endsWith('}') ||
      v.startsWith('{{')) {
    return null;
  }
  return v.substring(1, v.length - 1);
}

const _generic = {
  'serif',
  'sans-serif',
  'monospace',
  'cursive',
  'fantasy',
  'system-ui',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  '-apple-system',
  'BlinkMacSystemFont',
};

const _weights = {
  'thin': 100,
  'hairline': 100,
  'extra-light': 200,
  'ultra-light': 200,
  'light': 300,
  'normal': 400,
  'regular': 400,
  'book': 400,
  'medium': 500,
  'semi-bold': 600,
  'demi-bold': 600,
  'bold': 700,
  'extra-bold': 800,
  'ultra-bold': 800,
  'black': 900,
  'heavy': 900,
  'extra-black': 950,
  'ultra-black': 950,
};

class Tokens {
  const Tokens(this.map);
  final Map<String, Token> map;

  Token? of(Object? ref) {
    final path = tokenPath(ref);
    return path == null ? null : map[path];
  }

  Color? color(Object? ref) => _color(of(ref)?.value);

  double? px(Object? ref) => _dimension(of(ref)?.value);

  double? number(Object? ref) {
    final v = of(ref)?.value;
    return v is num ? v.toDouble() : null;
  }

  TextStyle? typography(Object? ref) {
    final token = of(ref);
    final v = token?.value;
    if (token == null || token.type != 'typography' || v is! Map) return null;
    final families = _families(v['fontFamily']);
    final weight = _weight(v['fontWeight']);
    final spacing = v['letterSpacing'] == null
        ? null
        : _dimension(v['letterSpacing']);
    return TextStyle(
      fontFamily: families.isEmpty ? null : families.first,
      fontFamilyFallback: families.length > 1 ? families.sublist(1) : null,
      fontSize: _dimension(v['fontSize']),
      fontWeight: FontWeight.values[((weight / 100).round().clamp(1, 9)) - 1],
      fontVariations: [FontVariation('wght', weight.toDouble().clamp(1, 1000))],
      height: (v['lineHeight'] as num?)?.toDouble(),
      leadingDistribution: TextLeadingDistribution.even,
      letterSpacing: spacing,
    );
  }

  BorderSide? border(Object? ref) {
    final token = of(ref);
    final v = token?.value;
    if (token == null || token.type != 'border' || v is! Map) return null;
    final color = _color(v['color']);
    final width = _dimension(v['width']);
    if (color == null || width == null) return null;
    final dashed = v['style'] == 'none';
    return dashed ? BorderSide.none : BorderSide(color: color, width: width);
  }

  List<BoxShadow>? shadow(Object? ref) {
    final v = of(ref)?.value;
    final layers = v is List ? v : (v is Map ? [v] : null);
    if (layers == null) return null;
    return [
      for (final l in layers.whereType<Map>())
        BoxShadow(
          color: _color(l['color']) ?? const Color(0x33000000),
          offset: Offset(
            _dimension(l['offsetX']) ?? 0,
            _dimension(l['offsetY']) ?? 0,
          ),
          blurRadius: _dimension(l['blur']) ?? 0,
          spreadRadius: _dimension(l['spread']) ?? 0,
        ),
    ];
  }

  Gradient? gradient(Object? ref) {
    final token = of(ref);
    final v = token?.value;
    if (token == null || token.type != 'gradient' || v is! List) return null;
    final stops = v.whereType<Map>().toList();
    return LinearGradient(
      begin: Alignment.topCenter,
      end: Alignment.bottomCenter,
      colors: [
        for (final s in stops) _color(s['color']) ?? const Color(0x00000000),
      ],
      stops: [for (final s in stops) (s['position'] as num).toDouble()],
    );
  }

  String? cssValue(String path) {
    final t = map[path];
    if (t == null) return null;
    final v = t.value;
    switch (t.type) {
      case 'color':
        return v is String ? v : null;
      case 'dimension':
        final d = _dimension(v);
        return d == null ? null : '${d}px';
      case 'number':
        return '$v';
    }
    return null;
  }
}

Color? _color(Object? v) {
  if (v is! String) return null;
  if (v == 'transparent') return const Color(0x00000000);
  if (v == 'white') return const Color(0xFFFFFFFF);
  if (v == 'black') return const Color(0xFF000000);
  if (!v.startsWith('#')) return null;
  var hex = v.substring(1);
  if (hex.length == 3 || hex.length == 4) {
    hex = hex.split('').map((c) => '$c$c').join();
  }
  if (hex.length == 6) hex = '${hex}ff';
  if (hex.length != 8) return null;
  final n = int.tryParse(hex, radix: 16);
  if (n == null) return null;
  final alpha = n & 0xff;
  return Color((alpha << 24) | (n >> 8));
}

double? _dimension(Object? v) {
  if (v is! Map) return null;
  final value = v['value'];
  if (value is! num) return null;
  return switch (v['unit']) {
    'px' => value.toDouble(),
    'rem' => value * 16.0,
    _ => null,
  };
}

List<String> _families(Object? v) {
  final names = v is List
      ? v.whereType<String>()
      : (v is String ? [v] : const <String>[]);
  return [
    for (final n in names)
      if (!_generic.contains(n)) n,
  ];
}

int _weight(Object? v) {
  if (v is num) return v.toInt();
  return _weights[v] ?? 400;
}
