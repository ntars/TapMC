import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/game_provider.dart';
import '../../state/nav_provider.dart';
import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';
import '../accounts/account_page.dart';
import '../ai/ai_page.dart';
import '../download/download_page.dart';
import '../launch/launch_page.dart';
import '../mods/mods_page.dart';
import '../server/server_page.dart';
import '../settings/settings_page.dart';
import 'mobile_nav.dart';
import 'nav_breakpoint.dart';
import 'nav_rail.dart';

/// 主外壳：导航 + 内容区（手册 §6.1 / §6.1.1）。
///
/// 三断点由 `navLayoutFor` 判定，形态只有两种渲染分支：
/// 竖栏（展开 / 收起）与底部导航。手机形态**同时**没有竖栏与标签栏，
/// 不是把桌面布局等比缩小——缩小只会得到一堆点不中的 12px 图标。
///
/// 内容区用 `IndexedStack` 而不是 switch 重建：六个页面各自持有滚动位置、
/// 输入框焦点、下载进度订阅。切一次页就重建，用户从模组页跳到设置再回来
/// 会发现搜索框空了、列表回到顶部——这种「小问题」累积起来就是不好用。
class AppShell extends ConsumerWidget {
  const AppShell({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final NavSection section = ref.watch(navSectionProvider);
    final bool? expandedOverride = ref.watch(navExpandedOverrideProvider);

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final NavLayout layout = navLayoutFor(constraints.maxWidth);
        final Widget content = _Content(section: section);

        if (layout == NavLayout.mobile) {
          return Scaffold(
            body: content,
            bottomNavigationBar: TapMobileNav(
              current: section,
              onSelect: (NavSection s) =>
                  ref.read(navSectionProvider.notifier).select(s),
            ),
          );
        }

        // 展开态可以手动收起，收起态可以手动展开；没有手动操作时跟随断点。
        final bool expanded =
            expandedOverride ?? (layout == NavLayout.expanded);

        return Scaffold(
          body: Row(
            children: <Widget>[
              TapNavRail(
                current: section,
                expanded: expanded,
                onToggle: () => ref
                    .read(navExpandedOverrideProvider.notifier)
                    .toggle(expanded),
                onSelect: (NavSection s) =>
                    ref.read(navSectionProvider.notifier).select(s),
              ),
              const VerticalDivider(width: 1, color: TapColors.divider),
              Expanded(child: content),
            ],
          ),
        );
      },
    );
  }
}

/// 七个区的内容栈。索引必须与 `NavSection` 的声明顺序一致。
class _Content extends StatelessWidget {
  const _Content({required this.section});

  final NavSection section;

  @override
  Widget build(BuildContext context) {
    return IndexedStack(
      index: section.index,
      children: const <Widget>[
        LaunchPage(),
        ServerPage(),
        DownloadPage(),
        ModsPage(),
        SettingsPage(),
        AccountPage(),
        AiPage(),
      ],
    );
  }
}

/// 顶部状态条：当前实例 + AI 开关状态。M0 只有展示，M1 接真实状态。
class ShellStatusBar extends ConsumerWidget {
  const ShellStatusBar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final int instanceCount = ref.watch(instancesProvider).value?.length ?? 0;
    final bool aiOn = ref.watch(settingsProvider).aiEnabled;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _Dot(label: '实例 $instanceCount'),
        const SizedBox(width: TapSpace.sm),
        _Dot(label: aiOn ? 'AI 已开启' : 'AI 已关闭', danger: !aiOn),
      ],
    );
  }
}

class _Dot extends StatelessWidget {
  const _Dot({required this.label, this.danger = false});

  final String label;
  final bool danger;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: TapSpace.sm,
        vertical: TapSpace.xs,
      ),
      decoration: BoxDecoration(
        color: TapColors.surfaceAlt,
        borderRadius: BorderRadius.circular(TapRadius.sm),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Icon(
            Icons.circle,
            size: 8,
            color: danger ? TapColors.textSecondary : TapColors.success,
          ),
          const SizedBox(width: TapSpace.xs),
          Text(
            label,
            style: const TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textSecondary,
            ),
          ),
        ],
      ),
    );
  }
}
