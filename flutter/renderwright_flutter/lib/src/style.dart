import 'package:flutter/material.dart';

import 'bundle.dart';
import 'tokens.dart';

EdgeInsets padding(Tokens t, Json p) {
  final all = t.px(p['padding']) ?? 0;
  final x = t.px(p['padding_x']) ?? all;
  final y = t.px(p['padding_y']) ?? all;
  return EdgeInsets.fromLTRB(x, t.px(p['padding_top']) ?? y, x, y);
}

EdgeInsets margin(Tokens t, Json p) {
  final all = t.px(p['margin']) ?? 0;
  return EdgeInsets.only(
    left: all,
    right: all,
    top: t.px(p['margin_top']) ?? all,
    bottom: t.px(p['margin_bottom']) ?? all,
  );
}

TextStyle? textStyle(Tokens t, Json p) {
  final base = t.typography(p['typography']);
  final color = t.color(p['color']);
  if (base == null && color == null) return null;
  return (base ?? const TextStyle()).copyWith(color: color);
}

MainAxisAlignment mainAlign(Object? v) => switch (v) {
  'center' => MainAxisAlignment.center,
  'end' => MainAxisAlignment.end,
  'between' => MainAxisAlignment.spaceBetween,
  'around' => MainAxisAlignment.spaceAround,
  'evenly' => MainAxisAlignment.spaceEvenly,
  _ => MainAxisAlignment.start,
};

CrossAxisAlignment crossAlign(
  Object? v, {
  required CrossAxisAlignment fallback,
}) => switch (v) {
  'center' => CrossAxisAlignment.center,
  'end' => CrossAxisAlignment.end,
  'start' => CrossAxisAlignment.start,
  'baseline' => CrossAxisAlignment.baseline,
  'stretch' => CrossAxisAlignment.stretch,
  _ => fallback,
};

WrapAlignment wrapAlign(Object? v) => switch (v) {
  'center' => WrapAlignment.center,
  'end' => WrapAlignment.end,
  'between' => WrapAlignment.spaceBetween,
  'around' => WrapAlignment.spaceAround,
  'evenly' => WrapAlignment.spaceEvenly,
  _ => WrapAlignment.start,
};

WrapCrossAlignment wrapCross(Object? v) => switch (v) {
  'center' => WrapCrossAlignment.center,
  'end' => WrapCrossAlignment.end,
  _ => WrapCrossAlignment.start,
};

TextAlign textAlign(Object? v) => switch (v) {
  'center' => TextAlign.center,
  'end' => TextAlign.end,
  _ => TextAlign.start,
};

Widget decorate(Tokens t, Json p, Widget child) {
  final inset = padding(t, p);
  final radius = t.px(p['radius']);
  final background = t.color(p['background']);
  final gradient = t.gradient(p['gradient']);
  final all = t.border(p['border']);
  final bottom = t.border(p['rule']);
  final top = t.border(p['rule_top']);
  final left = t.border(p['rule_left']);
  final right = t.border(p['rule_right']);
  final ruled = [bottom, top, left, right].any((s) => s != null);
  final shadow = t.shadow(p['shadow']);
  final width = t.px(p['width']);
  final height = t.px(p['height']);
  final maxWidth = t.px(p['maxwidth']);
  final opacity = t.number(p['opacity']);
  final brRadius = radius == null
      ? null
      : BorderRadius.circular(radius.clamp(0, 9999));
  final uniform = !ruled;
  Border? border;
  if (all != null && !ruled) {
    border = Border.fromBorderSide(all);
  } else if (ruled || all != null) {
    border = Border(
      top: top ?? all ?? BorderSide.none,
      bottom: bottom ?? all ?? BorderSide.none,
      left: left ?? all ?? BorderSide.none,
      right: right ?? all ?? BorderSide.none,
    );
  }
  Widget out = child;
  final decorated =
      background != null ||
      gradient != null ||
      border != null ||
      shadow != null;
  if (decorated) {
    final useRadius = brRadius != null && (uniform || border == null);
    out = Container(
      padding: inset,
      decoration: BoxDecoration(
        color: gradient == null ? background : null,
        gradient: gradient,
        border: useRadius || brRadius == null ? border : null,
        borderRadius: useRadius ? brRadius : null,
        boxShadow: shadow,
      ),
      child: out,
    );
    if (brRadius != null && !useRadius) {
      out = ClipRRect(
        borderRadius: brRadius,
        child: DecoratedBox(
          decoration: BoxDecoration(border: border),
          child: out,
        ),
      );
    }
  } else if (inset != EdgeInsets.zero) {
    out = Padding(padding: inset, child: out);
  }
  if (width != null || height != null) {
    out = SizedBox(width: width, height: height, child: out);
  }
  if (maxWidth != null) {
    out = ConstrainedBox(
      constraints: BoxConstraints(maxWidth: maxWidth),
      child: SizedBox(width: double.infinity, child: out),
    );
  }
  final outer = margin(t, p);
  if (outer != EdgeInsets.zero) out = Padding(padding: outer, child: out);
  if (opacity != null && opacity < 1) {
    out = Opacity(opacity: opacity, child: out);
  }
  return out;
}
