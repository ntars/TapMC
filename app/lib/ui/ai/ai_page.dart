import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';
import '../shell/section_scaffold.dart';

/// AI 页（手册 §6.10）。
///
/// 这个页面的目标不是「展示 AI 能做什么」，是**让用户一眼看清哪些能力在跑、
/// 每一项会动什么**。所以每一项下面跟的是「它到底会动什么」，
/// 而不是一句「智能辅助」。
///
/// R-TAP-06：总闸关时六项全部禁用；关总闸同时撤销全部单项授权。
class AiPage extends ConsumerWidget {
  const AiPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final Settings s = ref.watch(settingsProvider);
    final SettingsNotifier notifier = ref.read(settingsProvider.notifier);

    return SectionScaffold(
      title: 'AI',
      subtitle: s.aiEnabled
          ? '已开启 · ${s.aiFeatures.length}/6 项能力已授权'
          : '默认关闭。关闭时不发出任何网络请求',
      actions: <Widget>[
        if (s.aiFeatures.isNotEmpty)
          TextButton(
            onPressed: notifier.revokeAllFeatures,
            child: const Text('撤销全部授权'),
          ),
      ],
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680),
        child: ListView(
          children: <Widget>[
            _MasterSwitch(
              enabled: s.aiEnabled,
              onChanged: notifier.setAiEnabled,
            ),
            const SizedBox(height: TapSpace.lg),
            for (final AiFeature f in AiFeature.values) ...<Widget>[
              _FeatureTile(
                feature: f,
                enabled: s.aiEnabled,
                granted: s.aiFeatures.contains(f),
                onChanged: (bool on) => notifier.toggleFeature(f, on),
              ),
              const SizedBox(height: TapSpace.sm),
            ],
            const SizedBox(height: TapSpace.lg),
            const _AiSafetyNote(),
          ],
        ),
      ),
    );
  }
}

class _MasterSwitch extends StatelessWidget {
  const _MasterSwitch({required this.enabled, required this.onChanged});

  final bool enabled;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: SwitchListTile.adaptive(
        value: enabled,
        onChanged: onChanged,
        title: const Text('启用 AI'),
        subtitle: const Text(
          '关闭时不发出任何网络请求；关闭会同时撤销全部六项授权',
          style: TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.textSecondary,
          ),
        ),
      ),
    );
  }
}

class _FeatureTile extends StatelessWidget {
  const _FeatureTile({
    required this.feature,
    required this.enabled,
    required this.granted,
    required this.onChanged,
  });

  final AiFeature feature;
  final bool enabled;
  final bool granted;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: SwitchListTile.adaptive(
        value: granted,
        // 总闸关时禁用而不是隐藏：隐藏会让人以为「没有这个功能」，
        // 禁用加一行说明才让人知道「有，但你还没开总闸」。
        onChanged: enabled ? onChanged : null,
        title: Row(
          children: <Widget>[
            Flexible(child: Text(feature.label)),
            if (feature.writesDisk) ...<Widget>[
              const SizedBox(width: TapSpace.sm),
              const _Badge(label: '写磁盘'),
            ],
            if (feature.needsPerActionConfirm) ...<Widget>[
              const SizedBox(width: TapSpace.sm),
              const _Badge(label: '逐动作确认'),
            ],
          ],
        ),
        subtitle: Text(
          enabled ? feature.detail : '${feature.detail}\n（需先开启上方总闸）',
          style: const TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.textSecondary,
            height: 1.5,
          ),
        ),
      ),
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: TapSpace.xs, vertical: 1),
      decoration: BoxDecoration(
        color: TapColors.warning.withValues(alpha: 0.14),
        borderRadius: BorderRadius.circular(TapRadius.sm),
        border: Border.all(color: TapColors.warning.withValues(alpha: 0.4)),
      ),
      child: Text(
        label,
        style: const TextStyle(
          fontSize: 10,
          color: TapColors.warning,
          height: 1.4,
        ),
      ),
    );
  }
}

/// 安全说明放底部而不是顶部：顶部挡操作，
/// 底部是「你已经看完所有开关，现在告诉你兜底是什么」。
class _AiSafetyNote extends StatelessWidget {
  const _AiSafetyNote();

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(TapSpace.lg),
      decoration: BoxDecoration(
        color: TapColors.surfaceAlt,
        borderRadius: BorderRadius.circular(TapRadius.md),
        border: Border.all(color: TapColors.divider),
      ),
      child: const Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            '关掉 AI 之后，产品仍然完整可用',
            style: TextStyle(
              fontSize: TapFont.body,
              color: TapColors.textPrimary,
              fontWeight: FontWeight.w600,
            ),
          ),
          SizedBox(height: TapSpace.sm),
          Text(
            '装模组、启动游戏、开服台七区、崩溃本地规则分析都不依赖 AI。'
            'AI 挂了只会少一个「更好的解释」，不会少一个功能。\n'
            'AI 只能调用已登记的工具；执行任意命令这类工具默认不进入模型可见列表。',
            style: TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textSecondary,
              height: 1.6,
            ),
          ),
        ],
      ),
    );
  }
}
