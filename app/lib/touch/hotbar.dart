import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// 快捷栏：9 格，与 MC 热栏一一对应。选中格高亮。
class Hotbar extends StatelessWidget {
  const Hotbar({super.key, this.selected = 0, this.slots = 9, this.onSelect});

  final int selected;
  final int slots;
  final ValueChanged<int>? onSelect;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(TapSpace.xs),
      decoration: BoxDecoration(
        color: TapColors.surface.withValues(alpha: 0.7),
        borderRadius: BorderRadius.circular(TapRadius.sm),
        border: Border.all(color: TapColors.divider),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          for (int i = 0; i < slots; i++)
            GestureDetector(
              onTap: () => onSelect?.call(i),
              child: Container(
                width: 36,
                height: 36,
                margin: const EdgeInsets.symmetric(horizontal: 1),
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: i == selected
                      ? TapColors.surfaceAlt
                      : Colors.transparent,
                  borderRadius: BorderRadius.circular(TapRadius.sm - 2),
                  border: Border.all(
                    color: i == selected
                        ? TapColors.primary
                        : TapColors.divider,
                  ),
                ),
                child: Text(
                  '${i + 1}',
                  style: TextStyle(
                    fontSize: TapFont.caption,
                    color: i == selected
                        ? TapColors.textPrimary
                        : TapColors.textSecondary,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
