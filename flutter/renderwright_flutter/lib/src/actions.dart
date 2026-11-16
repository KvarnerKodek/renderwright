import 'dart:convert';

import 'data.dart';

abstract class ActionHandler {
  Future<void> post(String url, Object? body);
  Future<void> open(String url);
}

class HttpActionHandler implements ActionHandler {
  HttpActionHandler({required this.data, this.onOpen});
  final HttpDataSource data;
  final Future<void> Function(String url)? onOpen;

  @override
  Future<void> post(String url, Object? body) async {
    final response = await data.client.post(
      data.uri(url),
      headers: {...data.headers, 'Content-Type': 'application/json'},
      body: jsonEncode(body),
    );
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw HttpException('POST $url answered ${response.statusCode}');
    }
  }

  @override
  Future<void> open(String url) async => onOpen?.call(url);
}

class RecordingActionHandler implements ActionHandler {
  final List<(String, Object?)> posts = [];
  final List<String> opened = [];

  @override
  Future<void> post(String url, Object? body) async => posts.add((url, body));

  @override
  Future<void> open(String url) async => opened.add(url);
}
