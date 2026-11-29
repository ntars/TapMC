import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';
import '../shell/section_scaffold.dart';

/// 设置页：下载并发、默认内存、主题。持久化在 M1 接 shared_preferences。
class SettingsPage extends ConsumerWidget {
  const SettingsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final Settings s = ref.watch(settingsProvider);
    final SettingsNotifier notifier = ref.read(settingsProvider.notifier);

    return SectionScaffold(
      title: '设置',
      subtitle: '这些值会在新建实例时作为默认',
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620),
        child: ListView(
          children: <Widget>[
            _SettingRow(
              title: '下载并发',
              desc: '${s.maxConcurrent} 线程（范围 1–32；实测 8 最快，32 反而更慢）',
              child: Slider(
                value: s.maxConcurrent.toDouble(),
                min: 1,
                max: 32,
                divisions: 31,
                label: '${s.maxConcurrent}',
                onChanged: (double v) => notifier.setMaxConcurrent(v.round()),
              ),
            ),
            const Divider(color: TapColors.divider),
            _SettingRow(
              title: '默认内存',
              desc: '${s.defaultMemoryMb} MB（超过 8192 后 GC 停顿反而更长）',
              child: Slider(
                value: s.defaultMemoryMb.toDouble(),
                min: 1024,
                max: 8192,
                divisions: 14,
                label: '${s.defaultMemoryMb} MB',
                onChanged: (double v) => notifier.setDefaultMemoryMb(v.round()),
              ),
            ),
            const Divider(color: TapColors.divider),
            _SettingRow(
              title: '主题',
              desc: s.themeMode,
              child: SegmentedButton<String>(
                segments: const <ButtonSegment<String>>[
                  ButtonSegment<String>(value: 'dark', label: Text('深色')),
                  ButtonSegment<String>(value: 'light', label: Text('浅色')),
                  ButtonSegment<String>(value: 'system', label: Text('跟随系统')),
                ],
                selected: <String>{s.themeMode},
                onSelectionChanged: (Set<String> v) =>
                    notifier.setThemeMode(v.first),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SettingRow extends StatelessWidget {
  const _SettingRow({
    required this.title,
    required this.desc,
    required this.child,
  });

  final String title;
  final String desc;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: TapSpace.md),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            title,
            style: const TextStyle(
              fontSize: TapFont.body,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: TapSpace.xs),
          Text(
            desc,
            style: const TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textSecondary,
            ),
          ),
          const SizedBox(height: TapSpace.sm),
          child,
        ],
      ),
    );
  }
}
