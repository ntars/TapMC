import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/state/settings_provider.dart';

import '../../theme/tokens.dart';
import '../shell/app_shell.dart';
import '../shell/section_scaffold.dart';

/// 设置页：根目录 / Java / 内存 / 下载 / 外观 / 账户（手册 §16 T-M3-05）。
///
/// 判据是「每项改动能持久化」——所以这里没有任何「保存」按钮：
/// 每个控件改完就经由 `SettingsNotifier` 写进 `<root>/settings.json`。
/// 一次原子写几百字节，比让用户记得点保存便宜得多（桌面端关窗口不等人）。
class SettingsPage extends ConsumerStatefulWidget {
  const SettingsPage({super.key});

  @override
  ConsumerState<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends ConsumerState<SettingsPage> {
  late final TextEditingController _root = TextEditingController();
  late final TextEditingController _java = TextEditingController();
  bool _synced = false;

  @override
  void dispose() {
    _root.dispose();
    _java.dispose();
    super.dispose();
  }

  /// 输入框只在第一次看到设置时灌入磁盘值。
  ///
  /// 之后一律以 `state` 为准：用户正在输入时再回灌会把光标顶到开头。
  void _syncOnce(Settings s) {
    if (_synced) {
      return;
    }
    _synced = true;
    _root.text = s.rootOverride ?? '';
    _java.text = s.javaPath ?? '';
  }

  @override
  Widget build(BuildContext context) {
    final Settings s = ref.watch(settingsProvider);
    final SettingsNotifier notifier = ref.read(settingsProvider.notifier);
    _syncOnce(s);

    return SectionScaffold(
      title: '设置',
      subtitle: '改完就存，没有保存按钮',
      actions: <Widget>[
        TextButton.icon(
          onPressed: notifier.reload,
          icon: const Icon(Icons.refresh, size: 18),
          label: const Text('重新读取'),
        ),
        const SizedBox(width: TapSpace.sm),
        TextButton.icon(
          onPressed: () => _confirmReset(context, notifier),
          icon: const Icon(Icons.restore, size: 18),
          label: const Text('恢复默认'),
        ),
        const SizedBox(width: TapSpace.md),
        const ShellStatusBar(),
      ],
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680),
        child: ListView(
          children: <Widget>[
            _Group(
              title: '根目录',
              children: <Widget>[
                _SettingRow(
                  title: '当前根目录',
                  desc: '实例、版本、资源与日志都在这一个目录下',
                  child: _PathLine(
                    future: ref.watch(settingsEffectiveRootPathProvider),
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '自定义根目录',
                  desc:
                      '留空 = 用平台默认目录。改成外置盘之前请先把现有实例搬过去，'
                      '换目录之后这边看不到旧数据（数据没删，只是不在新目录里）',
                  child: Row(
                    children: <Widget>[
                      Expanded(
                        child: TextField(
                          controller: _root,
                          decoration: const InputDecoration(
                            isDense: true,
                            hintText: '例如 /Volumes/SSD/TapMC',
                            border: OutlineInputBorder(),
                          ),
                          onSubmitted: notifier.setRootOverride,
                        ),
                      ),
                      const SizedBox(width: TapSpace.sm),
                      FilledButton.tonal(
                        onPressed: () => notifier.setRootOverride(_root.text),
                        child: const Text('应用'),
                      ),
                      const SizedBox(width: TapSpace.sm),
                      TextButton(
                        onPressed: () {
                          _root.clear();
                          notifier.setRootOverride(null);
                        },
                        child: const Text('用默认'),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            _Group(
              title: 'Java',
              children: <Widget>[
                _SettingRow(
                  title: 'Java 路径',
                  desc: '留空 = 自动选。手动指定后所有实例都用它，除非实例自己指定了',
                  child: Row(
                    children: <Widget>[
                      Expanded(
                        child: TextField(
                          controller: _java,
                          decoration: const InputDecoration(
                            isDense: true,
                            hintText: '例如 /Library/Java/.../bin/java',
                            border: OutlineInputBorder(),
                          ),
                          onSubmitted: notifier.setJavaPath,
                        ),
                      ),
                      const SizedBox(width: TapSpace.sm),
                      FilledButton.tonal(
                        onPressed: () => notifier.setJavaPath(_java.text),
                        child: const Text('应用'),
                      ),
                      const SizedBox(width: TapSpace.sm),
                      TextButton(
                        onPressed: () {
                          _java.clear();
                          notifier.setJavaPath(null);
                        },
                        child: const Text('用自动'),
                      ),
                    ],
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '强制 Java 大版本',
                  desc: _javaMajorHint(s.javaMajor),
                  child: SegmentedButton<int>(
                    segments: const <ButtonSegment<int>>[
                      ButtonSegment<int>(value: 0, label: Text('自动')),
                      ButtonSegment<int>(value: 8, label: Text('8')),
                      ButtonSegment<int>(value: 17, label: Text('17')),
                      ButtonSegment<int>(value: 21, label: Text('21')),
                    ],
                    selected: <int>{
                      const <int>[0, 8, 17, 21].contains(s.javaMajor)
                          ? s.javaMajor
                          : 0,
                    },
                    onSelectionChanged: (Set<int> v) =>
                        notifier.setJavaMajor(v.first),
                  ),
                ),
              ],
            ),
            _Group(
              title: '内存',
              children: <Widget>[
                _SettingRow(
                  title: '新建实例的默认内存',
                  desc:
                      '${s.defaultMemoryMb} MB'
                      '${s.autoMemory ? '（自动推算已开，这个值只作兜底）' : ''}',
                  child: Slider(
                    value: s.defaultMemoryMb.clamp(1024, 8192).toDouble(),
                    min: 1024,
                    max: 8192,
                    divisions: 14,
                    label: '${s.defaultMemoryMb} MB',
                    onChanged: s.autoMemory
                        ? null
                        : (double v) => notifier.setDefaultMemoryMb(v.round()),
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '自动推算内存',
                  desc:
                      '按物理内存 × 0.5 取整到 512MB，并夹在 2–8GB。'
                      '模组多的大整合包建议关掉它，自己填更高的值',
                  child: Switch(
                    key: const Key('auto-memory-switch'),
                    value: s.autoMemory,
                    onChanged: notifier.setAutoMemory,
                  ),
                ),
              ],
            ),
            _Group(
              title: '下载',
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
                    onChanged: (double v) =>
                        notifier.setMaxConcurrent(v.round()),
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '下载源',
                  desc: downloadMirrorHint(s.downloadMirror),
                  child: SegmentedButton<String>(
                    segments: kDownloadMirrors
                        .map(
                          (String id) => ButtonSegment<String>(
                            value: id,
                            label: Text(downloadMirrorLabel(id)),
                          ),
                        )
                        .toList(),
                    selected: <String>{s.downloadMirror},
                    onSelectionChanged: (Set<String> v) =>
                        notifier.setDownloadMirror(v.first),
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '保留下载缓存',
                  desc:
                      '装完不删 cache/ 里的原始文件。重装同一个版本时不用再下一次，'
                      '代价是占几百 MB',
                  child: Switch(
                    value: s.keepCache,
                    onChanged: notifier.setKeepCache,
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '启动时检查模组更新',
                  desc: '打开后进模组页会自动查一遍；关掉就只在你手动点「检查更新」时查',
                  child: Switch(
                    value: s.autoUpdateMods,
                    onChanged: notifier.setAutoUpdateMods,
                  ),
                ),
              ],
            ),
            _Group(
              title: '外观',
              children: <Widget>[
                _SettingRow(
                  title: '主题',
                  desc: s.themeMode,
                  child: SegmentedButton<String>(
                    segments: const <ButtonSegment<String>>[
                      ButtonSegment<String>(value: 'dark', label: Text('深色')),
                      ButtonSegment<String>(value: 'light', label: Text('浅色')),
                      ButtonSegment<String>(
                        value: 'system',
                        label: Text('跟随系统'),
                      ),
                    ],
                    selected: <String>{s.themeMode},
                    onSelectionChanged: (Set<String> v) =>
                        notifier.setThemeMode(v.first),
                  ),
                ),
                const _Divider(),
                _SettingRow(
                  title: '多标签页',
                  desc: '桌面三端同时开多个实例标签；关掉后用单窗口单实例',
                  child: Switch(
                    value: s.tabsEnabled,
                    onChanged: notifier.setTabsEnabled,
                  ),
                ),
                const _Divider(),
                // 2026-12 口径：画中画整条撤销，转为窗口行为项（置顶 / 位置记忆）。
                _SettingRow(
                  title: '窗口置顶',
                  desc: '启动器窗口保持在最前（仅桌面三端）',
                  child: Switch(
                    value: s.pipEnabled,
                    onChanged: notifier.setPipEnabled,
                  ),
                ),
              ],
            ),
            _Group(
              title: '账户',
              children: <Widget>[
                _SettingRow(
                  title: '当前账户',
                  desc: s.accountId == null
                      ? '未登录。启动时按离线模式跑（用户名取 Offline，皮肤不加载）'
                      : '已选账户 ${s.accountId}；换账户在「账户」页',
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      onPressed: () => notifier.setAccountId(null),
                      icon: const Icon(Icons.logout, size: 18),
                      label: const Text('退出当前账户'),
                    ),
                  ),
                ),
              ],
            ),
            _Group(
              title: 'AI 能力',
              children: <Widget>[
                _SettingRow(
                  title: '总闸',
                  desc:
                      '六项各自独立授权。关掉总闸会同时清空全部单项授权——'
                      '否则下次一开等于全部默许',
                  child: Switch(
                    // 十来个开关排在一起，自动化与测试都靠 key 定位总闸。
                    key: const Key('ai-master-switch'),
                    value: s.aiEnabled,
                    onChanged: notifier.setAiEnabled,
                  ),
                ),
                for (final AiFeature f in AiFeature.values) ...<Widget>[
                  const _Divider(),
                  _SettingRow(
                    title: '${f.label}${f.writesDisk ? '（写磁盘）' : ''}',
                    desc: f.detail,
                    child: Switch(
                      value: s.aiFeatures.contains(f),
                      onChanged: s.aiEnabled
                          ? (bool on) => notifier.toggleFeature(f, on)
                          : null,
                    ),
                  ),
                ],
                const _Divider(),
                _SettingRow(
                  title: '撤销全部授权',
                  desc: '六项一次清空，总闸保持不变',
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      onPressed: s.aiFeatures.isEmpty
                          ? null
                          : notifier.revokeAllFeatures,
                      icon: const Icon(Icons.lock_outline, size: 18),
                      label: const Text('全部撤销'),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: TapSpace.xl),
            _PathNote(future: ref.watch(settingsFilePathProvider)),
            const SizedBox(height: TapSpace.xxl),
          ],
        ),
      ),
    );
  }

  void _confirmReset(BuildContext context, SettingsNotifier notifier) {
    showDialog<void>(
      context: context,
      builder: (BuildContext ctx) => AlertDialog(
        title: const Text('恢复默认设置'),
        content: const Text(
          '根目录、Java、内存、下载、外观、AI 授权全部回到默认值，并立刻写进设置文件。\n'
          '已经装好的实例和模组不受影响——这里改的只是默认值与偏好。',
        ),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () {
              Navigator.of(ctx).pop();
              notifier.resetToDefaults();
              _root.clear();
              _java.clear();
            },
            child: const Text('恢复'),
          ),
        ],
      ),
    );
  }
}

/// 强制 Java 大版本那一行的说明。
String _javaMajorHint(int major) => switch (major) {
  8 => '8：1.16.5 及以下的版本需要它',
  17 => '17：1.17–1.20.4 需要它',
  21 => '21：1.20.5 及以上需要它',
  _ => '自动：按版本挑（1.20.5+ → 21、1.17–1.20.4 → 17、更早 → 8）',
};

/// 下载源说明。**镜像不承诺与官方同步**，这句要写清楚。
String downloadMirrorHint(String id) => switch (id) {
  'bmclapi' => 'BMCLAPI：国内快，但版本清单偶尔滞后，新版本发布当天可能还没有',
  _ => 'Mojang 官方：最准，国内直连可能很慢',
};

class _Group extends StatelessWidget {
  const _Group({required this.title, required this.children});

  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: TapSpace.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            title,
            style: const TextStyle(
              fontSize: TapFont.title,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: TapSpace.xs),
          ...children,
        ],
      ),
    );
  }
}

class _Divider extends StatelessWidget {
  const _Divider();

  @override
  Widget build(BuildContext context) =>
      const Divider(color: TapColors.divider, height: 1);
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

/// 一行等宽路径 + 失败时的原文。
class _PathLine extends StatelessWidget {
  const _PathLine({required this.future});

  final AsyncValue<String> future;

  @override
  Widget build(BuildContext context) {
    return switch (future) {
      AsyncValue<String>(:final String value) => SelectableText(
        value,
        style: const TextStyle(
          fontSize: TapFont.caption,
          fontFamily: 'monospace',
          color: TapColors.textPrimary,
        ),
      ),
      AsyncValue<String>(:final Object error) => Text(
        '读不到：$error',
        style: const TextStyle(
          fontSize: TapFont.caption,
          color: TapColors.danger,
        ),
      ),
      _ => const Text(
        '读取中…',
        style: TextStyle(
          fontSize: TapFont.caption,
          color: TapColors.textTertiary,
        ),
      ),
    };
  }
}

/// 页脚：设置文件到底落在哪。
class _PathNote extends StatelessWidget {
  const _PathNote({required this.future});

  final AsyncValue<String> future;

  @override
  Widget build(BuildContext context) {
    final String text = switch (future) {
      AsyncValue<String>(:final String value) => '设置文件：$value',
      AsyncValue<String>(:final Object error) => '设置文件路径读不到：$error',
      _ => '设置文件：读取中…',
    };
    return Text(
      text,
      style: const TextStyle(
        fontSize: TapFont.caption,
        color: TapColors.textTertiary,
        fontFamily: 'monospace',
      ),
    );
  }
}
