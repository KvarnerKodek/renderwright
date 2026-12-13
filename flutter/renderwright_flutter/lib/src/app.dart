import 'package:flutter/material.dart';

import 'actions.dart';
import 'bind.dart';
import 'bundle.dart';
import 'controller.dart';
import 'data.dart';
import 'render.dart';
import 'style.dart' show padding;
import 'tokens.dart';

Tokens tokensFor(Bundle bundle, Brightness brightness) {
  final name = brightness == Brightness.dark ? 'dark' : 'light';
  final theme = bundle.themes[name] ?? bundle.themes.values.first;
  return Tokens(theme);
}

class ControllerScope extends InheritedWidget {
  const ControllerScope({
    super.key,
    required this.controller,
    required super.child,
  });
  final RenderwrightController controller;

  static RenderwrightController of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ControllerScope>()!.controller;

  @override
  bool updateShouldNotify(ControllerScope old) => controller != old.controller;
}

class ScreenView extends StatelessWidget {
  const ScreenView({
    super.key,
    required this.bundle,
    required this.controller,
    required this.entry,
    this.slots = const {},
  });
  final Bundle bundle;
  final RenderwrightController controller;
  final Entry entry;
  final Map<String, SlotBuilder> slots;

  @override
  Widget build(BuildContext context) {
    final screen = bundle.screens[entry.screen];
    if (screen == null) return Center(child: Text('no screen ${entry.screen}'));
    final tokens = tokensFor(bundle, Theme.of(context).brightness);
    final env = Env(bundle, tokens, controller, slots);
    final nodes = expand(
      bundle,
      entry.screen,
      screen.body,
      controller.scope(entry),
    );
    final pageProps = bundle.page == null
        ? const <String, Object?>{}
        : (bundle.components[bundle.page]?.props ?? const {});
    final style = _pageStyle(tokens, pageProps);
    final bg = tokens.color(pageProps['background']) ?? Colors.transparent;
    final inset = padding(tokens, pageProps);
    final single =
        nodes.length == 1 && primitiveOf(bundle, nodes.first) == 'shell';
    // Lay out multi-page documents at their authored width even on phones.
    final paper = screen.pages > 1
        ? bundle.breakpoints.values.where((b) => b.paper).firstOrNull
        : null;
    Widget content = single
        ? const SizedBox.shrink()
        : renderNodes(env, nodes, '');
    if (paper != null && !single) {
      final size = Size(paper.width.toDouble(), paper.height.toDouble());
      content = FittedBox(
        fit: BoxFit.scaleDown,
        alignment: Alignment.topCenter,
        child: SizedBox(
          width: size.width,
          child: MediaQuery(
            data: MediaQuery.of(context).copyWith(size: size),
            child: content,
          ),
        ),
      );
    }
    final body = single
        ? renderNode(env, nodes.first, '.0')
        : SingleChildScrollView(child: content);
    final padded = Padding(padding: inset, child: body);
    return Material(
      color: bg,
      child: DefaultTextStyle.merge(
        style: style,
        child: Stack(
          children: [
            Positioned.fill(child: padded),
            if (entry.loading)
              const Positioned(
                top: 0,
                left: 0,
                right: 0,
                child: LinearProgressIndicator(minHeight: 2),
              ),
            if (entry.error != null)
              Positioned(
                left: 12,
                right: 12,
                bottom: 12,
                child: Material(
                  color: const Color(0xFFB34A52),
                  borderRadius: BorderRadius.circular(8),
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Text(
                      '${entry.error}',
                      style: const TextStyle(color: Colors.white),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

TextStyle _pageStyle(Tokens t, Map<String, Object?> p) {
  final base = t.typography(p['typography']) ?? const TextStyle();
  return base.copyWith(
    color: t.color(p['color']),
    decoration: TextDecoration.none,
  );
}

class RenderwrightApp extends StatefulWidget {
  const RenderwrightApp({
    super.key,
    required this.bundle,
    required this.data,
    required this.actions,
    required this.initial,
    this.initialParams = const {},
    this.themeMode = ThemeMode.system,
    this.title,
    this.slots = const {},
  });
  final Bundle bundle;
  final DataSource data;
  final ActionHandler actions;
  final String initial;
  final Map<String, Object?> initialParams;
  final ThemeMode themeMode;
  final String? title;
  final Map<String, SlotBuilder> slots;

  @override
  State<RenderwrightApp> createState() => _RenderwrightAppState();
}

class _RenderwrightAppState extends State<RenderwrightApp> {
  late final RenderwrightController controller = RenderwrightController(
    bundle: widget.bundle,
    data: widget.data,
    actions: widget.actions,
    initial: widget.initial,
    initialParams: widget.initialParams,
  );

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: widget.title ?? widget.bundle.name,
      debugShowCheckedModeBanner: false,
      themeMode: widget.themeMode,
      theme: ThemeData(brightness: Brightness.light),
      darkTheme: ThemeData(brightness: Brightness.dark),
      home: ControllerScope(
        controller: controller,
        child: ListenableBuilder(
          listenable: controller,
          builder: (context, _) => Navigator(
            pages: [
              for (var i = 0; i < controller.stack.length; i++)
                MaterialPage<void>(
                  key: ValueKey('${controller.stack[i].screen}#$i'),
                  child: ScreenView(
                    bundle: widget.bundle,
                    controller: controller,
                    entry: controller.stack[i],
                    slots: widget.slots,
                  ),
                ),
            ],
            onDidRemovePage: (page) {
              if (controller.stack.length > 1 &&
                  page.key ==
                      ValueKey(
                        '${controller.top.screen}#${controller.stack.length - 1}',
                      )) {
                controller.back();
              }
            },
          ),
        ),
      ),
    );
  }
}
