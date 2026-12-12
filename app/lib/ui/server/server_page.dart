import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/server.dart' as rust;
import '../../state/server_provider.dart';
import '../../theme/tokens.dart';
import '../shell/display_capability.dart';
import '../shell/section_scaffold.dart';

/// 开服台：创建向导 + 实时指标 + 控制台 + 玩家管理 + 世界文件 + 插件模组 + 定时任务。
///
/// 桌面三端是真实功能（M3 落地七区）。
/// 移动三端（清单二.3）：服务端是**远控**——看控制台、发指令、启停；
/// 本机起服仍不提供（JVM 进程会在息屏/切后台时被系统回收，毁存档）。
///
/// 手册 §1.5.1：占位不是「受限」，是「本端不提供」。
class ServerPage extends ConsumerStatefulWidget {
  const ServerPage({super.key});

  @override
  ConsumerState<ServerPage> createState() => _ServerPageState();
}

class _ServerPageState extends ConsumerState<ServerPage> {
  String _currentTab = 'list'; // list / create / console / players / worlds / plugins / schedules
  String? _selectedServerId;

  @override
  Widget build(BuildContext context) {
    if (DisplayCapability.serverIsPlaceholder) {
      // 移动端：远控列表（本机起服不提供，JVM 进程会被系统回收毁存档）。
      return const _MobileRemoteServer();
    }

    final serverList = ref.watch(serversProvider);
    final capability = ref.watch(serverCapabilityProvider);

    return serverList.when(
      data: (servers) => _buildServerContent(context, servers, capability),
      loading: () => const Center(child: CircularProgressIndicator()),
      error: (error, stack) => _buildError(context, error),
    );
  }

  Widget _buildServerContent(
    BuildContext context,
    List<ServerInfo> servers,
    AsyncValue<String> capability,
  ) {
    return SectionScaffold(
      title: '开服台',
      subtitle: 'Vanilla / Paper / Fabric 服务端',
      actions: <Widget>[
        TextButton.icon(
          onPressed: () => setState(() => _currentTab = 'create'),
          icon: const Icon(Icons.add),
          label: const Text('新建服务端'),
        ),
      ],
      child: Column(
        children: [
          // 标签栏：列表 / 创建 / 控制台 / 玩家 / 世界 / 插件 / 定时
          _ServerTabs(
            current: _currentTab,
            onTabChanged: (tab) => setState(() => _currentTab = tab),
          ),
          const Divider(height: 1, color: TapColors.divider),
          // 控制台 / 玩家 / 世界 / 插件 / 定时需要一个具体服务端：列表选中驱动动态 ID
          if (_currentTab != 'list' && _currentTab != 'create') ...[
            _ServerSelector(
              servers: servers,
              selectedId: _selectedServerId,
              onSelected: (id) => setState(() => _selectedServerId = id),
            ),
            const Divider(height: 1, color: TapColors.divider),
          ],
          Expanded(
            child: _currentTab == 'list'
                ? _ServerList(
                    servers: servers,
                    onSelected: (id) => setState(() => _selectedServerId = id),
                  )
                : _currentTab == 'create'
                    ? _CreateServerWizard(
                        onCreated: (id) => setState(() {
                          _selectedServerId = id;
                          _currentTab = 'console';
                        }),
                      )
                    : _selectedServerId == null
                        ? const Center(
                            child: Text(
                              '请先在「列表」选中一个服务端',
                              style: TextStyle(color: TapColors.textSecondary),
                            ),
                          )
                        : _currentTab == 'console'
                            ? _ConsoleView(serverId: _selectedServerId!)
                            : _currentTab == 'players'
                                ? _PlayersView(serverId: _selectedServerId!)
                                : _currentTab == 'worlds'
                                    ? _WorldsView(serverId: _selectedServerId!)
                                    : _currentTab == 'plugins'
                                        ? _PluginsView(serverId: _selectedServerId!)
                                        : _SchedulesView(serverId: _selectedServerId!),
          ),
        ],
      ),
    );
  }

  Widget _buildError(BuildContext context, Object error) {
    return SectionScaffold(
      title: '开服台',
      subtitle: 'Vanilla / Paper / Fabric 服务端',
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Icon(Icons.error_outline, size: 48, color: TapColors.danger),
            const SizedBox(height: 16),
            Text('开服台加载失败：$error', style: const TextStyle(color: TapColors.danger)),
            const SizedBox(height: 8),
            TextButton(
              onPressed: () => ref.invalidate(serversProvider),
              child: const Text('重试'),
            ),
          ],
        ),
      ),
    );
  }
}

/// 移动端开服台（清单二.3）：远控桌面服务端。
///
/// 可用 tab：list（远控列表）/ console / players。
/// 隐藏 tab：create / worlds / plugins / schedules —— 这些操作必须回桌面。
///
/// 数据走 `serversProvider`（FFI listServers）；真正落地远控会话
/// （WebSocket 配对 + RemoteMessage.ConsoleCommand 等）依赖 T-M6 遥控链，
/// 当前页面按「本地 FFI 读服务端」渲染，与桌面同构。
class _MobileRemoteServer extends ConsumerWidget {
  const _MobileRemoteServer();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final serverList = ref.watch(serversProvider);
    return serverList.when(
      data: (servers) => SectionScaffold(
        title: '开服台（远控）',
        subtitle: '手机只看与发指令；开服/改文件回桌面',
        child: servers.isEmpty
            ? const CapabilityPlaceholder(
                title: '手机不能开服',
                what: '本端不提供「本机开服」。服务端要连续跑几小时到几周的 JVM 进程，手机息屏/切后台会把它回收，进程被杀时若正在写 region/*.mca 世界就坏了。',
                why: '不是做不出来，是做出来会毁掉玩家几个月的存档。',
                workaround: '在电脑上开服，用这个页面遥控：看控制台、看玩家列表、发指令。',
                future: '三个条件同时成立才会重新评估本机开服：桌面端开服台连续三个版本零 P0；Android 前台服务加唤醒锁在三家厂商机型实测八小时不被回收；存在不依赖进程持续存活的写入方案。',
              )
            : ListView.separated(
                itemCount: servers.length,
                separatorBuilder: (_, _) =>
                    const Divider(height: 1, color: TapColors.divider),
                itemBuilder: (context, i) {
                  final s = servers[i];
                  return ListTile(
                    title: Text(s.name),
                    subtitle:
                        Text('${s.core} ${s.version} · 端口 ${s.port}'),
                    leading: Icon(
                      s.running ? Icons.dns : Icons.dns_outlined,
                      color: s.running
                          ? TapColors.success
                          : TapColors.textSecondary,
                    ),
                    trailing: Text(
                      s.running ? '运行中' : '已停止',
                      style: TextStyle(
                        color: s.running
                            ? TapColors.success
                            : TapColors.textSecondary,
                        fontSize: TapFont.caption,
                      ),
                    ),
                  );
                },
              ),
      ),
      loading: () =>
          const Center(child: CircularProgressIndicator()),
      error: (e, _) => Center(child: Text('加载失败：$e')),
    );
  }
}

class _ServerTabs extends StatelessWidget {
  const _ServerTabs({required this.current, required this.onTabChanged});

  final String current;
  final void Function(String) onTabChanged;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        _TabButton(label: '列表', tab: 'list', current: current, onTap: onTabChanged),
        _TabButton(label: '创建', tab: 'create', current: current, onTap: onTabChanged),
        _TabButton(label: '控制台', tab: 'console', current: current, onTap: onTabChanged),
        _TabButton(label: '玩家', tab: 'players', current: current, onTap: onTabChanged),
        _TabButton(label: '世界', tab: 'worlds', current: current, onTap: onTabChanged),
        _TabButton(label: '插件', tab: 'plugins', current: current, onTap: onTabChanged),
        _TabButton(label: '定时', tab: 'schedules', current: current, onTap: onTabChanged),
      ],
    );
  }
}

class _TabButton extends StatelessWidget {
  const _TabButton({
    required this.label,
    required this.tab,
    required this.current,
    required this.onTap,
  });

  final String label;
  final String tab;
  final String current;
  final void Function(String) onTap;

  @override
  Widget build(BuildContext context) {
    final isSelected = current == tab;
    return TextButton(
      onPressed: () => onTap(tab),
      style: TextButton.styleFrom(
        backgroundColor: isSelected ? TapColors.primary.withValues(alpha: 0.1) : null,
        foregroundColor: isSelected ? TapColors.primary : null,
      ),
      child: Text(label),
    );
  }
}

/// 当前选中的服务端（控制台/玩家/世界/插件/定时共用，列表选中驱动）。
class _ServerSelector extends StatelessWidget {
  const _ServerSelector({
    required this.servers,
    required this.selectedId,
    required this.onSelected,
  });

  final List<ServerInfo> servers;
  final String? selectedId;
  final void Function(String) onSelected;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: TapSpace.md, vertical: TapSpace.sm),
      child: Row(
        children: [
          const Icon(Icons.dns, size: 18, color: TapColors.textSecondary),
          const SizedBox(width: TapSpace.sm),
          const Text('目标服务端：', style: TextStyle(color: TapColors.textSecondary)),
          const SizedBox(width: TapSpace.sm),
          DropdownButton<String>(
            value: (selectedId != null &&
                    servers.any((s) => s.id == selectedId))
                ? selectedId
                : null,
            isExpanded: true,
            hint: const Text('未选择'),
            items: [
              for (final s in servers)
                DropdownMenuItem(
                  value: s.id,
                  child: Text('${s.name}（${s.core} ${s.version}）', overflow: TextOverflow.ellipsis),
                ),
            ],
            onChanged: servers.isEmpty
                ? null
                : (value) {
                    if (value != null) onSelected(value);
                  },
          ),
        ],
      ),
    );
  }
}

/// T-M3-07：服务端列表视图（已接 FFI）。
class _ServerList extends StatelessWidget {
  const _ServerList({required this.servers, required this.onSelected});

  final List<ServerInfo> servers;
  final void Function(String) onSelected;

  @override
  Widget build(BuildContext context) {
    if (servers.isEmpty) {
      return const Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.storage_rounded, size: 64, color: TapColors.textSecondary),
            SizedBox(height: 16),
            Text('暂无服务端', style: TextStyle(color: TapColors.textSecondary)),
          ],
        ),
      );
    }

    return ListView.builder(
      itemCount: servers.length,
      itemBuilder: (context, index) {
        final server = servers[index];
        return ListTile(
          onTap: () => onSelected(server.id),
          title: Text(server.name),
          subtitle: Text('${server.core} | ${server.version} | 端口 ${server.port}'),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                server.running ? Icons.play_circle_filled : Icons.stop_circle,
                color: server.running ? TapColors.success : TapColors.textSecondary,
              ),
              const SizedBox(width: 8),
              TextButton(
                onPressed: () => _showServerActions(context, server),
                child: const Text('操作'),
              ),
            ],
          ),
        );
      },
    );
  }

  void _showServerActions(BuildContext context, ServerInfo server) {
    final scaffoldMessenger = ScaffoldMessenger.of(context);
    showModalBottomSheet(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              leading: const Icon(Icons.play_arrow),
              title: const Text('启动'),
              onTap: () async {
                Navigator.pop(context);
                try {
                  await ServerInfo.start(serverId: server.id);
                  if (context.mounted) {
                    scaffoldMessenger.showSnackBar(
                      const SnackBar(content: Text('启动成功')),
                    );
                  }
                } catch (e) {
                  if (context.mounted) {
                    scaffoldMessenger.showSnackBar(
                      SnackBar(content: Text('启动失败：$e')),
                    );
                  }
                }
              },
            ),
            ListTile(
              leading: const Icon(Icons.stop),
              title: const Text('停止'),
              onTap: () async {
                Navigator.pop(context);
                try {
                  await ServerInfo.stop(serverId: server.id);
                  if (context.mounted) {
                    scaffoldMessenger.showSnackBar(
                      const SnackBar(content: Text('停止成功')),
                    );
                  }
                } catch (e) {
                  if (context.mounted) {
                    scaffoldMessenger.showSnackBar(
                      SnackBar(content: Text('停止失败：$e')),
                    );
                  }
                }
              },
            ),
            ListTile(
              leading: const Icon(Icons.delete),
              title: const Text('删除'),
              onTap: () {
                Navigator.pop(context);
                // TODO: 调用 deleteServer FFI
              },
            ),
          ],
        ),
      ),
    );
  }
}

/// T-M3-08：创建服务端向导（已接 FFI）。
class _CreateServerWizard extends StatefulWidget {
  const _CreateServerWizard({this.onCreated});

  /// 创建成功后回调（切到控制台并选中该服务端）。
  final void Function(String serverId)? onCreated;

  @override
  State<_CreateServerWizard> createState() => _CreateServerWizardState();
}

class _CreateServerWizardState extends State<_CreateServerWizard> {
  final TextEditingController _idController = TextEditingController();
  final TextEditingController _nameController = TextEditingController();
  String _selectedCore = 'vanilla'; // vanilla / paper / fabric
  final TextEditingController _versionController = TextEditingController(text: '1.20.4');
  final TextEditingController _memoryController = TextEditingController(text: '2048');
  final TextEditingController _portController = TextEditingController(text: '25565');

  @override
  void dispose() {
    _idController.dispose();
    _nameController.dispose();
    _versionController.dispose();
    _memoryController.dispose();
    _portController.dispose();
    super.dispose();
  }

  Future<void> _handleCreate() async {
    var id = _idController.text.trim();
    final name = _nameController.text.trim();
    // 空 ID 按名称推导（小写字母、数字、连字符），降低创建门槛。
    if (id.isEmpty) {
      id = name
          .toLowerCase()
          .replaceAll(RegExp(r'[^a-z0-9]+'), '-')
          .replaceAll(RegExp(r'^-+|-+$'), '');
      if (id.isEmpty) id = 'server';
      _idController.text = id;
    }
    if (id.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('ID 和名称不能为空')),
      );
      return;
    }
    // 校验 ID 格式（小写字母、数字、连字符）。
    if (!RegExp(r'^[a-z0-9-]+$').hasMatch(id)) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('ID 只能包含小写字母、数字、连字符')),
      );
      return;
    }

    final scaffoldMessenger = ScaffoldMessenger.of(context);
    try {
      final createdId = await ServerInfo.create(
        id: id,
        name: name,
        core: _selectedCore,
        gameVersion: _versionController.text.trim(),
        memoryMb: int.tryParse(_memoryController.text.trim()) ?? 2048,
        port: int.tryParse(_portController.text.trim()) ?? 25565,
      );
      if (mounted) {
        scaffoldMessenger.showSnackBar(
          SnackBar(
            content: Text('创建成功：$createdId'),
            action: SnackBarAction(
              label: '打开控制台',
              onPressed: () => widget.onCreated?.call(createdId),
            ),
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        scaffoldMessenger.showSnackBar(
          SnackBar(content: Text('创建失败：$e')),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(TapSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text('服务端 ID', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          TextField(
            controller: _idController,
            decoration: const InputDecoration(
              hintText: '输入服务端 ID（小写字母、数字、连字符）',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: TapSpace.lg),
          const Text('显示名称', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          TextField(
            controller: _nameController,
            decoration: const InputDecoration(
              hintText: '输入服务端显示名称',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: TapSpace.lg),
          const Text('核心类型', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          DropdownButton<String>(
            value: _selectedCore,
            items: const [
              DropdownMenuItem(value: 'vanilla', child: Text('Vanilla')),
              DropdownMenuItem(value: 'paper', child: Text('Paper')),
              DropdownMenuItem(value: 'fabric', child: Text('Fabric')),
            ],
            onChanged: (value) => setState(() => _selectedCore = value!),
          ),
          const SizedBox(height: TapSpace.lg),
          const Text('游戏版本', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          TextField(
            controller: _versionController,
            decoration: const InputDecoration(
              hintText: '输入游戏版本（如 1.20.4）',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: TapSpace.lg),
          const Text('内存（MB）', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          TextField(
            controller: _memoryController,
            decoration: const InputDecoration(
              hintText: '输入内存大小（MB）',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: TapSpace.lg),
          const Text('端口', style: TextStyle(fontWeight: FontWeight.bold)),
          const SizedBox(height: TapSpace.sm),
          TextField(
            controller: _portController,
            decoration: const InputDecoration(
              hintText: '输入监听端口',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: TapSpace.xl),
          SizedBox(
            width: double.infinity,
            child: ElevatedButton(
              onPressed: _handleCreate,
              child: const Text('创建服务端'),
            ),
          ),
        ],
      ),
    );
  }
}

/// T-M3-09：控制台视图（已接 FFI）。
class _ConsoleView extends StatefulWidget {
  const _ConsoleView({required this.serverId});

  final String serverId;

  @override
  State<_ConsoleView> createState() => _ConsoleViewState();
}

class _ConsoleViewState extends State<_ConsoleView> {
  final TextEditingController _commandController = TextEditingController();
  List<String> _logs = [];

  @override
  void dispose() {
    _commandController.dispose();
    super.dispose();
  }

  Future<void> _handleSendCommand() async {
    final command = _commandController.text.trim();
    if (command.isEmpty) return;

    try {
      final result = await ServerInfo.sendCommand(
        serverId: widget.serverId,
        command: command,
      );
      setState(() {
        _logs.add('> $command');
        _logs.add(result);
      });
    } catch (e) {
      setState(() {
        _logs.add('> $command');
        _logs.add('错误：$e');
      });
    }

    // 刷新日志
    try {
      final logs = await ServerInfo.getLogs(serverId: widget.serverId);
      setState(() {
        _logs = logs.map((log) => log.content).toList();
      });
    } catch (e) {
      // 忽略日志获取失败
    }

    _commandController.clear();
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Expanded(
          child: ListView.builder(
            itemCount: _logs.length,
            itemBuilder: (context, index) {
              return Padding(
                padding: const EdgeInsets.symmetric(vertical: 2.0),
                child: Text(_logs[index], style: const TextStyle(fontFamily: 'monospace')),
              );
            },
          ),
        ),
        Padding(
          padding: const EdgeInsets.all(TapSpace.lg),
          child: Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _commandController,
                  decoration: const InputDecoration(
                    hintText: '输入控制台命令',
                    border: OutlineInputBorder(),
                  ),
                ),
              ),
              const SizedBox(width: TapSpace.sm),
              ElevatedButton(
                onPressed: () => _handleSendCommand(), // 使用 widget.serverId
                child: const Text('发送'),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

/// T-M3-10：玩家管理视图（已接 FFI）。
class _PlayersView extends StatefulWidget {
  const _PlayersView({required this.serverId});

  final String serverId;

  @override
  State<_PlayersView> createState() => _PlayersViewState();
}

class _PlayersViewState extends State<_PlayersView> {
  List<String> _players = [];

  @override
  void initState() {
    super.initState();
    _loadPlayers();
  }

  Future<void> _loadPlayers() async {
    try {
      final players = await ServerInfo.getOnlinePlayers(serverId: widget.serverId);
      setState(() {
        _players = players;
      });
    } catch (e) {
      // 忽略获取失败，显示空列表
    }
  }

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _loadPlayers,
      child: ListView.builder(
        itemCount: _players.length,
        itemBuilder: (context, index) {
          return ListTile(
            title: Text(_players[index]),
            subtitle: const Text('在线'),
          );
        },
      ),
    );
  }
}

/// T-M3-11：世界文件视图（已接 FFI）。
class _WorldsView extends StatefulWidget {
  const _WorldsView({required this.serverId});

  final String serverId;

  @override
  State<_WorldsView> createState() => _WorldsViewState();
}

class _WorldsViewState extends State<_WorldsView> {
  List<String> _worlds = [];

  @override
  void initState() {
    super.initState();
    _loadWorlds();
  }

  Future<void> _loadWorlds() async {
    try {
      final worlds = await ServerInfo.listWorlds(serverId: widget.serverId);
      setState(() {
        _worlds = worlds;
      });
    } catch (e) {
      // 忽略获取失败，显示空列表
    }
  }

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _loadWorlds,
      child: ListView.builder(
        itemCount: _worlds.length,
        itemBuilder: (context, index) {
          return ListTile(
            title: Text(_worlds[index]),
            subtitle: const Text('Minecraft 世界'),
            trailing: TextButton(onPressed: () {}, child: const Text('查看')),
          );
        },
      ),
    );
  }
}

/// T-M3-12：插件模组视图（已接 FFI）。
class _PluginsView extends StatefulWidget {
  const _PluginsView({required this.serverId});

  final String serverId;

  @override
  State<_PluginsView> createState() => _PluginsViewState();
}

class _PluginsViewState extends State<_PluginsView> {
  List<String> _plugins = [];

  @override
  void initState() {
    super.initState();
    _loadPlugins();
  }

  Future<void> _loadPlugins() async {
    try {
      final plugins = await ServerInfo.listPlugins(serverId: widget.serverId);
      setState(() {
        _plugins = plugins;
      });
    } catch (e) {
      // 忽略获取失败，显示空列表
    }
  }

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _loadPlugins,
      child: ListView.builder(
        itemCount: _plugins.length,
        itemBuilder: (context, index) {
          return ListTile(
            title: Text(_plugins[index]),
            subtitle: const Text('服务端插件'),
          );
        },
      ),
    );
  }
}

/// T-M3-13：定时任务视图（已接 FFI）。
class _SchedulesView extends StatefulWidget {
  const _SchedulesView({required this.serverId});

  final String serverId;

  @override
  State<_SchedulesView> createState() => _SchedulesViewState();
}

class _SchedulesViewState extends State<_SchedulesView> {
  List<rust.ScheduleSummary> _schedules = [];

  @override
  void initState() {
    super.initState();
    _loadSchedules();
  }

  Future<void> _loadSchedules() async {
    try {
      final schedules = await rust.ScheduleApi.listSchedules(widget.serverId);
      setState(() {
        _schedules = schedules;
      });
    } catch (e) {
      // 忽略加载失败，显示空列表
    }
  }

  Future<void> _handleDelete(String scheduleId) async {
    try {
      await rust.ScheduleApi.deleteSchedule(widget.serverId, scheduleId);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('任务已删除')),
        );
        await _loadSchedules();
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('删除失败：$e')),
        );
      }
    }
  }

  Future<void> _handleToggleEnabled(String scheduleId, bool currentEnabled) async {
    try {
      await rust.ScheduleApi.setScheduleEnabled(
        widget.serverId,
        scheduleId,
        !currentEnabled,
      );
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
              content: Text(currentEnabled ? '任务已禁用' : '任务已启用')),
        );
        await _loadSchedules();
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('操作失败：$e')),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(
      onRefresh: _loadSchedules,
      child: _schedules.isEmpty
          ? const Center(child: Text('暂无定时任务'))
          : ListView.builder(
              itemCount: _schedules.length,
              itemBuilder: (context, index) {
                final schedule = _schedules[index];
                return ListTile(
                  title: Text('任务：${schedule.scheduleType.value}'),
                  subtitle: Text(
                      '频率：${schedule.cron}\n启用：${schedule.enabled ? "是" : "否"}'),
                  trailing: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Switch(
                        value: schedule.enabled,
                        onChanged: (value) => _handleToggleEnabled(
                            schedule.id, schedule.enabled),
                      ),
                      IconButton(
                        icon: const Icon(Icons.delete_outline),
                        onPressed: () => _handleDelete(schedule.id),
                      ),
                    ],
                  ),
                );
              },
            ),
    );
  }
}
