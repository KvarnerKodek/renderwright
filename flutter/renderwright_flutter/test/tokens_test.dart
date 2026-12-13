import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:renderwright_flutter/src/bundle.dart';
import 'package:renderwright_flutter/src/render.dart' show themedSvg;
import 'package:renderwright_flutter/src/tokens.dart';

import 'support.dart';

void main() {
  final tokens = Tokens(inline(const {}).themes['light']!);

  test('colours parse in every css hex form', () {
    expect(tokens.color('{color.ink}'), const Color(0xFF102030));
    final t = Tokens({
      'a': const Token('color', '#abc'),
      'b': const Token('color', '#11223344'),
      'c': const Token('color', 'transparent'),
    });
    expect(t.color('{a}'), const Color(0xFFAABBCC));
    expect(t.color('{b}'), const Color(0x44112233));
    expect(t.color('{c}'), const Color(0x00000000));
    expect(t.color('ink'), isNull);
  });

  test('dimensions, borders and typography resolve', () {
    expect(tokens.px('{space.2}'), 8);
    expect(tokens.px('{color.ink}'), isNull);
    final b = tokens.border('{border.line}')!;
    expect((b.width, b.color), (1.0, const Color(0xFFC9D4DA)));
    final style = tokens.typography('{type.body}')!;
    expect(style.fontFamily, 'Inter');
    expect(style.fontSize, 14);
    expect(style.height, 1.4);
    expect(style.fontWeight, FontWeight.w400);
  });

  test('a template is not a token reference', () {
    expect(tokenPath('{{x}}'), isNull);
    expect(tokenPath('{x.y}'), 'x.y');
  });

  test('css variables in an svg are replaced by token values', () {
    final out = themedSvg(
      tokens,
      '<path fill="var(--rw-color\\.ink)" stroke-width="var(--rw-space\\.1)"/>',
    );
    expect(out, '<path fill="#102030" stroke-width="4.0px"/>');
  });
}
