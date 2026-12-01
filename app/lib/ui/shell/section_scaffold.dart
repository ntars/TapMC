import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';

/// 每个功能区的统一骨架：标题 + 副标题 + 右上动作 + 内容。
///
/// 统一在这里做，页面里只写内容，避免六个页面各写一套间距导致视觉漂移。
class SectionScaffold extends StatelessWidget {
  const SectionScaffold({
    super.key,
    required this.title,
    this.subtitle,
    this.actions = const <Widget>[],
    required this.child,
  });

  final String title;
  final String? subtitle;
  final List<Widget> actions;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        TapSpace.xl,
        TapSpace.xl,
        TapSpace.xl,
        TapSpace.lg,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final Widget heading = Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    title,
                    style: Theme.of(context).textTheme.headlineMedium,
                  ),
                  if (subtitle != null) ...<Widget>[
                    const SizedBox(height: TapSpace.xs),
                    Text(
                      subtitle!,
                      style: const TextStyle(
                        fontSize: TapFont.caption,
                        color: TapColors.textSecondary,
                      ),
                    ),
                  ],
                ],
              );
              if (actions.isEmpty) {
                return heading;
              }
              // 窄屏（手机 390dp）标题与动作并排会溢出：标题独占一行，
              // 动作换到下一行并且自己会折行。
              if (constraints.maxWidth < 560) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    heading,
                    const SizedBox(height: TapSpace.md),
                    Wrap(
                      spacing: TapSpace.sm,
                      runSpacing: TapSpace.sm,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: actions,
                    ),
                  ],
                );
              }
              return Row(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: <Widget>[
                  Expanded(child: heading),
                  ...actions,
                ],
              );
            },
          ),
          const SizedBox(height: TapSpace.xl),
          Expanded(child: child),
        ],
      ),
    );
  }
}

/// 空态：一个图标 + 一句话 + 可选按钮。六个区在没有实例/服务端时都用它。
class EmptyHint extends StatelessWidget {
  const EmptyHint({
    super.key,
    required this.icon,
    required this.message,
    this.action,
  });

  final IconData icon;
  final String message;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Icon(icon, size: 44, color: TapColors.textSecondary),
          const SizedBox(height: TapSpace.lg),
          Text(
            message,
            textAlign: TextAlign.center,
            style: const TextStyle(
              fontSize: TapFont.body,
              color: TapColors.textSecondary,
            ),
          ),
          if (action != null) ...<Widget>[
            const SizedBox(height: TapSpace.lg),
            action!,
          ],
        ],
      ),
    );
  }
}
