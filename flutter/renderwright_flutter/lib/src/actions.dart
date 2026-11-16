import 'dart:convert';

import 'package:http/http.dart' as http;

import 'data.dart';

abstract class ActionHandler {
  Future<void> send(String method, String url, Object? body);
  Future<void> open(String url);
}

class HttpActionHandler implements ActionHandler {
  HttpActionHandler({required this.data, this.onOpen});
  final HttpDataSource data;
  final Future<void> Function(String url)? onOpen;

  @override
  Future<void> send(String method, String url, Object? body) async {
    final request = http.Request(method.toUpperCase(), data.uri(url))
      ..headers.addAll({...data.headers, 'Content-Type': 'application/json'});
    if (body != null) request.body = jsonEncode(body);
    final response = await http.Response.fromStream(
      await data.client.send(request),
    );
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw HttpException(
        '${method.toUpperCase()} $url answered ${response.statusCode}',
      );
    }
  }

  @override
  Future<void> open(String url) async => onOpen?.call(url);
}

class RecordingActionHandler implements ActionHandler {
  final List<(String, Object?)> posts = [];
  final List<String> methods = [];
  final List<String> opened = [];

  @override
  Future<void> send(String method, String url, Object? body) async {
    methods.add(method);
    posts.add((url, body));
  }

  @override
  Future<void> open(String url) async => opened.add(url);
}
