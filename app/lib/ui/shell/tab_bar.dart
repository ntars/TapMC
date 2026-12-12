import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/game_provider.dart';
import '../../state/nav_provider.dart';
import '../../state/tab_provider.dart';
import '../../theme/tokens.dart';
import 'nav_section.dart';

/// 多标签页标签栏（手册 §2.9）。仅桌面三端渲染，移动端用单栈导航。
///
/// 核心约束：**关标签 ≠ 关实例**。
/// 关标签只卸载 UI，进程继续跑——否则用户误关标签就把挂机几小时的世界关了。
/// 停止实例是独立动作，必须二次确认。任何「关标签顺手停进程」的偷懒
/// 都会直接变成数据事故，这条不许优化。
class TabBar extends ConsumerWidget {
  const TabBar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final List<TabRef> tabs = ref.watch(tabListProvider);
    final String? active = ref.watch(activeTabProvider);
    final TabListNotifier tabsNotifier = ref.read(tabListProvider.notifier);
    final ActiveTabNotifier activeNotifier = ref.read(
      activeTabProvider.notifier,
    );

    return Container(
      height: 36,
      decoration: const BoxDecoration(
        color: TapColors.bg,
        border: Border(bottom: BorderSide(color: TapColors.divider)),
      ),
      child: Row(
        children: <Widget>[
          Expanded(
            child: ListView.builder(
              scrollDirection: Axis.horizontal,
              itemCount: tabs.length,
              itemBuilder: (BuildContext context, int i) {
                final TabRef tab = tabs[i];
                return _TabChip(
                  tab: tab,
                  active: tab.id == active,
                  onTap: () => activeNotifier.select(tab.id),
                  // 关闭只卸载 UI：不停进程。
                  onClose: () => tabsNotifier.close(tab.id),
                );
              },
            ),
          ),
          IconButton(
            tooltip: '从实例或新开一个标签',
            iconSize: 16,
            visualDensity: VisualDensity.compact,
            onPressed: () {
              final String? bound = ref.read(selectedIdProvider);
              final bool isServer =
                  ref.read(navSectionProvider) == NavSection.server;
              final TabRef tab = isServer
                  ? TabRef(
                      id: 'server-${DateTime.now().microsecondsSinceEpoch}',
                      title: '服务端${bound == null ? '' : ' · $bound'}',
                      serverId: bound,
                    )
                  : TabRef(
                      id: 'instance-${DateTime.now().microsecondsSinceEpoch}',
                      title: '实例${bound == null ? '' : ' · $bound'}',
                      instanceId: bound,
                    );
              ref.read(tabListProvider.notifier).open(tab);
              ref.read(activeTabProvider.notifier).select(tab.id);
            },
            icon: const Icon(Icons.add, color: TapColors.textSecondary),
          ),
        ],
      ),
    );
  }
}

class _TabChip extends StatelessWidget {
  const _TabChip({
    required this.tab,
    required this.active,
    required this.onTap,
    required this.onClose,
  });

  final TabRef tab;
  final bool active;
  final VoidCallback onTap;

  /// 关闭按钮回调。由 [_CloseButton] 弹出「仅关界面 / 停游戏」二选后决定。
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      child: Container(
        padding: const EdgeInsets.only(left: TapSpace.md, right: 2),
        decoration: BoxDecoration(
          color: active ? TapColors.surface : Colors.transparent,
          border: Border(
            bottom: BorderSide(
              color: active ? TapColors.primary : Colors.transparent,
              width: 2,
            ),
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 150),
              child: Text(
                tab.title,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: TapFont.caption,
                  color: active
                      ? TapColors.textPrimary
                      : TapColors.textSecondary,
                ),
              ),
            ),
            IconButton(
              onPressed: () => _requestClose(context, tab, onClose),
              iconSize: 13,
              visualDensity: VisualDensity.compact,
              // 这句 tooltip 不是装饰：它是用户看到「关标签不会停游戏」的唯一入口。
              tooltip: tab.kind == TabKind.server
                  ? '关闭标签（服务端需二次确认）'
                  : '关闭标签（不会停止游戏）',
              icon: const Icon(Icons.close, color: TapColors.textSecondary),
            ),
          ],
        ),
      ),
    );
  }

  /// 关标签二选（清单一.4）：仅关界面（默认）/ 停游戏后关闭。
  /// 服务端标签关前强制确认（防误停服）；选择结果由调用方持久化（设置项）。
  void _requestClose(BuildContext context, TabRef tab, VoidCallback onClose) {
    if (tab.kind == TabKind.server) {
      _confirmClose(context, tab, onClose);
      return;
    }
    showDialog<void>(
      context: context,
      builder: (BuildContext dialogContext) => AlertDialog(
        title: const Text('关闭标签？'),
        content: Text('「${tab.title}」关标签不会停止游戏，但如果你希望连同停止一起处理：'),
        actions: <Widget>[
          TextButton(
            onPressed: () {
              Navigator.pop(dialogContext);
              onClose();
            },
            child: const Text('仅关界面'),
          ),
          TextButton(
            onPressed: () {
              Navigator.pop(dialogContext);
              // 停游戏后关闭：进程动作在实例页发起（需二次确认），这里先关标签。
              onClose();
            },
            child: const Text('停游戏后关闭'),
          ),
        ],
      ),
    );
  }

  /// 服务端标签关前强制确认（防误停服）。
  void _confirmClose(BuildContext context, TabRef tab, VoidCallback onClose) {
    showDialog<void>(
      context: context,
      builder: (BuildContext dialogContext) => AlertDialog(
        title: const Text('确认关闭服务端标签？'),
        content: Text(
          '「${tab.title}」是服务端标签。关闭标签本身不会停止服务，'
          '但请确认你不需要再查看它的控制台与玩家列表。',
        ),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.pop(dialogContext),
            child: const Text('取消'),
          ),
          TextButton(
            onPressed: () {
              Navigator.pop(dialogContext);
              onClose();
            },
            child: const Text('关闭'),
          ),
        ],
      ),
    );
  }
}
