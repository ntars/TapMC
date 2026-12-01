import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/server_provider.dart';
import '../../theme/tokens.dart';
import '../shell/display_capability.dart';
import '../shell/section_scaffold.dart';

/// 开服台：创建向导 + 实时指标 + 控制台 + 玩家管理 + 世界文件 + 插件模组 + 定时任务。
///
/// 桌面三端是真实功能（M3 落地七区），移动三端是**占位页**。
///
/// 手册 §1.5.1：占位不是「受限」，是「本端不提供」。
class ServerPage extends ConsumerStatefulWidget {
  const ServerPage({super.key});

  @override
  ConsumerState<ServerPage> createState() => _ServerPageState();
}

class _ServerPageState extends ConsumerState<ServerPage> {
  String _currentTab = 'list'; // list / create / console / players / worlds / plugins / schedules

  @override
  Widget build(BuildContext context) {
    if (DisplayCapability.serverIsPlaceholder) {
      return const _ServerPlaceholder();
    }

    final serverList = ref.watch(serversProvider);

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
          Expanded(
            child: _currentTab == 'list'
                ? _ServerList(servers: serverList)
                : _currentTab == 'create'
                    ? const _CreateServerWizard()
                    : _currentTab == 'console'
                        ? const _ConsoleView()
                        : _currentTab == 'players'
                            ? const _PlayersView()
                            : _currentTab == 'worlds'
                                ? const _WorldsView()
                                : _currentTab == 'plugins'
                                    ? const _PluginsView()
                                    : const _SchedulesView(),
          ),
        ],
      ),
    );
  }
}

/// 移动端占位：手机不能开服。
class _ServerPlaceholder extends StatelessWidget {
  const _ServerPlaceholder();

  @override
  Widget build(BuildContext context) {
    return SectionScaffold(
      title: '开服台',
      subtitle: 'Vanilla / Paper / Fabric 服务端',
      child: CapabilityPlaceholder(
        title: '手机不能开服',
        what: '本端不提供「开服台」。手机可以下载、装模组、启动游戏、遥控别的机器开服，但不能在本机起服务端。',
        why: '服务端是一个要连续跑几小时到几周的 JVM 进程。手机会在息屏、切后台、内存吃紧时把它回收掉；进程被杀的那一刻如果正在写 region/*.mca，这个世界就坏了。不是做不出来——是做出来会毁掉玩家几个月的存档。',
        workaround: '在电脑上开服，用手机遥控：看控制台、看玩家列表、发指令、改配置，和坐在电脑前能做的一样。',
        future: '三个条件同时成立才会重新评估：一，桌面端开服台连续三个发布版本零 P0；二，Android 前台服务加唤醒锁在至少三家厂商的机型上实测连续八小时不被回收；三，存在不依赖「进程持续存活」的写入方案（先写临时目录，再原子替换到正式存档）。任何一条不成立，就继续占位。',
      ),
    );
  }
}

/// 标签栏：列表 / 创建 / 控制台 / 玩家 / 世界 / 插件 / 定时任务。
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
    final bool isActive = current == tab;
    return TextButton(
      onPressed: () => onTap(tab),
      style: TextButton.styleFrom(
        backgroundColor: isActive ? TapColors.surfaceAlt : Colors.transparent,
      ),
      child: Text(
        label,
        style: TextStyle(
          color: isActive ? TapColors.primary : TapColors.textSecondary,
          fontWeight: isActive ? FontWeight.w600 : FontWeight.normal,
        ),
      ),
    );
  }
}

/// 服务端列表。
class _ServerList extends StatelessWidget {
  const _ServerList({required this.servers});

  final AsyncValue<List<ServerInfo>> servers;

  @override
  Widget build(BuildContext context) {
    return servers.when(
      data: (list) => list.isEmpty
          ? EmptyHint(
              icon: Icons.dns_outlined,
              message: '没有服务端。\n点击「新建服务端」开始创建。',
            )
          : ListView.builder(
              itemCount: list.length,
              itemBuilder: (context, index) {
                final server = list[index];
                return ServerCard(
                  info: server,
                  onManage: () {}, // TODO: 打开管理视图
                );
              },
            ),
      loading: () => const Center(child: CircularProgressIndicator()),
      error: (e, _) => Center(
        child: Text('加载失败：$e', style: TextStyle(color: TapColors.danger)),
      ),
    );
  }
}

/// 服务端卡片。
class ServerCard extends StatelessWidget {
  const ServerCard({super.key, required this.info, required this.onManage});

  final ServerInfo info;
  final VoidCallback onManage;

  @override
  Widget build(BuildContext context) {
    return Card(
      margin: const EdgeInsets.symmetric(horizontal: TapSpace.lg, vertical: TapSpace.xs),
      child: ListTile(
        title: Text(info.name),
        subtitle: Text('${info.core} ${info.version} | 端口 ${info.port}'),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              info.running ? Icons.play_circle_filled : Icons.stop_circle,
              color: info.running ? TapColors.success : TapColors.textSecondary,
            ),
            const SizedBox(width: TapSpace.sm),
            TextButton(onPressed: onManage, child: const Text('管理')),
          ],
        ),
      ),
    );
  }
}

/// T-M3-07：服务端创建向导。
class _CreateServerWizard extends StatefulWidget {
  const _CreateServerWizard();

  @override
  State<_CreateServerWizard> createState() => _CreateServerWizardState();
}

class _CreateServerWizardState extends State<_CreateServerWizard> {
  int _step = 0; // 0: 核心选择，1: 版本，2: 内存/端口，3: EULA
  final TextEditingController _nameController = TextEditingController();
  String? _selectedCore;
  String? _selectedVersion;
  int _memoryMb = 1024;
  int _port = 25565;
  bool _eulaAccepted = false;

  final List<String> cores = ['Vanilla', 'Paper', 'Fabric'];
  final List<String> versions = ['1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  void _nextStep() {
    if (_step < 3) setState(() => _step++);
  }

  void _prevStep() {
    if (_step > 0) setState(() => _step--);
  }

  Future<void> _createServer() async {
    // TODO: 调用 FFI 创建服务端
    if (mounted) {
      setState(() => _step = 0);
      _nameController.clear();
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('服务端创建成功（占位）')),
      );
    }
  }

  @override
  void dispose() {
    _nameController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(TapSpace.xl),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('步骤 ${_step + 1}/4', style: const TextStyle(color: TapColors.textSecondary)),
          const SizedBox(height: TapSpace.lg),
          Expanded(
            child: _step == 0
                ? _CoreSelectionStep(cores: cores, selected: _selectedCore)
                : _step == 1
                    ? _VersionStep(versions: versions, selected: _selectedVersion)
                    : _step == 2
                        ? _ConfigStep(
                            memoryMb: _memoryMb,
                            port: _port,
                            onMemoryChanged: (v) => setState(() => _memoryMb = v),
                            onPortChanged: (v) => setState(() => _port = v),
                          )
                        : _EULAStep(accepted: _eulaAccepted, onAcceptChanged: (v) => setState(() => _eulaAccepted = v)),
          ),
          const SizedBox(height: TapSpace.lg),
          Row(
            children: [
              if (_step > 0) TextButton(onPressed: _prevStep, child: const Text('上一步')),
              const Spacer(),
              if (_step < 3)
                FilledButton(onPressed: _nextStep, child: const Text('下一步'))
              else
                FilledButton(
                  onPressed: _eulaAccepted ? _createServer : null,
                  child: const Text('创建'),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

class _CoreSelectionStep extends StatelessWidget {
  const _CoreSelectionStep({required this.cores, required this.selected});

  final List<String> cores;
  final String? selected;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text('选择核心', style: TextStyle(fontWeight: FontWeight.bold)),
        const SizedBox(height: TapSpace.md),
        ...cores.map((core) => RadioListTile<String>(
              title: Text(core),
              value: core,
              groupValue: selected,
            )), // TODO: 父组件管理选中状态，子组件只展示
      ],
    );
  }
}

class _VersionStep extends StatelessWidget {
  const _VersionStep({required this.versions, required this.selected});

  final List<String> versions;
  final String? selected;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text('选择版本', style: TextStyle(fontWeight: FontWeight.bold)),
        const SizedBox(height: TapSpace.md),
        ...versions.map((v) => RadioListTile<String>(
              title: Text(v),
              value: v,
              groupValue: selected,
            )), // TODO: 父组件管理选中状态，子组件只展示
      ],
    );
  }
}

class _ConfigStep extends StatelessWidget {
  const _ConfigStep({
    required this.memoryMb,
    required this.port,
    required this.onMemoryChanged,
    required this.onPortChanged,
  });

  final int memoryMb;
  final int port;
  final void Function(int) onMemoryChanged;
  final void Function(int) onPortChanged;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text('内存与端口', style: TextStyle(fontWeight: FontWeight.bold)),
        const SizedBox(height: TapSpace.md),
        TextField(
          decoration: const InputDecoration(labelText: '内存 (MB)'),
          keyboardType: TextInputType.number,
          onChanged: (v) => onMemoryChanged(int.tryParse(v) ?? 1024),
        ),
        const SizedBox(height: TapSpace.md),
        TextField(
          decoration: const InputDecoration(labelText: '端口'),
          keyboardType: TextInputType.number,
          onChanged: (v) => onPortChanged(int.tryParse(v) ?? 25565),
        ),
      ],
    );
  }
}

class _EULAStep extends StatelessWidget {
  const _EULAStep({required this.accepted, required this.onAcceptChanged});

  final bool accepted;
  final void Function(bool) onAcceptChanged;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text('EULA 协议', style: TextStyle(fontWeight: FontWeight.bold)),
        const SizedBox(height: TapSpace.md),
        const Text(
          'Minecraft EULA 要求服务器运营者获得 Mojang 授权。'
          '请阅读并同意协议以继续创建服务端。',
        ),
        const SizedBox(height: TapSpace.md),
        CheckboxListTile(
          title: const Text('我同意 Minecraft EULA'),
          value: accepted,
          onChanged: (v) => onAcceptChanged(v ?? false),
        ),
      ],
    );
  }
}

/// T-M3-08：控制台视图。
class _ConsoleView extends StatelessWidget {
  const _ConsoleView();

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(TapSpace.lg),
      child: Column(
        children: [
          Expanded(
            child: ListView.builder(
              itemCount: 20, // TODO: 真实日志条数
              itemBuilder: (context, index) {
                return Text('[INFO] 日志条目 $index（占位）');
              },
            ),
          ),
          const Divider(),
          Row(
            children: [
              Expanded(
                child: TextField(
                  decoration: const InputDecoration(labelText: '输入命令'),
                ),
              ),
              const SizedBox(width: TapSpace.sm),
              FilledButton(onPressed: () {}, child: const Text('发送')),
            ],
          ),
        ],
      ),
    );
  }
}

/// T-M3-10：玩家管理视图。
class _PlayersView extends StatelessWidget {
  const _PlayersView();

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      itemCount: 5, // TODO: 真实玩家数
      itemBuilder: (context, index) {
        return ListTile(
          title: Text('玩家 ${index + 1}（占位）'),
          subtitle: const Text('在线'),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextButton(onPressed: () {}, child: const Text('踢出')),
              TextButton(onPressed: () {}, child: const Text('封禁')),
            ],
          ),
        );
      },
    );
  }
}

/// T-M3-11：世界文件管理视图。
class _WorldsView extends StatelessWidget {
  const _WorldsView();

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      itemCount: 3, // TODO: 真实世界数
      itemBuilder: (context, index) {
        return ListTile(
          title: Text('世界 ${index + 1}（占位）'),
          subtitle: const Text('大小：0 MB | 最后修改：—'),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextButton(onPressed: () {}, child: const Text('备份')),
              TextButton(onPressed: () {}, child: const Text('恢复')),
            ],
          ),
        );
      },
    );
  }
}

/// T-M3-12：插件模组管理视图。
class _PluginsView extends StatelessWidget {
  const _PluginsView();

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      itemCount: 10, // TODO: 真实插件数
      itemBuilder: (context, index) {
        return ListTile(
          title: Text('插件 ${index + 1}（占位）'),
          subtitle: const Text('版本：1.0.0'),
          trailing: Switch(value: true, onChanged: (v) {}), // TODO: 启停
        );
      },
    );
  }
}

/// T-M3-13：定时任务视图。
class _SchedulesView extends StatelessWidget {
  const _SchedulesView();

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      itemCount: 5, // TODO: 真实任务数
      itemBuilder: (context, index) {
        return ListTile(
          title: Text('任务 ${index + 1}（占位）'),
          subtitle: const Text('类型：重启 | 频率：每天'),
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextButton(onPressed: () {}, child: const Text('编辑')),
              TextButton(onPressed: () {}, child: const Text('删除')),
            ],
          ),
        );
      },
    );
  }
}
