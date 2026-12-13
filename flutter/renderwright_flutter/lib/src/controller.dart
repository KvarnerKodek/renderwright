import 'package:flutter/foundation.dart';

import 'actions.dart';
import 'bind.dart';
import 'bundle.dart';
import 'data.dart';

class Entry {
  Entry(this.screen, this.params);
  final String screen;
  final Json params;
  final Map<String, Object?> data = {};
  bool loading = false;
  Object? error;
}

class RenderwrightController extends ChangeNotifier {
  RenderwrightController({
    required this.bundle,
    required this.data,
    required this.actions,
    required String initial,
    Json initialParams = const {},
  }) {
    stack.add(Entry(initial, initialParams));
    refresh();
  }

  final Bundle bundle;
  final DataSource data;
  final ActionHandler actions;
  final List<Entry> stack = [];
  final Map<String, Object?> ui = {};
  final Map<String, Object?> form = {};
  final Map<String, int> tabs = {};

  Entry get top => stack.last;

  Scope scope(Entry entry) => {
    ...entry.data,
    'param': entry.params,
    'form': form,
    'ui': ui,
  };

  Future<void> refresh() => _load(top);

  Future<void> _load(Entry entry) async {
    final screen = bundle.screens[entry.screen];
    if (screen == null) return;
    entry.loading = true;
    entry.error = null;
    notifyListeners();
    try {
      final base = scope(entry);
      for (final e in screen.data.entries) {
        final path = interpolate(e.value.get, base);
        entry.data[e.key] = await data.load(entry.screen, e.key, path);
      }
    } catch (error) {
      entry.error = error;
    }
    entry.loading = false;
    notifyListeners();
  }

  Future<void> navigate(String screen, [Json params = const {}]) {
    final entry = Entry(screen, params);
    stack.add(entry);
    notifyListeners();
    return _load(entry);
  }

  void back() {
    if (stack.length > 1) {
      stack.removeLast();
      notifyListeners();
    }
  }

  void setForm(String name, Object? value) {
    form[name] = value;
    notifyListeners();
  }

  void selectTab(String key, int index) {
    tabs[key] = index;
    notifyListeners();
  }

  Future<void> run(Action action) async {
    if (action.navigate != null) {
      return navigate(action.navigate!, action.params);
    }
    if (action.open != null) return actions.open(action.open!);
    if (action.back == true) return back();
    if (action.refresh == true) return refresh();
    if (action.set.isNotEmpty) {
      ui.addAll(action.set);
      notifyListeners();
      return;
    }
    final post = action.post;
    if (post != null) {
      try {
        await actions.send(post.method, post.url, post.body);
      } catch (error) {
        top.error = error;
        notifyListeners();
        return;
      }
      await _then(action.then);
    }
  }

  Future<void> _then(Object? then) async {
    if (then == 'refresh') return refresh();
    if (then == 'back') {
      back();
      return;
    }
    if (then is Map && then['navigate'] is String) {
      final params = then['params'];
      return navigate(
        then['navigate'] as String,
        params is Map ? Map<String, Object?>.from(params) : const {},
      );
    }
  }
}
