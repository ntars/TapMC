import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../state/settings_provider.dart';
import '../../theme/tokens.dart';
import '../shell/section_scaffold.dart';

/// AI 页。R-TAP-06：默认全关，逐项授权，随时可撤。
///
/// 这里把“总闸 + 四项能力”直接摆出来，让用户一眼看到哪些能力在跑。
class AiPage extends ConsumerWidget {
  const AiPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final Settings s = ref.watch(settingsProvider);
    final SettingsNotifier notifier = ref.read(settingsProvider.notifier);

    return SectionScaffold(
      title: 'AI 陪玩',
      subtitle: s.aiEnabled
          ? '已开启 · ${s.aiFeatures.length} 项能力授权'
          : '默认关闭，所有能力需逐项授权',
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Card(
              child: SwitchListTile.adaptive(
                value: s.aiEnabled,
                onChanged: notifier.setAiEnabled,
                title: const Text('启用 AI'),
                subtitle: const Text(
                  '关闭时不发出任何网络请求；关闭会同时撤销全部单项授权',
                  style: TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textSecondary,
                  ),
                ),
              ),
            ),
            const SizedBox(height: TapSpace.md),
            for (final AiFeature f in AiFeature.values)
              SwitchListTile.adaptive(
                value: s.aiFeatures.contains(f),
                onChanged: s.aiEnabled
                    ? (bool on) => notifier.toggleFeature(f, on)
                    : null,
                title: Text(_featureLabel(f)),
                subtitle: Text(
                  _featureDesc(f),
                  style: const TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textSecondary,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  static String _featureLabel(AiFeature f) => switch (f) {
    AiFeature.chat => '对话陪玩',
    AiFeature.gameState => '读取游戏状态',
    AiFeature.recipeHelp => '合成建议',
    AiFeature.webLookup => '联网检索',
  };

  static String _featureDesc(AiFeature f) => switch (f) {
    AiFeature.chat => '把聊天内容发给模型，在本机渲染回复',
    AiFeature.gameState => '只读：血量、坐标、背包（不含存档）',
    AiFeature.recipeHelp => '本地配方库查询，默认不出网',
    AiFeature.webLookup => '会出网检索，结果可能不准确',
  };
}
