import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/progress.dart';
import '../../state/download_provider.dart';
import '../../theme/tokens.dart';
import '../shell/section_scaffold.dart';

/// 下载/安装页。M0 只展示进度模型，不接真实下载（M1 接 `tapmc-install`）。
class DownloadPage extends ConsumerWidget {
  const DownloadPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final TaskProgress progress = ref.watch(taskProgressProvider);
    final bool running = ref.watch(taskRunningProvider);

    return SectionScaffold(
      title: '下载',
      subtitle: '获取版本清单、补全依赖、校验哈希',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560),
            child: Card(
              child: Padding(
                padding: const EdgeInsets.all(TapSpace.lg),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Row(
                      children: <Widget>[
                        const Expanded(child: Text('版本')),
                        Text(
                          running ? progress.stage.label : '空闲',
                          style: TextStyle(
                            fontSize: TapFont.caption,
                            color: running
                                ? TapColors.primary
                                : TapColors.textSecondary,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: TapSpace.sm),
                    if (progress.total > 0)
                      LinearProgressIndicator(
                        value: progress.fraction,
                        minHeight: 6,
                        borderRadius: BorderRadius.circular(TapRadius.sm),
                      ),
                    const SizedBox(height: TapSpace.md),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: <Widget>[
                        Text(
                          '${progress.done} / ${progress.total}',
                          style: const TextStyle(
                            fontSize: TapFont.caption,
                            color: TapColors.textSecondary,
                          ),
                        ),
                        Text(
                          progress.percentText,
                          style: const TextStyle(fontSize: TapFont.caption),
                        ),
                      ],
                    ),
                    if (progress.failure != null) ...<Widget>[
                      const SizedBox(height: TapSpace.sm),
                      Text(
                        progress.failure!,
                        style: const TextStyle(
                          fontSize: TapFont.caption,
                          color: TapColors.danger,
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: TapSpace.xl),
          const Text(
            '安装流程（M1）：manifest → version json → assetIndex → 缺失文件下载 → SHA1 校验 → 落盘。',
            style: TextStyle(
              fontSize: TapFont.caption,
              color: TapColors.textSecondary,
            ),
          ),
        ],
      ),
    );
  }
}
