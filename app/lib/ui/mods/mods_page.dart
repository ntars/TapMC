import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';
import '../shell/section_scaffold.dart';

/// 模组页。M2 接入 Modrinth/CurseForge 与本地导入；M0 只有空态。
class ModsPage extends StatelessWidget {
  const ModsPage({super.key});

  @override
  Widget build(BuildContext context) {
    return const SectionScaffold(
      title: '模组',
      subtitle: 'Fabric / Forge / NeoForge 模组管理',
      child: EmptyHint(
        icon: Icons.extension_outlined,
        message: '没有选中实例，或实例里还没有模组。\nM2 接入模组搜索与依赖解析。',
      ),
    );
  }
}

/// 模组条目（M2 用；现在只定义形状，避免到时候改页面结构）。
class ModEntry {
  const ModEntry({
    required this.name,
    required this.version,
    required this.enabled,
    this.fileName = '',
    this.source = 'local',
  });

  final String name;
  final String version;
  final bool enabled;
  final String fileName;

  /// `modrinth` / `curseforge` / `local`。
  final String source;

  ModEntry copyWith({bool? enabled}) => ModEntry(
    name: name,
    version: version,
    enabled: enabled ?? this.enabled,
    fileName: fileName,
    source: source,
  );
}

/// 列表行：启用开关 + 名称 + 版本 + 来源。M2 复用于已装与可更新两个列表。
class ModRow extends StatelessWidget {
  const ModRow({super.key, required this.mod, this.onToggle});

  final ModEntry mod;
  final ValueChanged<bool>? onToggle;

  @override
  Widget build(BuildContext context) {
    return ListTile(
      dense: true,
      contentPadding: const EdgeInsets.symmetric(horizontal: TapSpace.sm),
      title: Text(mod.name, style: const TextStyle(fontSize: TapFont.body)),
      subtitle: Text(
        '${mod.version} · ${mod.source}',
        style: const TextStyle(
          fontSize: TapFont.caption,
          color: TapColors.textSecondary,
        ),
      ),
      trailing: Switch.adaptive(value: mod.enabled, onChanged: onToggle),
    );
  }
}
