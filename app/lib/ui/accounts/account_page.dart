import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/auth.dart' as auth;
import '../shell/section_scaffold.dart';
import '../../theme/tokens.dart';

/// 账户页：列出所有账户、离线登录、微软设备码登录、第三方认证服登录。
///
/// 判据：「微软登录能成功启动」——这里先做 UI 层，确保设备码流程完整。
class AccountPage extends ConsumerStatefulWidget {
  const AccountPage({super.key});

  @override
  ConsumerState<AccountPage> createState() => _AccountPageState();
}

class _AccountPageState extends ConsumerState<AccountPage> {
  List<auth.AccountRow> _accounts = [];
  bool _loading = true;
  String? _error;

  // 离线登录表单
  final TextEditingController _offlineNameController = TextEditingController();

  // 微软设备码流程状态
  auth.DeviceCodeRow? _deviceCode;
  bool _polling = false;
  Timer? _pollTimer;

  // Yggdrasil 表单
  final TextEditingController _yggServerController = TextEditingController();
  final TextEditingController _yggUserController = TextEditingController();
  final TextEditingController _yggPassController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _loadAccounts();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    _offlineNameController.dispose();
    _yggServerController.dispose();
    _yggUserController.dispose();
    _yggPassController.dispose();
    super.dispose();
  }

  Future<void> _loadAccounts() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final list = await auth.accountsList();
      setState(() {
        _accounts = list;
        _loading = false;
      });
    } catch (e) {
      setState(() {
        _error = '加载账户失败：$e';
        _loading = false;
      });
    }
  }

  /// 离线登录：输入用户名，调用 FFI。
  Future<void> _handleOfflineLogin() async {
    final name = _offlineNameController.text.trim();
    if (name.isEmpty) return;
    try {
      await auth.authLoginOffline(name: name);
      _offlineNameController.clear();
      await _loadAccounts();
    } catch (e) {
      setState(() => _error = '离线登录失败：$e');
    }
  }

  /// 微软设备码第 1 步：申请设备码。
  Future<void> _handleDeviceStart() async {
    try {
      final dc = await auth.authDeviceStart();
      setState(() => _deviceCode = dc);
      // 开始轮询
      _startPolling(dc.deviceCode, dc.interval.toInt());
    } catch (e) {
      setState(() => _error = '申请设备码失败：$e');
    }
  }

  /// 轮询微软设备码。
  void _startPolling(String deviceCode, int intervalSeconds) {
    _pollTimer?.cancel();
    setState(() => _polling = true);

    _pollTimer = Timer.periodic(
      Duration(seconds: intervalSeconds),
      (_) async {
        try {
          final poll = await auth.authDevicePoll(deviceCode: deviceCode);
          setState(() {
            switch (poll.kind) {
              case auth.PollKind.authorized:
                _deviceCode = null;
                _polling = false;
                _loadAccounts(); // 登录成功，刷新列表
              case auth.PollKind.pending:
                break; // 继续轮询
              case auth.PollKind.slowDown:
                setState(() => _error = '轮询太快，稍后再试');
              case auth.PollKind.declined:
                setState(() {
                  _deviceCode = null;
                  _polling = false;
                  _error = '你拒绝了授权';
                });
              case auth.PollKind.expired:
                setState(() {
                  _deviceCode = null;
                  _polling = false;
                  _error = '验证码过期了，重新开始';
                });
            }
          });
        } catch (e) {
          setState(() {
            _polling = false;
            _error = '轮询失败：$e';
          });
        }
      },
    );
  }

  /// Yggdrasil 登录。
  Future<void> _handleYggdrasilLogin() async {
    final server = _yggServerController.text.trim();
    final user = _yggUserController.text.trim();
    final pass = _yggPassController.text.trim();
    if (server.isEmpty || user.isEmpty || pass.isEmpty) return;
    try {
      await auth.authLoginYggdrasil(
        server: server,
        username: user,
        password: pass,
      );
      _yggServerController.clear();
      _yggUserController.clear();
      _yggPassController.clear();
      await _loadAccounts();
    } catch (e) {
      setState(() => _error = '第三方登录失败：$e');
    }
  }

  /// 删除账户。
  Future<void> _handleDelete(String id) async {
    try {
      await auth.authRemove(id: id);
      await _loadAccounts();
    } catch (e) {
      setState(() => _error = '删除失败：$e');
    }
  }

  /// 设为当前账户。
  Future<void> _handleSetCurrent(String id) async {
    try {
      await auth.authSetCurrent(id: id);
      await _loadAccounts();
    } catch (e) {
      setState(() => _error = '设置当前账户失败：$e');
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SectionScaffold(
        title: '账户',
        subtitle: '微软正版 / 离线 / 第三方认证服',
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _loadAccounts,
          ),
        ],
        child: Column(
          children: [
            if (_loading) const Center(child: CircularProgressIndicator()),
            if (_error != null)
              Padding(
                padding: const EdgeInsets.all(TapSpace.lg),
                child: Text(_error!, style: const TextStyle(color: TapColors.danger)),
              ),
            if (!_loading && _accounts.isEmpty)
              const Padding(
                padding: EdgeInsets.all(TapSpace.lg),
                child: Text('暂无账户，点击下方按钮添加'),
              ),
            if (!_loading)
              ..._accounts.map(
                (acc) => AccountCard(
                  account: acc,
                  onDelete: () => _handleDelete(acc.id),
                  onSetCurrent: () => _handleSetCurrent(acc.id),
                ),
              ),
            const Divider(),
            // 离线登录区
            _Group(title: '离线登录', children: [
              Row(
                children: [
                  Expanded(
                    child: TextField(
                      controller: _offlineNameController,
                      decoration: const InputDecoration(
                        labelText: '用户名',
                        border: OutlineInputBorder(),
                      ),
                    ),
                  ),
                  const SizedBox(width: TapSpace.sm),
                  FilledButton(onPressed: _handleOfflineLogin, child: const Text('登录')),
                ],
              ),
            ]),
            const Divider(),
            // 微软设备码登录区
            _Group(title: '微软正版登录', children: [
              if (_deviceCode != null) ...[
                Text('请在浏览器打开 ${_deviceCode!.verificationUri}'),
                Text('输入代码：${_deviceCode!.userCode}'),
                Text('有效期：${_deviceCode!.expiresIn} 秒'),
                if (_polling) const Padding(
                  padding: EdgeInsets.all(TapSpace.md),
                  child: CircularProgressIndicator(),
                ),
              ] else ...[
                FilledButton(onPressed: _handleDeviceStart, child: const Text('申请设备码')),
              ],
            ]),
            const Divider(),
            // Yggdrasil 登录区
            _Group(title: '第三方认证服', children: [
              TextField(
                controller: _yggServerController,
                decoration: const InputDecoration(labelText: '服务器地址'),
              ),
              TextField(
                controller: _yggUserController,
                decoration: const InputDecoration(labelText: '用户名'),
              ),
              TextField(
                controller: _yggPassController,
                decoration: const InputDecoration(labelText: '密码'),
                obscureText: true,
              ),
              const SizedBox(height: TapSpace.sm),
              FilledButton(onPressed: _handleYggdrasilLogin, child: const Text('登录')),
            ]),
          ],
        ),
      ),
    );
  }
}

/// 账户卡片。
class AccountCard extends StatelessWidget {
  const AccountCard({
    super.key,
    required this.account,
    required this.onDelete,
    required this.onSetCurrent,
  });

  final auth.AccountRow account;
  final VoidCallback onDelete;
  final VoidCallback onSetCurrent;

  @override
  Widget build(BuildContext context) {
    return Card(
      margin: const EdgeInsets.symmetric(horizontal: TapSpace.lg, vertical: TapSpace.xs),
      child: ListTile(
        title: Text(account.name),
        subtitle: Text('${account.kind} | ${account.uuid}'),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (!account.current)
              TextButton(onPressed: onSetCurrent, child: const Text('设为当前')),
            if (account.current) const Icon(Icons.check_circle, color: TapColors.success),
            TextButton(onPressed: onDelete, child: const Text('删除')),
          ],
        ),
      ),
    );
  }
}

/// 分组容器。
class _Group extends StatelessWidget {
  const _Group({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(TapSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(title, style: const TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          ...children,
        ],
      ),
    );
  }
}
