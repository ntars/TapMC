import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/tab_provider.dart';
import '../../theme/tokens.dart';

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
            tooltip: '新建标签',
            iconSize: 16,
            visualDensity: VisualDensity.compact,
            onPressed: () {},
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
              onPressed: onClose,
              iconSize: 13,
              visualDensity: VisualDensity.compact,
              // 这句 tooltip 不是装饰：它是用户看到「关标签不会停游戏」的唯一入口。
              tooltip: '关闭标签（不会停止游戏）',
              icon: const Icon(Icons.close, color: TapColors.textSecondary),
            ),
          ],
        ),
      ),
    );
  }
}
