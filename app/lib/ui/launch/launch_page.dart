import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/instance.dart';
import '../../state/instance_provider.dart';
import '../../theme/tokens.dart';
import '../shell/app_shell.dart';
import '../shell/section_scaffold.dart';

/// 启动页：实例卡片 + 启动/停止。
///
/// M0 只有骨架：真实启动走 M1 的 `tapmc_launch`。按钮此刻置灰，
/// 不做“即将支持”的假提示（§12 诚实原则）。
class LaunchPage extends ConsumerWidget {
  const LaunchPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final MinecraftInstance? instance = ref.watch(selectedInstanceProvider);
    return SectionScaffold(
      title: '启动',
      subtitle: instance == null
          ? '还没有选择实例'
          : '${instance.name} · ${instance.version} · ${instance.loader}',
      actions: const <Widget>[ShellStatusBar()],
      child: instance == null
          ? const EmptyHint(
              icon: Icons.sports_esports_outlined,
              message: '实例列表为空。\n去「下载」新建一个原版实例（M1 接入安装流程）。',
            )
          : _InstanceCard(instance: instance),
    );
  }
}

class _InstanceCard extends ConsumerWidget {
  const _InstanceCard({required this.instance});

  final MinecraftInstance instance;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Align(
      alignment: Alignment.topLeft,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560),
        child: Card(
          child: Padding(
            padding: const EdgeInsets.all(TapSpace.lg),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  instance.name,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                const SizedBox(height: TapSpace.xs),
                Text(
                  '${instance.version} · ${instance.loader} · ${instance.memoryMb} MB',
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textSecondary,
                  ),
                ),
                const SizedBox(height: TapSpace.lg),
                Row(
                  children: <Widget>[
                    const FilledButton(
                      // M1 之前不可启动：没有 launch 通道，点了也没用。
                      onPressed: null,
                      child: Text('启动'),
                    ),
                    const SizedBox(width: TapSpace.sm),
                    OutlinedButton(
                      onPressed: () =>
                          ref.read(selectedInstanceIdProvider.notifier).clear(),
                      child: const Text('清除选择'),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
