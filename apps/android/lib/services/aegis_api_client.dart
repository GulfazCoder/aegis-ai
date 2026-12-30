import 'dart:convert';
import 'package:http/http.dart' as http;
import '../models/aegis_models.dart';

class AegisApiException implements Exception {
  final String message;
  final int? statusCode;

  AegisApiException(this.message, [this.statusCode]);

  @override
  String toString() => message;
}

class AegisApiClient {
  final String baseUrl;
  final http.Client _http;
  final Future<String?> Function() _getToken;

  AegisApiClient({
    required this.baseUrl,
    required Future<String?> Function() getToken,
    http.Client? httpClient,
  })  : _getToken = getToken,
        _http = httpClient ?? http.Client();

  Future<Map<String, String>> _headers({bool jsonBody = false}) async {
    final headers = <String, String>{};
    if (jsonBody) {
      headers['Content-Type'] = 'application/json';
    }
    final token = await _getToken();
    if (token != null && token.isNotEmpty) {
      headers['Authorization'] = 'Bearer $token';
    }
    return headers;
  }

  Future<dynamic> _decodeOrThrow(http.Response res) async {
    if (res.statusCode == 204) return null;
    final body = res.body.isEmpty ? null : jsonDecode(res.body);
    if (res.statusCode < 200 || res.statusCode >= 300) {
      final msg = (body is Map && body['error'] is Map)
          ? (body['error']['message']?.toString() ?? 'Request failed')
          : 'Request failed (${res.statusCode})';
      throw AegisApiException(msg, res.statusCode);
    }
    return body;
  }

  Future<bool> healthLive() async {
    final res = await _http.get(Uri.parse('$baseUrl/health/live'));
    return res.statusCode == 200;
  }

  Future<SessionResponse> login(String secret) async {
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/auth/login'),
      headers: await _headers(jsonBody: true),
      body: jsonEncode({'secret': secret, 'client_type': 'android'}),
    );
    final data = await _decodeOrThrow(res);
    return SessionResponse.fromJson(data as Map<String, dynamic>);
  }

  Future<void> logout() async {
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/auth/logout'),
      headers: await _headers(),
    );
    await _decodeOrThrow(res);
  }

  Future<List<DeviceRecord>> listDevices() async {
    final res = await _http.get(
      Uri.parse('$baseUrl/api/v1/devices'),
      headers: await _headers(),
    );
    final data = await _decodeOrThrow(res) as List<dynamic>;
    return data
        .map((e) => DeviceRecord.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> revokeDevice(String deviceId) async {
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/devices/$deviceId/revoke'),
      headers: await _headers(),
    );
    await _decodeOrThrow(res);
  }

  Future<List<MessageRecord>> listMessages() async {
    final res = await _http.get(
      Uri.parse('$baseUrl/api/v1/messages'),
      headers: await _headers(),
    );
    final data = await _decodeOrThrow(res) as List<dynamic>;
    return data
        .map((e) => MessageRecord.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> sendChat(String content) async {
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/chat'),
      headers: await _headers(jsonBody: true),
      body: jsonEncode({'content': content}),
    );
    await _decodeOrThrow(res);
  }

  Future<List<TaskRecord>> listTasks() async {
    final res = await _http.get(
      Uri.parse('$baseUrl/api/v1/tasks'),
      headers: await _headers(),
    );
    final data = await _decodeOrThrow(res) as List<dynamic>;
    return data
        .map((e) => TaskRecord.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<List<TaskEventRecord>> listTaskEvents(String taskId) async {
    final res = await _http.get(
      Uri.parse('$baseUrl/api/v1/tasks/$taskId/events'),
      headers: await _headers(),
    );
    final data = await _decodeOrThrow(res) as List<dynamic>;
    return data
        .map((e) => TaskEventRecord.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> cancelTask(String taskId) async {
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/tasks/$taskId/cancel'),
      headers: await _headers(),
    );
    await _decodeOrThrow(res);
  }

  Future<List<ApprovalRecord>> listApprovals() async {
    final res = await _http.get(
      Uri.parse('$baseUrl/api/v1/approvals'),
      headers: await _headers(),
    );
    final data = await _decodeOrThrow(res) as List<dynamic>;
    return data
        .map((e) => ApprovalRecord.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> decideApproval(
    String approvalId, {
    required bool approve,
    required String actionDigest,
  }) async {
    final action = approve ? 'approve' : 'reject';
    final res = await _http.post(
      Uri.parse('$baseUrl/api/v1/approvals/$approvalId/$action'),
      headers: await _headers(jsonBody: true),
      body: jsonEncode({'action_digest': actionDigest}),
    );
    await _decodeOrThrow(res);
  }
}
