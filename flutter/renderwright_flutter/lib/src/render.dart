import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'bind.dart';
import 'bundle.dart';
import 'controller.dart';
import 'grid.dart';
import 'style.dart';
import 'tokens.dart';

const shellBreakpoint = 900.0;

const _boxes = {'stack', 'card', 'list', 'panel', 'grid'};

const _shrinks = {
  'text',
  'heading',
  'stack',
  'card',
  'pre',
  'link',
  'list',
  'item',
  'grid',
  'details',
  'tabs',
  'panel',
};

const _inline = {'inline', 'strong', 'code', 'sub', 'link'};

typedef SlotBuilder = Widget Function(
  BuildContext context,
  Json props,
  Env env,
);

class Env {
  const Env(this.bundle, this.tokens, this.controller, [this.slots = const {}]);
  final Bundle bundle;
  final Tokens tokens;
  final RenderwrightController? controller;
  final Map<String, SlotBuilder> slots;
}

String _s(Object? v) => v is String ? v : (v == null ? '' : v.toString());

Widget renderNodes(Env e, List<Node> nodes, String path) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  mainAxisSize: MainAxisSize.min,
  children: _kids(e, nodes, path),
);

Widget renderNode(Env e, Node node, String path) {
  final p = mergedProps(e.bundle, node);
  final at = e.bundle.components[node.component]?.at;
  if (at == null || at.isEmpty) return _render(e, node, p, path);
  return LayoutBuilder(
    builder: (context, box) {
      final viewport = MediaQuery.maybeSizeOf(context)?.width ?? box.maxWidth;
      final layers = at.entries.toList()
        ..sort((a, b) => _limit(b.key).compareTo(_limit(a.key)));
      final responsive = {...p};
      for (final layer in layers) {
        final width = layer.key.startsWith('container:')
            ? box.maxWidth
            : viewport;
        if (width <= _limit(layer.key)) responsive.addAll(layer.value);
      }
      return _render(e, node, responsive..addAll(node.props), path);
    },
  );
}

int _limit(String key) => int.tryParse(key.split(':').last) ?? -1;

Widget _render(Env e, Node node, Json p, String path) {
  final prim = primitiveOf(e.bundle, node);
  final t = e.tokens;
  final Widget body = switch (prim) {
    'stack' ||
    'card' ||
    'panel' ||
    'tablist' ||
    'row' ||
    'cell' => _flex(e, node, p, path, Axis.vertical),
    'nav' => _flex(e, node, p, path, Axis.horizontal),
    'grid' => _grid(e, node, p, path),
    'text' ||
    'heading' ||
    'inline' ||
    'strong' ||
    'code' ||
    'sub' ||
    'pre' ||
    'link' => _text(e, node, p, path, prim),
    'button' || 'badge' => Center(
      widthFactor: 1,
      heightFactor: 1,
      child: _text(e, node, p, path, 'text'),
    ),
    'input' => _Input(env: e, node: node, props: p),
    'media' => _media(e, node, p, path),
    'figure' => _figure(e, p),
    'table' => _table(e, node, p, path),
    'list' => _list(e, node, p, path),
    'item' => _item(e, node, p, path),
    'tabs' => _Tabs(env: e, node: node, props: p, path: path),
    'details' => _Details(env: e, node: node, props: p, path: path),
    'shell' => _shell(e, node, p, path),
    'chart' => _chart(e, p),
    'slot' => _Slot(env: e, props: p),
    _ => _flex(e, node, p, path, Axis.vertical),
  };
  Widget out = decorate(t, p, body);
  final clickable =
      node.action != null ||
      (p['href'] != null && (prim == 'button' || prim == 'link'));
  if (clickable && node.state != 'disabled' && node.state != 'loading') {
    out = _action(e, node, p, out);
  }
  final style = textStyle(t, p);
  if (style != null) out = DefaultTextStyle.merge(style: style, child: out);
  return KeyedSubtree(key: ValueKey('rw:$path'), child: out);
}

Widget _placed(Env e, Node node, Widget child) {
  final p = mergedProps(e.bundle, node);
  if (primitiveOf(e.bundle, node) == 'item') {
    return Padding(padding: const EdgeInsets.only(left: 17), child: child);
  }
  if (p['width'] == null && p['maxwidth'] == null) return child;
  return Align(
    alignment: p['center'] == 'inline'
        ? Alignment.topCenter
        : Alignment.topLeft,
    child: child,
  );
}

List<Widget> _kids(Env e, List<Node> nodes, String path) => [
  for (var i = 0; i < nodes.length; i++)
    _placed(e, nodes[i], renderNode(e, nodes[i], '$path.$i')),
];

List<Widget> _flexItems(
  Env e,
  List<Node> nodes,
  String path,
  Axis axis,
  bool wrap,
) {
  final t = e.tokens;
  final out = <Widget>[];
  for (var i = 0; i < nodes.length; i++) {
    final child = _placed(e, nodes[i], renderNode(e, nodes[i], '$path.$i'));
    final cp = mergedProps(e.bundle, nodes[i]);
    if (!wrap && axis == Axis.horizontal && cp['basis'] != null) {
      out.add(Expanded(child: child));
    } else if (!wrap && axis == Axis.horizontal && cp['fixed'] != null) {
      final w = t.px(cp['fixed']);
      out.add(
        Flexible(
          child: SizedBox(width: w, child: child),
        ),
      );
    } else if (!wrap &&
        axis == Axis.horizontal &&
        _shrinks.contains(primitiveOf(e.bundle, nodes[i]))) {
      out.add(
        Flexible(
          child: _boxes.contains(primitiveOf(e.bundle, nodes[i]))
              ? IntrinsicWidth(child: child)
              : child,
        ),
      );
    } else if (wrap &&
        axis == Axis.horizontal &&
        _boxes.contains(primitiveOf(e.bundle, nodes[i]))) {
      out.add(IntrinsicWidth(child: child));
    } else {
      out.add(child);
    }
  }
  return out;
}

Widget _flex(
  Env e,
  Node node,
  Json p,
  String path,
  Axis fallback, {
  Axis? force,
}) {
  final t = e.tokens;
  final kids = childrenOf(e.bundle, node);
  final axis =
      force ??
      (p['direction'] == 'row'
          ? Axis.horizontal
          : (p['direction'] == 'column' ? Axis.vertical : fallback));
  final gap = t.px(p['gap']) ?? 0;
  final items = _flexItems(e, kids, path, axis, p['wrap'] == 'wrap');
  Widget inner;
  if (p['wrap'] == 'wrap') {
    final wrapped = Wrap(
      direction: axis,
      spacing: gap,
      runSpacing: gap,
      alignment: wrapAlign(p['justify']),
      crossAxisAlignment: wrapCross(p['align']),
      children: [if (node.text != null) Text(node.text!), ...items],
    );
    inner = WrapIntrinsics(
      extra: gap * math.max(0, items.length - 1),
      child: wrapped,
    );
  } else {
    final cross = crossAlign(p['align'], fallback: CrossAxisAlignment.stretch);
    final children = [
      if (node.text != null) _plain(e, node.text!, p),
      ...items,
    ];
    inner = axis == Axis.vertical
        ? Column(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: mainAlign(p['justify']),
            crossAxisAlignment: cross,
            textBaseline: TextBaseline.alphabetic,
            spacing: gap,
            children: children,
          )
        : Row(
            mainAxisAlignment: mainAlign(p['justify']),
            crossAxisAlignment: cross,
            textBaseline: TextBaseline.alphabetic,
            spacing: gap,
            children: children,
          );
    if (axis == Axis.horizontal && cross == CrossAxisAlignment.stretch) {
      inner = IntrinsicHeight(child: inner);
    }
  }
  return inner;
}

Widget _plain(Env e, String text, Json p) => Text(
  p['case'] == 'uppercase'
      ? text.toUpperCase()
      : (p['case'] == 'lowercase' ? text.toLowerCase() : text),
  textAlign: textAlign(p['textalign']),
);

Widget _grid(Env e, Node node, Json p, String path) {
  final t = e.tokens;
  final kids = childrenOf(e.bundle, node);
  return GridLayout(
    columns: p['columns'] is num ? (p['columns'] as num).toInt() : null,
    track: t.px(p['track']),
    gap: t.px(p['gap']) ?? 0,
    spans: [
      for (final k in kids)
        ((mergedProps(e.bundle, k)['span'] as num?) ?? 1).toInt(),
    ],
    stretch:
        p['align'] != 'start' && p['align'] != 'center' && p['align'] != 'end',
    children: _kids(e, kids, path),
  );
}

List<InlineSpan> _spans(Env e, List<Node> nodes) {
  final spans = <InlineSpan>[];
  for (final n in nodes) {
    final prim = primitiveOf(e.bundle, n);
    final p = mergedProps(e.bundle, n);
    final style = switch (prim) {
      'strong' => const TextStyle(
        fontWeight: FontWeight.w700,
        fontVariations: [FontVariation('wght', 700)],
      ),
      'code' => const TextStyle(fontFamily: 'JetBrains Mono'),
      'sub' => const TextStyle(fontSize: 11),
      'link' =>
        p['href'] != null
            ? const TextStyle(decoration: TextDecoration.underline)
            : null,
      _ => null,
    };
    spans.add(
      TextSpan(
        text: n.text,
        style: style,
        children: _spans(e, childrenOf(e.bundle, n)),
      ),
    );
  }
  return spans;
}

Widget _text(Env e, Node node, Json p, String path, String prim) {
  final kids = childrenOf(e.bundle, node);
  var content = node.text ?? '';
  if (p['case'] == 'uppercase') content = content.toUpperCase();
  if (p['case'] == 'lowercase') content = content.toLowerCase();
  final nowrap = p['whitespace'] == 'nowrap';
  final style = prim == 'pre'
      ? const TextStyle(fontFamily: 'JetBrains Mono')
      : (prim == 'link' && p['href'] != null
            ? const TextStyle(decoration: TextDecoration.underline)
            : null);
  if (kids.isEmpty ||
      kids.every((k) => _inline.contains(primitiveOf(e.bundle, k)))) {
    return Text.rich(
      TextSpan(text: content, style: style, children: _spans(e, kids)),
      textAlign: textAlign(p['textalign']),
      softWrap: !nowrap,
    );
  }
  return Wrap(
    crossAxisAlignment: WrapCrossAlignment.center,
    children: [
      Text(content, style: style),
      ..._kids(e, kids, path),
    ],
  );
}

Widget _action(Env e, Node node, Json p, Widget child) {
  final action = node.action;
  final href = p['href'] as String?;
  final c = e.controller;
  if (c == null) return child;
  final disabled = node.state == 'disabled';
  return MouseRegion(
    cursor: disabled ? MouseCursor.defer : SystemMouseCursors.click,
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: disabled
          ? null
          : () {
              if (action != null) {
                c.run(action);
              } else if (href != null) {
                c.actions.open(href);
              }
            },
      child: child,
    ),
  );
}

class _Input extends StatefulWidget {
  const _Input({required this.env, required this.node, required this.props});
  final Env env;
  final Node node;
  final Json props;

  @override
  State<_Input> createState() => _InputState();
}

class _InputState extends State<_Input> {
  late final TextEditingController text;

  @override
  void initState() {
    super.initState();
    final name = widget.props['name'] as String?;
    final initial = name == null ? null : widget.env.controller?.form[name];
    text = TextEditingController(text: _s(initial ?? widget.node.text));
  }

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.props;
    final name = p['name'] as String?;
    return Semantics(
      label: p['label'] as String?,
      child: TextField(
        enabled:
            widget.node.state != 'disabled' && widget.node.state != 'loading',
        controller: text,
        obscureText: p['type'] == 'password',
        keyboardType: switch (p['type']) {
          'email' => TextInputType.emailAddress,
          'number' => TextInputType.number,
          'tel' => TextInputType.phone,
          'url' => TextInputType.url,
          _ => TextInputType.text,
        },
        autocorrect: p['type'] != 'password' && p['type'] != 'email',
        onChanged: name == null
            ? null
            : (v) => widget.env.controller?.setForm(name, v),
        style: DefaultTextStyle.of(context).style,
        decoration: InputDecoration(
          isDense: true,
          border: InputBorder.none,
          hintText: p['placeholder'] as String?,
        ),
      ),
    );
  }
}

Widget _media(Env e, Node node, Json p, String path) {
  final src = _s(p['src']);
  final asset = e.bundle.assets[src];
  final radius = e.tokens.px(p['radius']);
  Widget image = asset != null
      ? Image.memory(
          asset.bytes,
          fit: BoxFit.fitWidth,
          width: double.infinity,
          semanticLabel: _s(p['alt']),
        )
      : (src.startsWith('http')
            ? Image.network(src, fit: BoxFit.fitWidth, width: double.infinity)
            : const SizedBox.shrink());
  final kids = childrenOf(e.bundle, node);
  if (kids.isNotEmpty) {
    final scrim = e.tokens.color(p['scrim']) ?? const Color(0x00000000);
    image = Stack(
      children: [
        image,
        Positioned.fill(
          child: Container(
            color: scrim,
            alignment: Alignment.bottomCenter,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: _kids(e, kids, path),
            ),
          ),
        ),
      ],
    );
  }
  if (radius != null) {
    image = ClipRRect(
      borderRadius: BorderRadius.circular(radius),
      child: image,
    );
  }
  return image;
}

final _cssVar = RegExp(r'var\(--rw-([^)]*)\)');
final _viewBox = RegExp(r'viewBox="([\d.\s-]+)"');

String themedSvg(Tokens t, String svg) => svg.replaceAllMapped(_cssVar, (m) {
  final path = m.group(1)!.replaceAll(r'\.', '.');
  return t.cssValue(path) ?? 'none';
});

Widget _figure(Env e, Json p) {
  final asset = e.bundle.assets[_s(p['src'])];
  if (asset == null) return const SizedBox.shrink();
  final svg = themedSvg(e.tokens, utf8.decode(asset.bytes));
  final box = _viewBox
      .firstMatch(svg)
      ?.group(1)
      ?.trim()
      .split(RegExp(r'\s+'))
      .map(double.parse)
      .toList();
  final ratio = box == null || box.length < 4 || box[2] == 0
      ? 1.0
      : box[3] / box[2];
  return LayoutBuilder(
    builder: (context, c) {
      final w = c.maxWidth.isFinite ? c.maxWidth : 400.0;
      return SvgPicture.string(svg, width: w, height: w * ratio);
    },
  );
}

Widget _table(Env e, Node node, Json p, String path) {
  final t = e.tokens;
  final rows = childrenOf(e.bundle, node);
  final widths = <int, TableColumnWidth>{};
  var columns = 0;
  for (final r in rows) {
    columns = math.max(columns, childrenOf(e.bundle, r).length);
  }
  for (var i = 0; i < columns; i++) {
    TableColumnWidth w = const IntrinsicColumnWidth(flex: 1);
    for (final r in rows) {
      final cells = childrenOf(e.bundle, r);
      if (i < cells.length) {
        final fixed = t.px(mergedProps(e.bundle, cells[i])['width']);
        if (fixed != null) {
          w = FixedColumnWidth(fixed);
          break;
        }
      }
    }
    widths[i] = w;
  }
  final tableRows = <TableRow>[];
  for (var ri = 0; ri < rows.length; ri++) {
    final cells = childrenOf(e.bundle, rows[ri]);
    tableRows.add(
      TableRow(
        children: [
          for (var ci = 0; ci < columns; ci++)
            if (ci < cells.length)
              _cell(e, cells[ci], '$path.$ri.$ci')
            else
              const SizedBox.shrink(),
        ],
      ),
    );
  }
  return Table(
    columnWidths: widths,
    defaultVerticalAlignment: TableCellVerticalAlignment.top,
    children: tableRows,
  );
}

Widget _cell(Env e, Node node, String path) {
  final p = mergedProps(e.bundle, node);
  final align = p['textalign'];
  Widget inner = _text(e, node, p, path, 'text');
  if (childrenOf(e.bundle, node).isNotEmpty && node.text == null) {
    inner = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: _kids(e, childrenOf(e.bundle, node), path),
    );
  }
  if (align == 'end' || align == 'center') {
    inner = Align(
      alignment: align == 'end' ? Alignment.topRight : Alignment.topCenter,
      child: inner,
    );
  }
  Widget out = decorate(e.tokens, {...p}..remove('width'), inner);
  final style = textStyle(e.tokens, p);
  if (style != null) out = DefaultTextStyle.merge(style: style, child: out);
  return KeyedSubtree(key: ValueKey('rw:$path'), child: out);
}

Widget _list(Env e, Node node, Json p, String path) {
  final t = e.tokens;
  final kids = childrenOf(e.bundle, node);
  final gap = t.px(p['gap']) ?? 0;
  final columns = p['columns'] is num ? (p['columns'] as num).toInt() : 1;
  Widget body;
  if (columns > 1) {
    final rows = <Widget>[];
    for (var i = 0; i < kids.length; i += columns) {
      rows.add(
        IntrinsicHeight(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: gap,
            children: [
              for (var j = i; j < i + columns; j++)
                Expanded(
                  child: j < kids.length
                      ? renderNode(e, kids[j], '$path.$j')
                      : const SizedBox.shrink(),
                ),
            ],
          ),
        ),
      );
    }
    body = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: gap,
      children: rows,
    );
  } else {
    body = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: gap,
      children: _kids(e, kids, path),
    );
  }
  return body;
}

Widget _item(Env e, Node node, Json p, String path) => Stack(
  clipBehavior: Clip.none,
  children: [
    _text(e, node, p, path, 'text'),
    const Positioned(left: -13, top: 0, child: Text('•')),
  ],
);

Widget _shell(Env e, Node node, Json p, String path) {
  final t = e.tokens;
  final kids = childrenOf(e.bundle, node);
  final navIndex = kids.indexWhere((k) => primitiveOf(e.bundle, k) == 'nav');
  final navWidth = t.px(p['navwidth']);
  final main = <Widget>[
    for (var i = 0; i < kids.length; i++)
      if (i != navIndex) renderNode(e, kids[i], '$path.$i'),
  ];
  Widget navFor(bool wide) => navIndex < 0
      ? const SizedBox.shrink()
      : _shellNav(e, kids[navIndex], '$path.$navIndex', wide);
  final content = SingleChildScrollView(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: main,
    ),
  );
  return LayoutBuilder(
    builder: (context, c) {
      final wide = c.maxWidth >= shellBreakpoint;
      return wide
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SizedBox(width: navWidth, child: navFor(true)),
                Expanded(child: content),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(child: content),
                navFor(false),
              ],
            );
    },
  );
}

Widget _shellNav(Env e, Node nav, String path, bool wide) {
  final p = mergedProps(e.bundle, nav);
  final t = e.tokens;
  final kids = childrenOf(e.bundle, nav);
  final items = _kids(e, kids, path);
  final gap = t.px(p['gap']) ?? 0;
  final body = wide
      ? SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: gap,
            children: items,
          ),
        )
      : Row(mainAxisAlignment: MainAxisAlignment.spaceAround, children: items);
  return KeyedSubtree(key: ValueKey('rw:$path'), child: decorate(t, p, body));
}

Widget _chart(Env e, Json p) {
  final t = e.tokens;
  final raw = p['points'];
  final points = <double>[];
  if (raw is String && raw.isNotEmpty) {
    for (final pt in (jsonDecode(raw) as List)) {
      points.add(((pt as List)[1] as num).toDouble());
    }
  }
  return SizedBox(
    height: t.px(p['height']) == null ? 96 : null,
    width: double.infinity,
    child: CustomPaint(
      painter: ChartPainter(
        kind: _s(p['kind']),
        points: points,
        color: t.color(p['color']) ?? const Color(0xFF000000),
      ),
    ),
  );
}

class ChartPainter extends CustomPainter {
  const ChartPainter({
    required this.kind,
    required this.points,
    required this.color,
  });
  final String kind;
  final List<double> points;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    if (points.isEmpty) return;
    const w = 300.0;
    const h = 100.0;
    const pad = 6.0;
    final lo0 = points.reduce(math.min);
    final hi = points.reduce(math.max);
    final lo = kind == 'bar' ? math.min(lo0, 0.0) : lo0;
    final span = hi > lo ? hi - lo : 1.0;
    final n = points.length;
    double x(int i) => n == 1 ? w / 2 : pad + (w - 2 * pad) * i / (n - 1);
    double y(double v) => h - pad - (h - 2 * pad) * (v - lo) / span;
    canvas.save();
    canvas.scale(size.width / w, size.height / h);
    final paint = Paint()..color = color;
    if (kind == 'bar') {
      final slot = (w - 2 * pad) / n;
      final base = y(math.max(0.0, lo));
      for (var i = 0; i < n; i++) {
        final top = y(points[i]);
        canvas.drawRect(
          Rect.fromLTRB(
            pad + slot * i + slot * 0.15,
            math.min(top, base),
            pad + slot * i + slot * 0.85,
            math.max(top, base),
          ),
          paint,
        );
      }
      canvas.restore();
      return;
    }
    canvas.restore();
    final sx = size.width / w;
    final sy = size.height / h;
    final path = Path();
    for (var i = 0; i < n; i++) {
      final px = x(i) * sx;
      final py = y(points[i]) * sy;
      if (i == 0) {
        path.moveTo(px, py);
      } else {
        path.lineTo(px, py);
      }
    }
    canvas.drawPath(
      path,
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..strokeJoin = StrokeJoin.round,
    );
    canvas.drawCircle(
      Offset(x(n - 1) * sx, y(points[n - 1]) * sy),
      3.5,
      Paint()..color = color,
    );
  }

  @override
  bool shouldRepaint(ChartPainter old) =>
      old.kind != kind || old.color != color || !_same(old.points, points);

  bool _same(List<double> a, List<double> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}

class _Tabs extends StatelessWidget {
  const _Tabs({
    required this.env,
    required this.node,
    required this.props,
    required this.path,
  });
  final Env env;
  final Node node;
  final Json props;
  final String path;

  @override
  Widget build(BuildContext context) {
    final e = env;
    final kids = childrenOf(e.bundle, node);
    final panels = [
      for (var i = 0; i < kids.length; i++)
        if (primitiveOf(e.bundle, kids[i]) == 'panel') i,
    ];
    final c = e.controller;
    final int selected = (c?.tabs[path] ?? 0)
        .clamp(0, math.max(0, panels.length - 1))
        .toInt();
    final tabName = _s(props['tab']);
    final listName = _s(props['tablist']);
    Widget bar(String name) {
      final listProps =
          e.bundle.components[name]?.props ?? const <String, Object?>{};
      final buttons = <Widget>[];
      for (var k = 0; k < panels.length; k++) {
        final panel = kids[panels[k]];
        final label = _s(mergedProps(e.bundle, panel)['label']);
        final n = Node(
          component: tabName,
          text: label,
          state: k == selected ? 'selected' : null,
        );
        final tp = mergedProps(e.bundle, n);
        buttons.add(
          GestureDetector(
            onTap: () => c?.selectTab(path, k),
            child: decorate(
              e.tokens,
              tp,
              Center(widthFactor: 1, child: _text(e, n, tp, path, 'text')),
            ),
          ),
        );
      }
      return decorate(
        e.tokens,
        listProps,
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(
            spacing: e.tokens.px(listProps['gap']) ?? 0,
            children: buttons,
          ),
        ),
      );
    }

    final children = <Widget>[];
    var barAdded = false;
    for (var i = 0; i < kids.length; i++) {
      final prim = primitiveOf(e.bundle, kids[i]);
      if (prim == 'tablist') {
        children.add(bar(kids[i].component));
        barAdded = true;
      } else if (prim == 'panel') {
        if (!barAdded && panels.isNotEmpty && i == panels.first) {
          children.add(bar(listName));
          barAdded = true;
        }
        if (i == panels[selected]) {
          children.add(renderNode(e, kids[i], '$path.$i'));
        }
      } else {
        children.add(renderNode(e, kids[i], '$path.$i'));
      }
    }
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: e.tokens.px(props['gap']) ?? 0,
      children: children,
    );
  }
}

class _Details extends StatefulWidget {
  const _Details({
    required this.env,
    required this.node,
    required this.props,
    required this.path,
  });
  final Env env;
  final Node node;
  final Json props;
  final String path;

  @override
  State<_Details> createState() => _DetailsState();
}

class _DetailsState extends State<_Details> {
  late bool open = widget.props['open'] == true;

  @override
  Widget build(BuildContext context) {
    final e = widget.env;
    final kids = childrenOf(e.bundle, widget.node);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => setState(() => open = !open),
          child: Row(
            children: [
              Icon(open ? Icons.arrow_drop_down : Icons.arrow_right, size: 18),
              Expanded(child: Text(widget.node.text ?? '')),
            ],
          ),
        ),
        if (open) ..._kids(e, kids, widget.path),
      ],
    );
  }
}

class _Slot extends StatelessWidget {
  const _Slot({required this.env, required this.props});
  final Env env;
  final Json props;

  @override
  Widget build(BuildContext context) {
    final build = env.slots[_s(props['name'])];
    return build == null ? const SizedBox.shrink() : build(context, props, env);
  }
}
