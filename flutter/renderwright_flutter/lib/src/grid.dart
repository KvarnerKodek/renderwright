import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class GridLayout extends MultiChildRenderObjectWidget {
  const GridLayout({
    super.key,
    required this.columns,
    required this.track,
    required this.gap,
    required this.spans,
    required this.stretch,
    required super.children,
  });
  final int? columns;
  final double? track;
  final double gap;
  final List<int> spans;
  final bool stretch;

  @override
  RenderObject createRenderObject(BuildContext context) => RenderGrid(
    columns: columns,
    track: track,
    gap: gap,
    spans: spans,
    stretch: stretch,
  );

  @override
  void updateRenderObject(BuildContext context, RenderGrid r) {
    r
      ..columns = columns
      ..track = track
      ..gap = gap
      ..spans = spans
      ..stretch = stretch;
  }
}

class GridParentData extends ContainerBoxParentData<RenderBox> {}

class RenderGrid extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, GridParentData>,
        RenderBoxContainerDefaultsMixin<RenderBox, GridParentData> {
  RenderGrid({
    required int? columns,
    required double? track,
    required double gap,
    required List<int> spans,
    required bool stretch,
  }) : _columns = columns,
       _track = track,
       _gap = gap,
       _spans = spans,
       _stretch = stretch;

  int? _columns;
  double? _track;
  double _gap;
  List<int> _spans;
  bool _stretch;

  set columns(int? v) => _set(() => _columns = v, _columns != v);
  set track(double? v) => _set(() => _track = v, _track != v);
  set gap(double v) => _set(() => _gap = v, _gap != v);
  set spans(List<int> v) => _set(() => _spans = v, !_same(_spans, v));
  set stretch(bool v) => _set(() => _stretch = v, _stretch != v);

  void _set(VoidCallback assign, bool changed) {
    if (!changed) return;
    assign();
    markNeedsLayout();
  }

  static bool _same(List<int> a, List<int> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! GridParentData)
      child.parentData = GridParentData();
  }

  int _cols(double width, int count) {
    final fixed = _columns;
    if (fixed != null) return math.max(1, fixed);
    final track = _track;
    if (track == null) return 1;
    return math.max(
      1,
      math.min(count, ((width + _gap) / (track + _gap)).floor()),
    );
  }

  List<RenderBox> get _kids {
    final out = <RenderBox>[];
    for (var c = firstChild; c != null; c = childAfter(c)) {
      out.add(c);
    }
    return out;
  }

  int _span(int i, int cols) =>
      math.min(cols, i < _spans.length ? _spans[i] : 1);

  List<List<int>> _rows(int count, int cols) {
    final rows = <List<int>>[];
    var row = <int>[];
    var used = 0;
    for (var i = 0; i < count; i++) {
      final span = _span(i, cols);
      if (used + span > cols) {
        rows.add(row);
        row = [];
        used = 0;
      }
      row.add(i);
      used += span;
    }
    if (row.isNotEmpty) rows.add(row);
    return rows;
  }

  double _cellWidth(double width, int cols, int span) {
    final col = (width - _gap * (cols - 1)) / cols;
    return col * span + _gap * (span - 1);
  }

  double _fit(BoxConstraints c) =>
      c.hasBoundedWidth ? c.maxWidth : (_track ?? 0) * (_columns ?? 1);

  double _height(double width, double Function(RenderBox, double) measure) {
    final kids = _kids;
    final cols = _cols(width, kids.length);
    var total = 0.0;
    final rows = _rows(kids.length, cols);
    for (final row in rows) {
      var h = 0.0;
      for (final i in row) {
        h = math.max(
          h,
          measure(kids[i], _cellWidth(width, cols, _span(i, cols))),
        );
      }
      total += h;
    }
    return total + _gap * math.max(0, rows.length - 1);
  }

  @override
  double computeMinIntrinsicWidth(double height) => 0;

  @override
  double computeMaxIntrinsicWidth(double height) {
    final kids = _kids;
    var widest = 0.0;
    for (final k in kids) {
      widest = math.max(widest, k.getMaxIntrinsicWidth(height));
    }
    final cols = _cols(double.infinity, kids.length);
    return widest * cols + _gap * (cols - 1);
  }

  @override
  double computeMinIntrinsicHeight(double width) =>
      _height(width, (c, w) => c.getMinIntrinsicHeight(w));

  @override
  double computeMaxIntrinsicHeight(double width) =>
      _height(width, (c, w) => c.getMaxIntrinsicHeight(w));

  @override
  Size computeDryLayout(BoxConstraints constraints) {
    final width = _fit(constraints);
    final h = _height(
      width,
      (c, w) => c.getDryLayout(BoxConstraints.tightFor(width: w)).height,
    );
    return constraints.constrain(Size(width, h));
  }

  @override
  void performLayout() {
    final width = _fit(constraints);
    final kids = _kids;
    final cols = _cols(width, kids.length);
    var y = 0.0;
    final rows = _rows(kids.length, cols);
    for (var r = 0; r < rows.length; r++) {
      final row = rows[r];
      var h = 0.0;
      for (final i in row) {
        final w = _cellWidth(width, cols, _span(i, cols));
        kids[i].layout(BoxConstraints.tightFor(width: w), parentUsesSize: true);
        h = math.max(h, kids[i].size.height);
      }
      var x = 0.0;
      for (final i in row) {
        final w = _cellWidth(width, cols, _span(i, cols));
        if (_stretch && kids[i].size.height != h) {
          kids[i].layout(
            BoxConstraints.tightFor(width: w, height: h),
            parentUsesSize: true,
          );
        }
        (kids[i].parentData! as GridParentData).offset = Offset(x, y);
        x += w + _gap;
      }
      y += h + (r == rows.length - 1 ? 0 : _gap);
    }
    size = constraints.constrain(Size(width, y));
  }

  @override
  double? computeDistanceToActualBaseline(TextBaseline baseline) =>
      defaultComputeDistanceToFirstActualBaseline(baseline);

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) =>
      defaultPaint(context, offset);
}

class WrapIntrinsics extends SingleChildRenderObjectWidget {
  const WrapIntrinsics({super.key, required this.extra, required super.child});
  final double extra;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderWrapIntrinsics(extra);

  @override
  void updateRenderObject(BuildContext context, _RenderWrapIntrinsics r) =>
      r.extra = extra;
}

class _RenderWrapIntrinsics extends RenderProxyBox {
  _RenderWrapIntrinsics(this._extra);
  double _extra;

  set extra(double v) {
    if (v == _extra) return;
    _extra = v;
    markNeedsLayout();
  }

  @override
  double computeMaxIntrinsicWidth(double height) =>
      super.computeMaxIntrinsicWidth(height) + _extra;
}
