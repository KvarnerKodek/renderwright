import 'dart:convert';
import 'dart:typed_data';

typedef Json = Map<String, Object?>;

Json _map(Object? v) =>
    v is Map ? Map<String, Object?>.from(v) : <String, Object?>{};

List<T> _list<T>(Object? v, T Function(Object?) f) =>
    v is List ? [for (final e in v) f(e)] : <T>[];

class Breakpoint {
  const Breakpoint(
    this.width,
    this.height, {
    this.paper = false,
    this.fluid = false,
  });
  final int width;
  final int height;
  final bool paper;
  final bool fluid;

  factory Breakpoint.fromJson(Json j) => Breakpoint(
    (j['width'] as num).toInt(),
    (j['height'] as num).toInt(),
    paper: j['paper'] == true,
    fluid: j['fluid'] == true,
  );
}

class Token {
  const Token(this.type, this.value);
  final String type;
  final Object? value;
}

class Post {
  const Post(this.url, this.body, [this.method = 'post']);
  final String url;
  final Object? body;
  final String method;
}

class Action {
  const Action({
    this.navigate,
    this.params = const {},
    this.open,
    this.post,
    this.then,
    this.refresh,
    this.back,
    this.set = const {},
  });
  final String? navigate;
  final Json params;
  final String? open;
  final Post? post;
  final Object? then;
  final bool? refresh;
  final bool? back;
  final Json set;

  factory Action.fromJson(Json j) => Action(
    navigate: j['navigate'] as String?,
    params: _map(j['params']),
    open: j['open'] as String?,
    post: j['post'] == null
        ? null
        : Post(
            _map(j['post'])['url'] as String,
            _map(j['post'])['body'],
            (_map(j['post'])['method'] as String?) ?? 'post',
          ),
    then: j['then'],
    refresh: j['refresh'] as bool?,
    back: j['back'] as bool?,
    set: _map(j['set']),
  );

  Action copyWith({
    String? navigate,
    Json? params,
    String? open,
    Post? post,
    Object? then,
    Json? set,
  }) => Action(
    navigate: navigate ?? this.navigate,
    params: params ?? this.params,
    open: open ?? this.open,
    post: post ?? this.post,
    then: then ?? this.then,
    refresh: refresh,
    back: back,
    set: set ?? this.set,
  );
}

class Source {
  const Source(this.get, this.fixture);
  final String get;
  final String? fixture;
}

class Node {
  const Node({
    required this.component,
    this.id,
    this.each,
    this.as,
    this.when,
    this.action,
    this.variant,
    this.state,
    this.text,
    this.props = const {},
    this.children = const [],
  });
  final String component;
  final String? id;
  final String? each;
  final String? as;
  final String? when;
  final Action? action;
  final String? variant;
  final String? state;
  final String? text;
  final Json props;
  final List<Node> children;

  factory Node.fromJson(Json j) => Node(
    component: j['component'] as String,
    id: j['id'] as String?,
    each: j['each'] as String?,
    as: j['as'] as String?,
    when: j['when'] as String?,
    action: j['action'] == null ? null : Action.fromJson(_map(j['action'])),
    variant: j['variant'] as String?,
    state: j['state'] as String?,
    text: j['text'] as String?,
    props: _map(j['props']),
    children: _list(j['children'], (e) => Node.fromJson(_map(e))),
  );
}

class Component {
  const Component({
    required this.primitive,
    this.props = const {},
    this.variants = const {},
    this.states = const {},
    this.at = const {},
    this.variantStates = const {},
    this.children = const [],
  });
  final String primitive;
  final Json props;
  final Map<String, Json> at;
  final Map<String, Json> variants;
  final Map<String, Json> states;
  final Map<String, Map<String, Json>> variantStates;
  final List<Node> children;

  factory Component.fromJson(Json j) => Component(
    primitive: j['primitive'] as String,
    props: _map(j['props']),
    at: _map(j['at']).map((k, v) => MapEntry(k, _map(v))),
    variants: _map(j['variants']).map((k, v) => MapEntry(k, _map(v))),
    states: _map(j['states']).map((k, v) => MapEntry(k, _map(v))),
    variantStates: _map(
      j['variant_states'],
    ).map((k, v) => MapEntry(k, _map(v).map((s, p) => MapEntry(s, _map(p))))),
    children: _list(j['children'], (e) => Node.fromJson(_map(e))),
  );
}

class Screen {
  final int pages;
  const Screen({
    this.pages = 1,
    required this.title,
    required this.params,
    required this.data,
    required this.body,
  });
  final String title;
  final List<String> params;
  final Map<String, Source> data;
  final List<Node> body;

  factory Screen.fromJson(Json j) => Screen(
    pages: (j["pages"] as num?)?.toInt() ?? 1,
    title: j['title'] as String,
    params: _list(j['params'], (e) => e as String),
    data: _map(j['data']).map((k, v) {
      final s = _map(v);
      return MapEntry(k, Source(s['get'] as String, s['fixture'] as String?));
    }),
    body: _list(j['body'], (e) => Node.fromJson(_map(e))),
  );
}

class Asset {
  const Asset(this.type, this.bytes);
  final String type;
  final Uint8List bytes;
}

class Bundle {
  Bundle({
    required this.name,
    required this.breakpoints,
    required this.page,
    required this.themes,
    required this.components,
    required this.screens,
    required this.fixtures,
    this.strings = const {},
    this.locale,
    required this.assets,
  });
  final String name;
  final Map<String, Breakpoint> breakpoints;
  final String? page;
  final Map<String, Map<String, Token>> themes;
  final Map<String, Component> components;
  final Map<String, Screen> screens;
  final Map<String, Object?> fixtures;
  final Map<String, Object?> strings;
  String? locale;

  String? get activeLocale =>
      strings.containsKey(locale) ? locale : strings.keys.firstOrNull;
  final Map<String, Asset> assets;

  factory Bundle.fromJson(Json j) {
    if (j['renderwright'] != 1) {
      throw FormatException(
        'not a renderwright bundle of version 1: ${j['renderwright']}',
      );
    }
    return Bundle(
      name: j['name'] as String,
      breakpoints: _map(j['breakpoints'])
          .map((k, v) => MapEntry(k, Breakpoint.fromJson(_map(v)))),
      page: j['page'] as String?,
      themes: _map(j['themes']).map(
        (k, v) => MapEntry(
          k,
          _map(v).map(
            (p, t) =>
                MapEntry(p, Token(_map(t)['type'] as String, _map(t)['value'])),
          ),
        ),
      ),
      components: _map(j['components'])
          .map((k, v) => MapEntry(k, Component.fromJson(_map(v)))),
      screens: _map(j['screens'])
          .map((k, v) => MapEntry(k, Screen.fromJson(_map(v)))),
      fixtures: _map(j['fixtures']),
      strings: _map(j['strings']),
      assets: _map(j['assets']).map(
        (k, v) => MapEntry(
          k,
          Asset(
            _map(v)['type'] as String,
            base64Decode(_map(v)['base64'] as String),
          ),
        ),
      ),
    );
  }

  factory Bundle.parse(String source) =>
      Bundle.fromJson(_map(jsonDecode(source)));
}
