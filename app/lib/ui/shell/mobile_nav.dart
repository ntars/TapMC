import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';
import 'nav_section.dart';

/// 手机底部导航（手册 §6.1.1）：启动 / 下载 / 模组 / AI / 更多。
///
/// 为什么不是六项全平铺：Material 底部栏上限 5 项，第六项必须收。
/// 收的是「开服」与「设置」——手机上这两项本来就是低频动作，
/// 而「启动 / 下载 / 模组 / AI」是每次打开都要点的。
///
/// 当前页落在「更多」里时，选中态显示在「更多」上：
/// 否则底部栏会没有任何选中项，用户会以为自己不在任何页面里。
class TapMobileNav extends StatelessWidget {
  const TapMobileNav({
    super.key,
    required this.current,
    required this.onSelect,
  });

  final NavSection current;
  final ValueChanged<NavSection> onSelect;

  /// 「更多」在底部栏里的固定下标。
  static const int _moreIndex = 4;

  int get _selectedIndex {
    final int i = kMobileBarPrimary.indexOf(current);
    return i >= 0 ? i : _moreIndex;
  }

  @override
  Widget build(BuildContext context) {
    return NavigationBar(
      height: 64,
      backgroundColor: TapColors.surface,
      indicatorColor: TapColors.primary.withValues(alpha: 0.16),
      selectedIndex: _selectedIndex,
      onDestinationSelected: (int i) {
        if (i < kMobileBarPrimary.length) {
          onSelect(kMobileBarPrimary[i]);
          return;
        }
        _openMore(context);
      },
      destinations: <Widget>[
        for (final NavSection s in kMobileBarPrimary)
          NavigationDestination(
            icon: Icon(s.icon),
            selectedIcon: Icon(s.icon, color: TapColors.primary),
            label: s.label,
          ),
        const NavigationDestination(
          icon: Icon(Icons.more_horiz),
          selectedIcon: Icon(Icons.more_horiz, color: TapColors.primary),
          label: '更多',
        ),
      ],
    );
  }

  /// 弹出「更多」：开服在上、设置在下（手册 §6.1.1 的硬约束）。
  Future<void> _openMore(BuildContext context) async {
    final NavSection? picked = await showModalBottomSheet<NavSection>(
      context: context,
      backgroundColor: TapColors.surface,
      showDragHandle: true,
      builder: (BuildContext context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            for (final NavSection s in kMobileBarMore)
              ListTile(
                leading: Icon(
                  s.icon,
                  color: s == current
                      ? TapColors.primary
                      : TapColors.textSecondary,
                ),
                title: Text(
                  s.label,
                  style: TextStyle(
                    color: s == current
                        ? TapColors.primary
                        : TapColors.textPrimary,
                  ),
                ),
                onTap: () => Navigator.of(context).pop(s),
              ),
          ],
        ),
      ),
    );
    if (picked != null) onSelect(picked);
  }
}
