import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:aegis_android/services/aegis_api_client.dart';

void main() {
  test('AegisApiClient authenticates and lists tasks', () async {
    final mock = MockClient((req) async {
      if (req.url.path == '/api/v1/auth/login') {
        return http.Response(
          jsonEncode({
            'user_id': 'u1',
            'session_id': 's1',
            'access_token': 'ags_test_token',
            'expires_at': '2026-12-30T00:00:00Z',
          }),
          200,
        );
      }
      if (req.url.path == '/api/v1/tasks') {
        expect(req.headers['Authorization'], 'Bearer ags_test_token');
        return http.Response(
          jsonEncode([
            {
              'id': 't1',
              'device_id': null,
              'original_instruction': 'Check health',
              'status': 'COMPLETED',
              'progress_summary': 'Verified',
              'created_at': '2026-12-29T10:00:00Z',
            }
          ]),
          200,
        );
      }
      return http.Response('Not found', 404);
    });

    String? token;
    final client = AegisApiClient(
      baseUrl: 'http://127.0.0.1:8080',
      getToken: () async => token,
      httpClient: mock,
    );

    final session = await client.login('secret');
    token = session.accessToken;
    final tasks = await client.listTasks();
    expect(tasks.length, 1);
    expect(tasks.first.status, 'COMPLETED');
  });
}
