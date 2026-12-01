import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';

/// 游戏内侧拉菜单（手册 §6.15.1，参考小米手机自带的游戏侧拉菜单）。
///
/// 交互照搬系统游戏侧边栏，因为那是百万用户已经形成肌肉记忆的手势——
/// 重新发明一个只会让人学不会。
///
/// 三条不可协商的行为：
/// 1. **不暂停游戏**。挂机场景下暂停会掉线。
/// 2. **六项固定，不增不减**。一旦允许加项，它就退化成第二个主界面。
/// 3. 热区只在游戏运行时启用，且提供「左 / 右 / 关闭」三选一，
///    让用户能避开系统返回手势。
enum EdgePanelItem {
  backToLauncher,
  switchInstance,
  touchLayout,
  logs,
  screenshot,
  settings,
}

extension EdgePanelItemMeta on EdgePanelItem {
  String get label => switch (this) {
    EdgePanelItem.backToLauncher => '返回启动器',
    EdgePanelItem.switchInstance => '实例切换',
    EdgePanelItem.touchLayout => '触控布局',
    EdgePanelItem.logs => '日志',
    EdgePanelItem.screenshot => '截图',
    EdgePanelItem.settings => '设置',
  };

  IconData get icon => switch (this) {
    EdgePanelItem.backToLauncher => Icons.arrow_back,
    EdgePanelItem.switchInstance => Icons.swap_horiz,
    EdgePanelItem.touchLayout => Icons.tune,
    EdgePanelItem.logs => Icons.article_outlined,
    EdgePanelItem.screenshot => Icons.photo_camera_outlined,
    EdgePanelItem.settings => Icons.settings_outlined,
  };
}

/// 侧拉面板停在哪一侧。
enum EdgePanelSide {
  left,
  right,

  /// 关闭。用户可能装了别的游戏助手，两边都占会打架。
  off,
}

/// 边缘手势参数。数值写死在这里，不要在页面里散落魔法数。
abstract final class EdgePanelMetrics {
  /// 响应热区宽度（dp）。太窄够不着，太宽会吃掉正常滑动。
  static const double hotZoneDp = 12;

  /// 触发距离（dp）。必须大于触屏抖动，小于一次正常滑动的三分之一。
  static const double triggerDp = 24;

  /// 面板宽度占屏宽比例。
  static const double panelWidthRatio = 0.72;

  /// 呼出动画时长。与系统面板接近，避免「手感不一样」。
  static const Duration animate = Duration(milliseconds: 220);
}

/// 侧拉面板本体。由 `EdgePanelHost` 包在游戏画面外层。
class EdgePanel extends StatelessWidget {
  const EdgePanel({
    super.key,
    required this.side,
    required this.onSelect,
    required this.onDismiss,
  });

  final EdgePanelSide side;
  final ValueChanged<EdgePanelItem> onSelect;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    if (side == EdgePanelSide.off) return const SizedBox.shrink();

    final Widget panel = Container(
      width:
          MediaQuery.sizeOf(context).width * EdgePanelMetrics.panelWidthRatio,
      color: TapColors.surface,
      child: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(
                TapSpace.lg,
                TapSpace.lg,
                TapSpace.sm,
                TapSpace.sm,
              ),
              child: Row(
                children: <Widget>[
                  const Text(
                    '游戏菜单',
                    style: TextStyle(
                      fontSize: TapFont.body,
                      color: TapColors.textPrimary,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const Spacer(),
                  IconButton(
                    onPressed: onDismiss,
                    icon: const Icon(
                      Icons.close,
                      size: 20,
                      color: TapColors.textSecondary,
                    ),
                  ),
                ],
              ),
            ),
            const Divider(height: 1, color: TapColors.divider),
            // 六项固定顺序，不按使用频率排——频率因人而异，顺序变了肌肉记忆就废了。
            for (final EdgePanelItem item in EdgePanelItem.values)
              ListTile(
                leading: Icon(
                  item.icon,
                  size: 20,
                  color: TapColors.textSecondary,
                ),
                title: Text(
                  item.label,
                  style: const TextStyle(
                    fontSize: TapFont.body,
                    color: TapColors.textPrimary,
                  ),
                ),
                onTap: () => onSelect(item),
              ),
          ],
        ),
      ),
    );

    return Align(
      alignment: side == EdgePanelSide.left
          ? Alignment.centerLeft
          : Alignment.centerRight,
      child: Material(elevation: 12, color: TapColors.surface, child: panel),
    );
  }
}

/// 系统手势冲突提示（手册 §6.15.1）。
///
/// 只提示一次，不静默退出。用户可能就是要用我们这一个。
class EdgePanelConflictHint extends StatelessWidget {
  const EdgePanelConflictHint({
    super.key,
    required this.onChoose,
    required this.onDismiss,
  });

  final ValueChanged<EdgePanelSide> onChoose;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(TapSpace.lg),
      decoration: BoxDecoration(
        color: TapColors.surfaceAlt,
        borderRadius: BorderRadius.circular(TapRadius.md),
        border: Border.all(color: TapColors.warning.withValues(alpha: 0.4)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          const Text(
            '检测到系统自带游戏侧边栏',
            style: TextStyle(
              fontSize: TapFont.body,
              color: TapColors.textPrimary,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: TapSpace.sm),
          const Text(
            '两边都占同一条屏幕边缘会互相抢手势。选一边：',
            style: TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textSecondary,
              height: 1.6,
            ),
          ),
          const SizedBox(height: TapSpace.md),
          Wrap(
            spacing: TapSpace.sm,
            children: <Widget>[
              OutlinedButton(
                onPressed: () => onChoose(EdgePanelSide.left),
                child: const Text('用左侧'),
              ),
              OutlinedButton(
                onPressed: () => onChoose(EdgePanelSide.right),
                child: const Text('用右侧'),
              ),
              TextButton(
                onPressed: () => onChoose(EdgePanelSide.off),
                child: const Text('关闭侧拉'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
