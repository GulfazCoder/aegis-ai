import 'dart:async';
import 'package:flutter/material.dart';
import 'models/aegis_models.dart';
import 'services/aegis_api_client.dart';
import 'services/token_store.dart';
import 'theme/aegis_tokens.dart';

const String defaultGatewayUrl = String.fromEnvironment(
  'AEGIS_GATEWAY_URL',
  defaultValue: 'http://10.0.2.2:8080',
);

void main() {
  runApp(AegisAndroidApp(tokenStore: SecureTokenStore()));
}

class AegisAndroidApp extends StatelessWidget {
  final TokenStore tokenStore;

  const AegisAndroidApp({super.key, required this.tokenStore});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Aegis AI',
      debugShowCheckedModeBanner: false,
      theme: buildAegisTheme(),
      home: AegisHomeShell(tokenStore: tokenStore),
    );
  }
}

class AegisHomeShell extends StatefulWidget {
  final TokenStore tokenStore;

  const AegisHomeShell({super.key, required this.tokenStore});

  @override
  State<AegisHomeShell> createState() => _AegisHomeShellState();
}

class _AegisHomeShellState extends State<AegisHomeShell> {
  late AegisApiClient _api;
  final TextEditingController _gatewayCtrl = TextEditingController(
    text: defaultGatewayUrl,
  );
  final TextEditingController _secretCtrl = TextEditingController();
  final TextEditingController _chatCtrl = TextEditingController();

  int _tabIndex = 0;
  bool _loading = false;
  bool _gatewayOnline = true;
  String? _token;
  String? _error;

  List<DeviceRecord> _devices = const [];
  String? _selectedDeviceId;
  List<TaskRecord> _tasks = const [];
  List<ApprovalRecord> _approvals = const [];
  List<MessageRecord> _messages = const [];
  Timer? _pollTimer;

  @override
  void initState() {
    super.initState();
    _api = AegisApiClient(
      baseUrl: defaultGatewayUrl,
      getToken: () async => _token,
    );
    _restoreSession();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    _gatewayCtrl.dispose();
    _secretCtrl.dispose();
    _chatCtrl.dispose();
    super.dispose();
  }

  Future<void> _restoreSession() async {
    final saved = await widget.tokenStore.readToken();
    if (!mounted) return;
    setState(() => _token = saved);
    await _refreshAll();
    _pollTimer = Timer.periodic(
      const Duration(seconds: 6),
      (_) => unawaited(_refreshAll()),
    );
  }

  Future<void> _refreshAll() async {
    try {
      final live = await _api.healthLive();
      if (mounted) setState(() => _gatewayOnline = live);
    } catch (_) {
      if (mounted) setState(() => _gatewayOnline = false);
      return;
    }

    if (_token == null) return;
    if (mounted) setState(() => _loading = true);
    try {
      final results = await Future.wait([
        _api.listDevices(),
        _api.listTasks(),
        _api.listApprovals(),
        _api.listMessages(),
      ]);
      if (!mounted) return;
      final devs = results[0] as List<DeviceRecord>;
      setState(() {
        _devices = devs;
        _selectedDeviceId ??= devs.isNotEmpty ? devs.first.id : null;
        _tasks = results[1] as List<TaskRecord>;
        _approvals = results[2] as List<ApprovalRecord>;
        _messages = results[3] as List<MessageRecord>;
        _error = null;
      });
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _login() async {
    setState(() => _error = null);
    final url = _gatewayCtrl.text.trim().replaceAll(RegExp(r'/+$'), '');
    if (url.isNotEmpty) {
      _api = AegisApiClient(
        baseUrl: url,
        getToken: () async => _token,
      );
    }
    try {
      final session = await _api.login(_secretCtrl.text.trim());
      await widget.tokenStore.writeToken(session.accessToken);
      if (!mounted) return;
      setState(() {
        _token = session.accessToken;
        _secretCtrl.clear();
      });
      await _refreshAll();
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    }
  }

  Future<void> _logout() async {
    try {
      await _api.logout();
    } catch (_) {}
    await widget.tokenStore.clearToken();
    if (!mounted) return;
    setState(() {
      _token = null;
      _devices = const [];
      _tasks = const [];
      _approvals = const [];
      _messages = const [];
    });
  }

  Future<void> _sendChat() async {
    final text = _chatCtrl.text.trim();
    if (text.isEmpty) return;
    _chatCtrl.clear();
    try {
      await _api.sendChat(text);
      await _refreshAll();
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    }
  }

  Future<void> _decideApproval(ApprovalRecord a, bool approve) async {
    try {
      await _api.decideApproval(
        a.id,
        approve: approve,
        actionDigest: a.actionDigest,
      );
      await _refreshAll();
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_token == null) {
      return Scaffold(
        body: Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Card(
              child: Padding(
                padding: const EdgeInsets.all(20),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Text(
                      'AEGIS AI',
                      style: TextStyle(
                        fontSize: 20,
                        fontWeight: FontWeight.bold,
                        color: AegisColors.cyan,
                      ),
                    ),
                    const SizedBox(height: 8),
                    Text(
                      _gatewayOnline
                          ? 'Sign in with your bootstrap secret'
                          : 'Gateway unreachable at $defaultGatewayUrl',
                      style: TextStyle(
                        color: _gatewayOnline
                            ? AegisColors.muted
                            : AegisColors.crimson,
                      ),
                    ),
                    if (_error != null) ...[
                      const SizedBox(height: 8),
                      Text(
                        _error!,
                        style: const TextStyle(color: AegisColors.crimson),
                      ),
                    ],
                    const SizedBox(height: 12),
                    TextField(
                      controller: _gatewayCtrl,
                      decoration: const InputDecoration(
                        labelText: 'Gateway URL (e.g. http://192.168.1.10:8080)',
                        border: OutlineInputBorder(),
                      ),
                    ),
                    const SizedBox(height: 12),
                    TextField(
                      controller: _secretCtrl,
                      obscureText: true,
                      decoration: const InputDecoration(
                        labelText: 'Bootstrap secret',
                        border: OutlineInputBorder(),
                      ),
                    ),
                    const SizedBox(height: 12),
                    FilledButton(
                      onPressed: _login,
                      child: const Text('Authenticate'),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    }

    return Scaffold(
      appBar: AppBar(
        title: const Text('AEGIS AI'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _refreshAll,
            tooltip: 'Sync with Aegis Core',
          ),
          IconButton(
            icon: const Icon(Icons.logout),
            onPressed: _logout,
            tooltip: 'Sign out',
          ),
        ],
      ),
      body: Column(
        children: [
          if (!_gatewayOnline || _error != null || _loading)
            Container(
              width: double.infinity,
              color: AegisColors.slate,
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
              child: Text(
                !_gatewayOnline
                    ? 'Gateway disconnected — will resync on reconnect'
                    : _error ?? 'Syncing with Aegis Core...',
                style: TextStyle(
                  fontSize: 12,
                  color: !_gatewayOnline || _error != null
                      ? AegisColors.crimson
                      : AegisColors.cyan,
                ),
              ),
            ),
          Expanded(
            child: IndexedStack(
              index: _tabIndex,
              children: [
                _buildCommandTab(),
                _buildTasksTab(),
                _buildApprovalsTab(),
                _buildDevicesTab(),
              ],
            ),
          ),
        ],
      ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _tabIndex,
        onDestinationSelected: (i) => setState(() => _tabIndex = i),
        destinations: [
          const NavigationDestination(
            icon: Icon(Icons.chat_bubble_outline),
            label: 'Command',
          ),
          NavigationDestination(
            icon: const Icon(Icons.playlist_play),
            label: 'Tasks (${_tasks.length})',
          ),
          NavigationDestination(
            icon: const Icon(Icons.verified_user_outlined),
            label: 'Approvals (${_approvals.length})',
          ),
          NavigationDestination(
            icon: const Icon(Icons.devices),
            label: 'Devices (${_devices.length})',
          ),
        ],
      ),
    );
  }

  Widget _buildCommandTab() {
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.all(12),
          child: DropdownButtonFormField<String>(
            initialValue: _selectedDeviceId,
            decoration: const InputDecoration(
              labelText: 'Target device',
              border: OutlineInputBorder(),
            ),
            items: _devices
                .map(
                  (d) => DropdownMenuItem(
                    value: d.id,
                    child: Text('${d.name} (${d.platform} · ${d.status})'),
                  ),
                )
                .toList(),
            onChanged: (v) => setState(() => _selectedDeviceId = v),
          ),
        ),
        Expanded(
          child: _messages.isEmpty
              ? const Center(
                  child: Text(
                    'No messages yet.',
                    style: TextStyle(color: AegisColors.muted),
                  ),
                )
              : ListView.builder(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  itemCount: _messages.length,
                  itemBuilder: (_, i) {
                    final m = _messages[i];
                    return Card(
                      child: ListTile(
                        title: Text(
                          m.role.toUpperCase(),
                          style: TextStyle(
                            fontSize: 11,
                            color: m.role == 'assistant'
                                ? AegisColors.cyan
                                : AegisColors.muted,
                          ),
                        ),
                        subtitle: Text(m.content),
                      ),
                    );
                  },
                ),
        ),
        Padding(
          padding: const EdgeInsets.all(12),
          child: Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _chatCtrl,
                  decoration: const InputDecoration(
                    hintText: 'Command or question...',
                    border: OutlineInputBorder(),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              FilledButton(onPressed: _sendChat, child: const Text('Send')),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildTasksTab() {
    if (_tasks.isEmpty) {
      return const Center(
        child: Text(
          'No tasks recorded.',
          style: TextStyle(color: AegisColors.muted),
        ),
      );
    }
    return ListView.builder(
      padding: const EdgeInsets.all(12),
      itemCount: _tasks.length,
      itemBuilder: (_, i) {
        final t = _tasks[i];
        return Card(
          child: ListTile(
            title: Text(t.originalInstruction),
            subtitle: Text('${t.status} · ${t.progressSummary ?? ""}'),
            trailing: IconButton(
              icon: const Icon(Icons.cancel, color: AegisColors.crimson),
              onPressed: () async {
                await _api.cancelTask(t.id);
                await _refreshAll();
              },
            ),
          ),
        );
      },
    );
  }

  Widget _buildApprovalsTab() {
    if (_approvals.isEmpty) {
      return const Center(
        child: Text(
          'No pending approvals.',
          style: TextStyle(color: AegisColors.muted),
        ),
      );
    }
    return ListView.builder(
      padding: const EdgeInsets.all(12),
      itemCount: _approvals.length,
      itemBuilder: (_, i) {
        final a = _approvals[i];
        return Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  a.actionSummary,
                  style: const TextStyle(
                    fontWeight: FontWeight.bold,
                    color: AegisColors.amber,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  'Digest: ${a.actionDigest}',
                  style: const TextStyle(fontSize: 11, color: AegisColors.muted),
                ),
                const SizedBox(height: 10),
                Row(
                  children: [
                    FilledButton(
                      onPressed: () => _decideApproval(a, true),
                      child: const Text('Approve'),
                    ),
                    const SizedBox(width: 8),
                    OutlinedButton(
                      onPressed: () => _decideApproval(a, false),
                      child: const Text('Reject'),
                    ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
  }

  Widget _buildDevicesTab() {
    if (_devices.isEmpty) {
      return const Center(
        child: Text(
          'No registered devices.',
          style: TextStyle(color: AegisColors.muted),
        ),
      );
    }
    return ListView.builder(
      padding: const EdgeInsets.all(12),
      itemCount: _devices.length,
      itemBuilder: (_, i) {
        final d = _devices[i];
        return Card(
          child: ListTile(
            title: Text(d.name),
            subtitle: Text('${d.platform} · ${d.status} · v${d.agentVersion}'),
            trailing: d.status != 'REVOKED'
                ? TextButton(
                    onPressed: () async {
                      await _api.revokeDevice(d.id);
                      await _refreshAll();
                    },
                    child: const Text(
                      'Revoke',
                      style: TextStyle(color: AegisColors.crimson),
                    ),
                  )
                : null,
          ),
        );
      },
    );
  }
}
