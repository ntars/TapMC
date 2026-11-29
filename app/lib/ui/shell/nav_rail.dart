import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';

/// 左侧导航的六个区（对应手册 §2.3 的桌面三件套 + 开服台 + AI + 设置）。
enum NavSection {
  launch(icon: Icons.play_circle_outline, label: '启动'),
  download(icon: Icons.cloud_download_outlined, label: '下载'),
  mods(icon: Icons.extension_outlined, label: '模组'),
  server(icon: Icons.dns_outlined, label: '开服'),
  ai(icon: Icons.auto_awesome_outlined, label: 'AI'),
  settings(icon: Icons.tune_outlined, label: '设置');

  const NavSection({required this.icon, required this.label});

  final IconData icon;
  final String label;
}

class TapNavRail extends StatelessWidget {
  const TapNavRail({super.key, required this.current, required this.onSelect});

  final NavSection current;
  final ValueChanged<NavSection> onSelect;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 96,
      color: TapColors.surface,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          const _Brand(),
          const Divider(height: 1, color: TapColors.divider),
          Expanded(
            child: NavigationRail(
              selectedIndex: current.index,
              onDestinationSelected: (int i) => onSelect(NavSection.values[i]),
              labelType: NavigationRailLabelType.all,
              backgroundColor: TapColors.surface,
              indicatorColor: TapColors.primary.withValues(alpha: 0.16),
              useIndicator: true,
              destinations: <NavigationRailDestination>[
                for (final NavSection s in NavSection.values)
                  NavigationRailDestination(
                    icon: Icon(s.icon, size: 22),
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
          const Padding(
            padding: EdgeInsets.all(TapSpace.md),
            child: Text(
              'v0.0.1',
              textAlign: TextAlign.center,
              style: TextStyle(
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
  const _Brand();

  @override
  Widget build(BuildContext context) {
    return const Padding(
      padding: EdgeInsets.symmetric(vertical: TapSpace.lg),
      child: Column(
        children: <Widget>[
          Icon(Icons.grass, color: TapColors.primary, size: 26),
          SizedBox(height: TapSpace.xs),
          Text(
            'TapMC',
            style: TextStyle(
              fontSize: TapFont.body,
              fontWeight: FontWeight.w700,
              color: TapColors.textPrimary,
            ),
          ),
        ],
      ),
    );
  }
}
