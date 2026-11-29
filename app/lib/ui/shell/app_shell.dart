import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/instance_provider.dart';
import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';
import '../ai/ai_page.dart';
import '../download/download_page.dart';
import '../launch/launch_page.dart';
import '../mods/mods_page.dart';
import '../server/server_page.dart';
import '../settings/settings_page.dart';
import 'nav_rail.dart';

/// 主外壳：左侧导航 + 右侧内容。导航状态是纯 UI 状态，放本地 State 即可。
class AppShell extends ConsumerStatefulWidget {
  const AppShell({super.key});

  @override
  ConsumerState<AppShell> createState() => _AppShellState();
}

class _AppShellState extends ConsumerState<AppShell> {
  NavSection _section = NavSection.launch;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Row(
        children: <Widget>[
          TapNavRail(
            current: _section,
            onSelect: (NavSection s) => setState(() => _section = s),
          ),
          const VerticalDivider(width: 1, color: TapColors.divider),
          Expanded(child: _buildSection(_section)),
        ],
      ),
    );
  }

  Widget _buildSection(NavSection section) => switch (section) {
    NavSection.launch => const LaunchPage(),
    NavSection.download => const DownloadPage(),
    NavSection.mods => const ModsPage(),
    NavSection.server => const ServerPage(),
    NavSection.ai => const AiPage(),
    NavSection.settings => const SettingsPage(),
  };
}

/// 顶部状态条：当前实例 + AI 开关状态。M0 只有展示，M1 接真实状态。
class ShellStatusBar extends ConsumerWidget {
  const ShellStatusBar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final int instanceCount = ref.watch(instanceListProvider).length;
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
