import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';
import 'nav_breakpoint.dart';
import 'nav_section.dart';

// 转出去：外壳与页面只 import 这一个文件就能同时拿到 `NavSection`
// 与 `TapNavRail`，不必记得枚举被搬到哪去了。
export 'nav_section.dart';

/// 桌面竖栏。两种形态共用一份实现，只切换宽度与是否显示文字。
///
/// 手册 §6.1.1：≥840dp 展开（200dp，图标 + 文字）；600–840dp 收起（56dp，仅图标）。
/// 收起态必须能手动展开——否则窄窗口下的用户永远看不到文字。
///
/// 折叠按钮放在底部而不是顶部：顶部是品牌区，点一下不该改变布局，
/// 那会让「点 logo 回到首页」这个更常见的预期落空。
class TapNavRail extends StatelessWidget {
  const TapNavRail({
    super.key,
    required this.current,
    required this.onSelect,
    this.expanded = true,
    this.onToggle,
  });

  final NavSection current;
  final ValueChanged<NavSection> onSelect;

  /// true = 图标 + 文字，false = 仅图标。
  final bool expanded;

  /// 折叠 / 展开回调。为 null 时不渲染折叠按钮（例如测试里静态渲染）。
  final VoidCallback? onToggle;

  @override
  Widget build(BuildContext context) {
    final double width = expanded ? kNavExpandedWidth : kNavCollapsedWidth;
    return Container(
      width: width,
      color: TapColors.surface,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          _Brand(expanded: expanded),
          const Divider(height: 1, color: TapColors.divider),
          Expanded(
            child: NavigationRail(
              // 不传 minWidth 会用默认 72，收起态的 56 会被它顶开。
              minWidth: width,
              selectedIndex: current.index,
              onDestinationSelected: (int i) => onSelect(NavSection.values[i]),
              labelType: expanded
                  ? NavigationRailLabelType.all
                  : NavigationRailLabelType.none,
              backgroundColor: TapColors.surface,
              indicatorColor: TapColors.primary.withValues(alpha: 0.16),
              useIndicator: true,
              destinations: <NavigationRailDestination>[
                for (final NavSection s in NavSection.values)
                  NavigationRailDestination(
                    // labelType.none 时 label 只进语义树，不显示也不做 tooltip，
                    // 所以收起态自己包一层 Tooltip，不然用户只能靠猜图标。
                    icon: expanded
                        ? Icon(s.icon, size: 22)
                        : Tooltip(
                            message: s.label,
                            child: Icon(s.icon, size: 22),
                          ),
                    selectedIcon: Icon(
                      s.icon,
                      size: 22,
                      color: TapColors.primary,
                    ),
                    label: Text(s.label),
                  ),
              ],
            ),
          ),
          if (onToggle != null)
            Align(
              alignment: Alignment.center,
              child: IconButton(
                onPressed: onToggle,
                iconSize: 18,
                tooltip: expanded ? '收起菜单' : '展开菜单',
                icon: Icon(
                  expanded ? Icons.chevron_left : Icons.chevron_right,
                  color: TapColors.textSecondary,
                ),
              ),
            ),
          Padding(
            padding: const EdgeInsets.all(TapSpace.md),
            child: Text(
              // 收起态放版本号会把 56dp 挤爆，只留品牌图标。
              expanded ? 'v0.0.1' : '',
              textAlign: TextAlign.center,
              style: const TextStyle(
                fontSize: TapFont.caption,
                color: TapColors.textSecondary,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Brand extends StatelessWidget {
  const _Brand({required this.expanded});

  final bool expanded;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: TapSpace.lg),
      child: Column(
        children: <Widget>[
          const Icon(Icons.grass, color: TapColors.primary, size: 26),
          if (expanded) ...<Widget>[
            const SizedBox(height: TapSpace.xs),
            const Text(
              'TapMC',
              style: TextStyle(
                fontSize: TapFont.body,
                fontWeight: FontWeight.w700,
                color: TapColors.textPrimary,
              ),
            ),
          ],
        ],
      ),
    );
  }
}
