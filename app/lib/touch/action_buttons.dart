import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// 触控动作定义。`key` 与 Rust 侧注入的按键绑定一致（M4 联调点）。
enum TouchAction {
  jump(label: '跳', key: 'space'),
  sneak(label: '潜', key: 'shift'),
  sprint(label: '疾', key: 'ctrl'),
  attack(label: '攻', key: 'attack'),
  use(label: '用', key: 'use'),
  inventory(label: '包', key: 'inventory');

  const TouchAction({required this.label, required this.key});

  final String label;
  final String key;
}

/// 右侧动作按钮组：菱形排布，拇指自然落位。
class ActionButtons extends StatelessWidget {
  const ActionButtons({super.key, this.onPressed});

  final ValueChanged<TouchAction>? onPressed;

  static const List<TouchAction> _layout = <TouchAction>[
    TouchAction.sneak,
    TouchAction.jump,
    TouchAction.sprint,
    TouchAction.attack,
    TouchAction.use,
    TouchAction.inventory,
  ];

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: TapSpace.sm,
      runSpacing: TapSpace.sm,
      alignment: WrapAlignment.end,
      children: <Widget>[
        for (final TouchAction a in _layout)
          _RoundButton(label: a.label, onTap: () => onPressed?.call(a)),
      ],
    );
  }
}

class _RoundButton extends StatelessWidget {
  const _RoundButton({required this.label, required this.onTap});

  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: onTap,
      child: Container(
        width: 56,
        height: 56,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: TapColors.surfaceAlt.withValues(alpha: 0.8),
          border: Border.all(color: TapColors.divider),
        ),
        child: Text(label, style: const TextStyle(fontSize: TapFont.body)),
      ),
    );
  }
}
