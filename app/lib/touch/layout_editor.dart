import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// 触控元素在屏幕上的归一化位置（0..1），存到实例配置里跨设备复用。
class TouchLayout {
  const TouchLayout({
    this.joystick = const Offset(0.16, 0.72),
    this.actions = const Offset(0.82, 0.70),
    this.hotbar = const Offset(0.5, 0.92),
  });

  final Offset joystick;
  final Offset actions;
  final Offset hotbar;

  TouchLayout move(TouchSlot slot, Offset v) => TouchLayout(
    joystick: slot == TouchSlot.joystick ? v : joystick,
    actions: slot == TouchSlot.actions ? v : actions,
    hotbar: slot == TouchSlot.hotbar ? v : hotbar,
  );
}

enum TouchSlot { joystick, actions, hotbar }

/// 布局编辑器：拖动三个控件组重排，位置夹在 0.05–0.95 防止拖出屏幕。
class LayoutEditor extends StatefulWidget {
  const LayoutEditor({
    super.key,
    this.initial = const TouchLayout(),
    this.onChanged,
  });

  final TouchLayout initial;
  final ValueChanged<TouchLayout>? onChanged;

  @override
  State<LayoutEditor> createState() => _LayoutEditorState();
}

class _LayoutEditorState extends State<LayoutEditor> {
  late TouchLayout _layout = widget.initial;

  void _drag(TouchSlot slot, Offset delta, Size viewport) {
    final Offset base = switch (slot) {
      TouchSlot.joystick => _layout.joystick,
      TouchSlot.actions => _layout.actions,
      TouchSlot.hotbar => _layout.hotbar,
    };
    final Offset next = Offset(
      (base.dx + delta.dx / viewport.width).clamp(0.05, 0.95),
      (base.dy + delta.dy / viewport.height).clamp(0.05, 0.95),
    );
    setState(() => _layout = _layout.move(slot, next));
    widget.onChanged?.call(_layout);
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints c) {
        final Size size = Size(c.maxWidth, c.maxHeight);
        return Stack(
          children: <Widget>[
            for (final TouchSlot slot in TouchSlot.values)
              Positioned(
                left: _pos(slot).dx * size.width - 40,
                top: _pos(slot).dy * size.height - 40,
                child: GestureDetector(
                  onPanUpdate: (DragUpdateDetails d) =>
                      _drag(slot, d.delta, size),
                  child: Container(
                    width: 80,
                    height: 80,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: TapColors.surfaceAlt.withValues(alpha: 0.85),
                      borderRadius: BorderRadius.circular(TapRadius.md),
                      border: Border.all(
                        color: TapColors.primary.withValues(alpha: 0.5),
                      ),
                    ),
                    child: Text(switch (slot) {
                      TouchSlot.joystick => '摇杆',
                      TouchSlot.actions => '动作',
                      TouchSlot.hotbar => '快捷栏',
                    }, style: const TextStyle(fontSize: TapFont.caption)),
                  ),
                ),
              ),
          ],
        );
      },
    );
  }

  Offset _pos(TouchSlot slot) => switch (slot) {
    TouchSlot.joystick => _layout.joystick,
    TouchSlot.actions => _layout.actions,
    TouchSlot.hotbar => _layout.hotbar,
  };
}
