import 'dart:convert';

import 'package:http/http.dart' as http;

import 'bundle.dart';

abstract class DataSource {
  Future<Object?> load(String screen, String name, String path);
}

class FixtureDataSource implements DataSource {
  const FixtureDataSource(this.bundle);
  final Bundle bundle;

  @override
  Future<Object?> load(String screen, String name, String path) async {
    final fixture = bundle.screens[screen]?.data[name]?.fixture;
    return fixture == null ? null : bundle.fixtures[fixture];
  }
}

class HttpDataSource implements DataSource {
  HttpDataSource({required this.baseUrl, this.token, http.Client? client})
    : client = client ?? http.Client();
  final String baseUrl;
  final String? token;
  final http.Client client;

  Uri uri(String path) =>
      Uri.parse(path.startsWith('http') ? path : '$baseUrl$path');

  Map<String, String> get headers => {
    'Accept': 'application/json',
    if (token != null) 'Authorization': 'Bearer $token',
  };

  @override
  Future<Object?> load(String screen, String name, String path) async {
    final response = await client.get(uri(path), headers: headers);
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw HttpException('GET $path answered ${response.statusCode}');
    }
    return response.body.isEmpty
        ? null
        : jsonDecode(utf8.decode(response.bodyBytes));
  }
}

class HttpException implements Exception {
  const HttpException(this.message);
  final String message;

  @override
  String toString() => message;
}
