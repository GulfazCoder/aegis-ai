import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Platform-backed secure credential storage (Android Keystore via flutter_secure_storage).
/// Never stores provider API keys or plaintext tokens in SharedPreferences (RULE-063).
abstract class TokenStore {
  Future<String?> readToken();
  Future<void> writeToken(String token);
  Future<void> clearToken();
}

class SecureTokenStore implements TokenStore {
  static const _key = 'aegis_session_token';
  final FlutterSecureStorage _storage = const FlutterSecureStorage(
    aOptions: AndroidOptions(encryptedSharedPreferences: true),
  );

  @override
  Future<String?> readToken() => _storage.read(key: _key);

  @override
  Future<void> writeToken(String token) =>
      _storage.write(key: _key, value: token);

  @override
  Future<void> clearToken() => _storage.delete(key: _key);
}
