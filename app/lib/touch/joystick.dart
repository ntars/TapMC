import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../theme/tokens.dart';

/// 虚拟摇杆（Android 触控层，M4 接入）。
///
/// 输出归一化向量：x 为右、y 为前，长度 ≤1。松手回零。
/// 用 `Alignment` 而不是 Offset，方便外层按相对坐标摆放。
class Joystick extends StatefulWidget {
  const Joystick({super.key, this.size = 132, this.onChanged});

  final double size;
  final ValueChanged<Offset>? onChanged;

  @override
  State<Joystick> createState() => _JoystickState();
}

class _JoystickState extends State<Joystick> {
  Offset _value = Offset.zero;

  void _update(Offset local) {
    final double radius = widget.size / 2;
    final Offset center = Offset(radius, radius);
    Offset delta = local - center;
    if (delta.distance > radius) {
      delta = delta / delta.distance * radius;
    }
    // 归一化到 [-1,1]，y 轴取反（屏幕向下为正，摇杆向前为正）。
    final Offset next = Offset(delta.dx / radius, -delta.dy / radius);
    setState(() => _value = next);
    widget.onChanged?.call(next);
  }

  void _release() {
    setState(() => _value = Offset.zero);
    widget.onChanged?.call(Offset.zero);
  }

  @override
  Widget build(BuildContext context) {
    final double r = widget.size / 2;
    final double knob = widget.size * 0.34;
    return GestureDetector(
      onPanDown: (DragDownDetails d) => _update(d.localPosition),
      onPanUpdate: (DragUpdateDetails d) => _update(d.localPosition),
      onPanEnd: (_) => _release(),
      onPanCancel: _release,
      child: SizedBox(
        width: widget.size,
        height: widget.size,
        child: Stack(
          alignment: Alignment.center,
          children: <Widget>[
            Container(
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: TapColors.surface.withValues(alpha: 0.55),
                border: Border.all(color: TapColors.divider),
              ),
            ),
            // 摇杆头位置：与 _value 同尺度，视觉与输出一致。
            Transform.translate(
              offset: Offset(
                _value.dx * (r - knob / 2),
                -_value.dy * (r - knob / 2),
              ),
              child: Container(
                width: knob,
                height: knob,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: TapColors.primary.withValues(alpha: 0.75),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// 把摇杆向量转成 Minecraft 的前后/左右输入（-1/0/1）。
/// 死区 0.25：手指轻微抖动不该让角色漂移。
({int forward, int strafe}) toMoveInput(Offset v, {double deadZone = 0.25}) {
  final double len = math.sqrt(v.dx * v.dx + v.dy * v.dy);
  if (len < deadZone) {
    return (forward: 0, strafe: 0);
  }
  final int forward = v.dy > deadZone ? 1 : (v.dy < -deadZone ? -1 : 0);
  final int strafe = v.dx > deadZone ? 1 : (v.dx < -deadZone ? -1 : 0);
  return (forward: forward, strafe: strafe);
}
