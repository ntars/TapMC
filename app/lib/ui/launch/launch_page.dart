import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/game.dart';
import '../../rust/api/instance.dart';
import '../../state/game_provider.dart';
import '../../theme/tokens.dart';
import '../shell/app_shell.dart';
import '../shell/section_scaffold.dart';
import 'instance_dialogs.dart';
import 'new_instance_dialog.dart';

/// 启动页：左栏实例列表，右栏详情 + 日志。
///
/// 数据全部来自 Rust 侧（`tapmc_install` 扫磁盘、`tapmc_launch` 起进程），
/// 这里只做投影与交互。M3 之前这里是假卡片，现在是真的能点。
class LaunchPage extends ConsumerWidget {
  const LaunchPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AsyncValue<List<InstanceSummary>> instances = ref.watch(
      instancesProvider,
    );
    final Set<String> running = ref.watch(runningProvider);
    final String? selected = ref.watch(selectedIdProvider);

    return SectionScaffold(
      title: '启动',
      subtitle: instances.when(
        data: (List<InstanceSummary> list) =>
            '${list.length} 个实例 · ${running.length} 个在跑',
        loading: () => '正在读取实例…',
        error: (Object error, StackTrace _) => '读取实例失败',
      ),
      actions: <Widget>[
        IconButton(
          tooltip: '刷新',
          onPressed: () {
            ref.invalidate(instancesProvider);
            ref.read(runningProvider.notifier).refresh();
          },
          icon: const Icon(Icons.refresh),
        ),
        const SizedBox(width: TapSpace.sm),
        FilledButton.icon(
          onPressed: () => showNewInstanceDialog(context, ref),
          icon: const Icon(Icons.add),
          label: const Text('新建'),
        ),
        const SizedBox(width: TapSpace.md),
        const ShellStatusBar(),
      ],
      child: switch (instances) {
        AsyncValue<List<InstanceSummary>>(
          :final List<InstanceSummary> value?,
        ) =>
          _Body(instances: value, running: running, selected: selected),
        AsyncValue<List<InstanceSummary>>(error: final Object error?) =>
          EmptyHint(icon: Icons.error_outline, message: '读不到实例列表：\n$error'),
        _ => const Center(child: CircularProgressIndicator()),
      },
    );
  }
}

class _Body extends ConsumerWidget {
  const _Body({
    required this.instances,
    required this.running,
    required this.selected,
  });

  final List<InstanceSummary> instances;
  final Set<String> running;
  final String? selected;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (instances.isEmpty) {
      return const EmptyHint(
        icon: Icons.sports_esports_outlined,
        message: '还没有实例。\n点右上角「新建」装一个——原版、Fabric、Forge 都行。',
      );
    }
    // 选中的实例可能被删了：退回到第一个，避免右栏空着。
    InstanceSummary current = instances.first;
    for (final InstanceSummary item in instances) {
      if (item.id == selected) {
        current = item;
        break;
      }
    }

    final Widget list = ListView.separated(
      itemCount: instances.length,
      separatorBuilder: (BuildContext _, int _) =>
          const SizedBox(height: TapSpace.sm),
      itemBuilder: (BuildContext context, int index) {
        final InstanceSummary item = instances[index];
        return _InstanceTile(
          instance: item,
          selected: item.id == current.id,
          running: running.contains(item.id),
        );
      },
    );

    // 窄屏（手机）不分左右两栏：300dp 的列表 + 详情在 390dp 上必然溢出。
    // 改成「列表在上、详情在下」，两边都是滚动容器。
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth < 720) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              SizedBox(height: 190, child: list),
              const SizedBox(height: TapSpace.md),
              Expanded(
                child: _Detail(
                  instance: current,
                  running: running.contains(current.id),
                ),
              ),
            ],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            SizedBox(width: 300, child: list),
            const SizedBox(width: TapSpace.lg),
            const VerticalDivider(width: 1),
            const SizedBox(width: TapSpace.lg),
            Expanded(
              child: _Detail(
                instance: current,
                running: running.contains(current.id),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _InstanceTile extends ConsumerWidget {
  const _InstanceTile({
    required this.instance,
    required this.selected,
    required this.running,
  });

  final InstanceSummary instance;
  final bool selected;
  final bool running;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final String loader = instance.loaderVersion == null
        ? instance.loader
        : '${instance.loader} ${instance.loaderVersion}';
    return Material(
      color: selected ? TapColors.surfaceRaised : Colors.transparent,
      borderRadius: BorderRadius.circular(TapRadius.md),
      child: InkWell(
        borderRadius: BorderRadius.circular(TapRadius.md),
        onTap: () => ref.read(selectedIdProvider.notifier).select(instance.id),
        child: Padding(
          padding: const EdgeInsets.all(TapSpace.md),
          child: Row(
            children: <Widget>[
              _StatusDot(running: running),
              const SizedBox(width: TapSpace.sm),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      instance.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: TapFont.body,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      '${instance.gameVersion} · $loader',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: TapFont.caption,
                        color: TapColors.textSecondary,
                      ),
                    ),
                  ],
                ),
              ),
              if (instance.modCount > 0)
                Text(
                  '${instance.modCount} mod',
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textTertiary,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _StatusDot extends StatelessWidget {
  const _StatusDot({required this.running});

  final bool running;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 8,
      height: 8,
      decoration: BoxDecoration(
        color: running ? TapColors.success : TapColors.textTertiary,
        shape: BoxShape.circle,
      ),
    );
  }
}

class _Detail extends ConsumerWidget {
  const _Detail({required this.instance, required this.running});

  final InstanceSummary instance;
  final bool running;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Text(instance.name, style: Theme.of(context).textTheme.titleLarge),
        const SizedBox(height: TapSpace.xs),
        Wrap(
          spacing: TapSpace.lg,
          runSpacing: TapSpace.xs,
          children: <Widget>[
            _Meta(label: '版本', value: instance.gameVersion),
            _Meta(label: '加载器', value: instance.loader),
            if (instance.loaderVersion != null)
              _Meta(label: '加载器版本', value: instance.loaderVersion!),
            _Meta(
              label: '内存',
              value: instance.memoryAuto ? '自动' : '${instance.memoryMb} MB',
            ),
            _Meta(label: '模组', value: '${instance.modCount}'),
          ],
        ),
        const SizedBox(height: TapSpace.md),
        Wrap(
          spacing: TapSpace.sm,
          runSpacing: TapSpace.sm,
          children: <Widget>[
            if (running)
              OutlinedButton.icon(
                onPressed: () => _stop(context, ref),
                icon: const Icon(Icons.stop_circle_outlined),
                label: const Text('停止'),
              )
            else
              FilledButton.icon(
                onPressed: () => _launch(context, ref),
                icon: const Icon(Icons.play_arrow),
                label: const Text('启动'),
              ),
            OutlinedButton.icon(
              onPressed: () => showEditInstanceDialog(context, ref, instance),
              icon: const Icon(Icons.edit_outlined),
              label: const Text('编辑'),
            ),
            OutlinedButton.icon(
              onPressed: () => _delete(context, ref),
              icon: const Icon(Icons.delete_outline),
              label: const Text('删除'),
            ),
          ],
        ),
        const SizedBox(height: TapSpace.lg),
        const Text(
          '日志',
          style: TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.textSecondary,
          ),
        ),
        const SizedBox(height: TapSpace.xs),
        const Expanded(child: _LogPanel()),
      ],
    );
  }

  Future<void> _launch(BuildContext context, WidgetRef ref) async {
    final ScaffoldMessengerState messenger = ScaffoldMessenger.of(context);
    ref.read(runningProvider.notifier).markRunning(instance.id, running: true);
    try {
      final int code = await ref
          .read(gameLogProvider.notifier)
          .attach(instance.id);
      // 列表要重扫：`lastPlayedAt` 变了，排序也该跟着变。
      ref.invalidate(instancesProvider);
      if (code != 0 && context.mounted) {
        messenger.showSnackBar(
          SnackBar(content: Text('游戏以退出码 $code 结束，看日志里的 ERROR 行')),
        );
      }
    } catch (error) {
      if (context.mounted) {
        messenger.showSnackBar(SnackBar(content: Text('启动失败：$error')));
      }
    } finally {
      ref
          .read(runningProvider.notifier)
          .markRunning(instance.id, running: false);
    }
  }

  Future<void> _stop(BuildContext context, WidgetRef ref) async {
    final ScaffoldMessengerState messenger = ScaffoldMessenger.of(context);
    try {
      final bool stopped = await stopInstance(instanceId: instance.id);
      ref
          .read(runningProvider.notifier)
          .markRunning(instance.id, running: false);
      if (!stopped && context.mounted) {
        messenger.showSnackBar(const SnackBar(content: Text('这个实例没有在运行的进程了')));
      }
    } catch (error) {
      if (context.mounted) {
        messenger.showSnackBar(SnackBar(content: Text('停止失败：$error')));
      }
    }
  }

  Future<void> _delete(BuildContext context, WidgetRef ref) async {
    final bool? confirmed = await showDialog<bool>(
      context: context,
      builder: (BuildContext context) => AlertDialog(
        title: const Text('删除实例'),
        content: Text('删除「${instance.name}」？\n存档、模组、配置都会一起删掉，不能撤销。'),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.of(context).pop(false),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(context).pop(true),
            child: const Text('删除'),
          ),
        ],
      ),
    );
    if (confirmed != true || !context.mounted) return;
    final ScaffoldMessengerState messenger = ScaffoldMessenger.of(context);
    try {
      await deleteInstance(instanceId: instance.id);
      ref.read(selectedIdProvider.notifier).select(null);
      ref.invalidate(instancesProvider);
    } catch (error) {
      messenger.showSnackBar(SnackBar(content: Text('删除失败：$error')));
    }
  }
}

class _Meta extends StatelessWidget {
  const _Meta({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          '$label ',
          style: const TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.textTertiary,
          ),
        ),
        Text(value, style: const TextStyle(fontSize: TapFont.caption)),
      ],
    );
  }
}

/// 日志面板：等宽字体、按级别着色、自动滚到底。
class _LogPanel extends ConsumerStatefulWidget {
  const _LogPanel();

  @override
  ConsumerState<_LogPanel> createState() => _LogPanelState();
}

class _LogPanelState extends ConsumerState<_LogPanel> {
  final ScrollController _controller = ScrollController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final List<GameLogLine> lines = ref.watch(gameLogProvider);
    if (lines.isEmpty) {
      return const DecoratedBox(
        decoration: BoxDecoration(color: TapColors.surfaceSunken),
        child: Center(
          child: Text(
            '点「启动」后，游戏的输出会出现在这里。',
            style: TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textTertiary,
            ),
          ),
        ),
      );
    }
    // 新行到达后滚到底——用户正在往回翻时不该被拽走，所以只在贴底时自动滚。
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!_controller.hasClients) return;
      final double max = _controller.position.maxScrollExtent;
      final double current = _controller.offset;
      if (max - current < 120) _controller.jumpTo(max);
    });
    return DecoratedBox(
      decoration: const BoxDecoration(color: TapColors.surfaceSunken),
      child: ListView.builder(
        controller: _controller,
        padding: const EdgeInsets.all(TapSpace.sm),
        itemCount: lines.length,
        itemBuilder: (BuildContext context, int index) {
          final GameLogLine line = lines[index];
          return Text(
            line.message,
            style: TextStyle(
              fontSize: 12,
              height: 1.45,
              fontFamily: 'monospace',
              color: switch (line.level) {
                'ERROR' => TapColors.danger,
                'WARN' => TapColors.warning,
                '----' => TapColors.textTertiary,
                _ => TapColors.textPrimary,
              },
            ),
          );
        },
      ),
    );
  }
}
