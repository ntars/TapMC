import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../ui/shell/nav_section.dart';

/// 当前导航区。
///
/// 为什么提到 provider 而不是留在 `_AppShellState` 里：
/// 手册 §6.1 要求「游戏内侧拉菜单的『返回启动器』回到的是当前页」——
/// 游戏窗口是另一个 isolate/进程，回来时要按 id 恢复页面。
/// 状态只在 `State` 里，这个恢复就只能靠「猜」。
final NotifierProvider<NavSectionNotifier, NavSection> navSectionProvider =
    NotifierProvider<NavSectionNotifier, NavSection>(NavSectionNotifier.new);

class NavSectionNotifier extends Notifier<NavSection> {
  @override
  NavSection build() => NavSection.launch;

  void select(NavSection section) => state = section;

  /// 按持久化的 id 恢复（`launch` / `server` / … 与枚举名一致）。
  ///
  /// 非法 id 不动状态：宁可停在原地，也不要跳到一个随机页。
  void restore(String id) {
    for (final NavSection s in NavSection.values) {
      if (s.name == id) {
        state = s;
        return;
      }
    }
  }
}

/// 竖栏的展开状态覆盖。
///
/// `null` 表示跟随窗口宽度（默认）；`true` / `false` 是用户手动点了折叠按钮。
/// 只影响 600dp 以上的两种形态——手机形态根本没有竖栏可折。
final NotifierProvider<NavExpandedOverrideNotifier, bool?>
navExpandedOverrideProvider =
    NotifierProvider<NavExpandedOverrideNotifier, bool?>(
      NavExpandedOverrideNotifier.new,
    );

class NavExpandedOverrideNotifier extends Notifier<bool?> {
  @override
  bool? build() => null;

  void toggle(bool currentlyExpanded) => state = !currentlyExpanded;

  /// 回到跟随窗口宽度。
  void reset() => state = null;
}
