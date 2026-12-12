import 'dart:async';
import 'dart:convert' as json;
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../rust/api/game.dart' as game;
import '../../theme/tokens.dart';
import '../shell/display_capability.dart';
import 'edge_panel.dart';

/// 移动端游戏页面（T-M4-06…T-M4-12 UI 层）。
///
/// 桌面端仍使用原有游戏启动页面；移动端显示触控布局：
/// 虚拟摇杆 + 动作按钮 + 快捷栏 + 侧拉面板。
class MobileGamePage extends ConsumerStatefulWidget {
  const MobileGamePage({super.key, required this.instanceId});

  final String instanceId;

  @override
  ConsumerState<MobileGamePage> createState() => _MobileGamePageState();
}

class _MobileGamePageState extends ConsumerState<MobileGamePage> {
  EdgePanelSide _side = EdgePanelSide.left;
  bool _panelOpen = false;

  /// 摇杆状态。
  double _joystickAngle = 0;
  double _joystickMagnitude = 0;

  /// 快捷栏选中槽位。
  int _hotbarSlot = 0;

  /// 布局编辑器模式。
  bool _layoutEditing = false;

  /// 布局列表（从文件加载）。
  List<Map<String, dynamic>> _layouts = [];

  /// 当前布局名。
  String? _currentLayout;

  @override
  void initState() {
    super.initState();
    _loadLayouts();
  }

  Future<void> _loadLayouts() async {
    try {
      final saved = await game.loadTouchLayout(instanceId: widget.instanceId);
      if (saved != null) {
        final parsed = json.jsonDecode(saved) as List<dynamic>;
        setState(() {
          _layouts = parsed.cast<Map<String, dynamic>>();
          if (_layouts.isNotEmpty) {
            _currentLayout = _layouts.first['name'] as String?;
          }
        });
      }
    } catch (e) {
      // 无保存布局，使用默认布局。
    }
  }

  Future<void> _saveLayout(String name) async {
    try {
      game.saveTouchLayout(
        instanceId: widget.instanceId,
        name: name,
        layoutJson: json.jsonEncode(_buildLayoutJson()),
      );
      if (mounted) {
        setState(() {
          _layouts.add({'name': name, 'widgets': _buildWidgetsList()});
          _currentLayout = name;
        });
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('保存布局失败：$e')),
        );
      }
    }
  }

  Map<String, dynamic> _buildLayoutJson() {
    return {
      'hotbarSlot': _hotbarSlot,
      'joystickAngle': _joystickAngle,
      'joystickMagnitude': _joystickMagnitude,
    };
  }

  List<Map<String, dynamic>> _buildWidgetsList() {
    return [
      {'type': 'joystick', 'angle': _joystickAngle, 'magnitude': _joystickMagnitude},
      {'type': 'hotbar', 'slot': _hotbarSlot},
    ];
  }

  void _togglePanel() {
    setState(() {
      _panelOpen = !_panelOpen;
    });
  }

  void _onEdgePanelSelect(EdgePanelItem item) {
    setState(() {
      _panelOpen = false;
    });
    switch (item) {
      case EdgePanelItem.backToLauncher:
        // TODO: 返回启动器（T-M4-01 JVM 接入后实现）
        break;
      case EdgePanelItem.switchInstance:
        // TODO: 实例切换
        break;
      case EdgePanelItem.touchLayout:
        setState(() {
          _layoutEditing = !_layoutEditing;
        });
        break;
      case EdgePanelItem.logs:
        // TODO: 日志查看
        break;
      case EdgePanelItem.screenshot:
        // TODO: 截图（T-M4-02 GL4ES 接入后实现）
        break;
      case EdgePanelItem.settings:
        // TODO: 游戏内设置
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: TapColors.bg,
      body: Stack(
        children: <Widget>[
          // 游戏画面区域（T-M4-01…T-M4-05：JVM + GL4ES + EGL 接入后渲染 MC 画面）。
          // 当前为占位：黑色背景 + 提示文字。
          Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                const Icon(
                  Icons.gamepad_outlined,
                  size: 64,
                  color: TapColors.textSecondary,
                ),
                const SizedBox(height: TapSpace.lg),
                Text(
                  '游戏画面区域',
                  style: TextStyle(
                    fontSize: TapFont.body,
                    color: TapColors.textSecondary,
                  ),
                ),
                const SizedBox(height: TapSpace.sm),
                Text(
                  'T-M4-01…T-M4-05：JVM / GL4ES / EGL / LWJGL 接入后显示 Minecraft 画面',
                  style: TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textTertiary,
                  ),
                ),
              ],
            ),
          ),

          // 触控布局层（T-M4-06…T-M4-12）。
          if (!_layoutEditing) ...<Widget>[
            // 虚拟摇杆（T-M4-06）。
            _JoystickWidget(
              onMove: (angle, magnitude) {
                setState(() {
                  _joystickAngle = angle;
                  _joystickMagnitude = magnitude;
                });
              },
            ),

            // 动作按钮（T-M4-07）。
            _ActionButtonsWidget(
              onMine: () => _sendInput('mine'),
              onPlace: () => _sendInput('place'),
              onJump: () => _sendInput('jump'),
              onSneak: () => _sendInput('sneak'),
              onAttack: () => _sendInput('attack'),
              onUse: () => _sendInput('use'),
            ),

            // 快捷栏（T-M4-06）。
            _HotbarWidget(
              slot: _hotbarSlot,
              onSlotChange: (slot) {
                setState(() {
                  _hotbarSlot = slot;
                });
              },
            ),

            // 侧拉面板触发热区。
            Positioned(
              top: 0,
              left: 0,
              bottom: 0,
              width: DisplayCapability.isMobile
                  ? MediaQuery.sizeOf(context).width * 0.15
                  : 0,
              child: GestureDetector(
                onPanStart: (_) => _togglePanel(),
                child: Container(color: Colors.transparent),
              ),
            ),

            // 侧拉面板。
            if (_panelOpen)
              EdgePanel(
                side: _side,
                onSelect: _onEdgePanelSelect,
                onDismiss: _togglePanel,
              ),

            // 帧率显示（T-M4-11）。
            Positioned(
              top: TapSpace.sm,
              right: TapSpace.sm,
              child: Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: TapSpace.sm,
                  vertical: TapSpace.xs,
                ),
                decoration: BoxDecoration(
                  color: TapColors.surface.withValues(alpha: 0.7),
                  borderRadius: BorderRadius.circular(TapSpace.xs),
                ),
                child: const Text(
                  'FPS: --', // TODO: 从游戏进程采集帧率
                  style: TextStyle(
                    fontSize: TapFont.caption,
                    color: TapColors.textSecondary,
                  ),
                ),
              ),
            ),
          ] else ...<Widget>[
            // 布局编辑器（T-M4-08）。
            _LayoutEditor(
              layouts: _layouts,
              currentLayout: _currentLayout,
              onSave: (name) => _saveLayout(name),
              onLoad: (name) {
                final layout = _layouts.firstWhere(
                  (l) => l['name'] == name,
                  orElse: () => <String, dynamic>{},
                );
                setState(() {
                  _layoutEditing = false;
                });
              },
              onDelete: (name) {
                setState(() {
                  _layouts.removeWhere((l) => l['name'] == name);
                  if (_currentLayout == name && _layouts.isNotEmpty) {
                    _currentLayout = _layouts.first['name'] as String?;
                  }
                });
              },
            ),
          ],

          // 游戏进程隔离提示（T-M4-12）。
          // 当游戏崩溃时，UI 应仍在并显示崩溃分析。
        ],
      ),
    );
  }

  void _sendInput(String action) {
    // TODO: T-M4-09 输入注入 — 触控事件 → MC 输入事件
    // 需要通过 JNI 调用 Minecraft 的 InputHandler
  }

  @override
  void dispose() {
    super.dispose();
  }
}

/// 虚拟摇杆组件（T-M4-06）。
class _JoystickWidget extends StatelessWidget {
  const _JoystickWidget({required this.onMove});

  final void Function(double angle, double magnitude) onMove;

  @override
  Widget build(BuildContext context) {
    return Positioned(
      bottom: TapSpace.xl * 4,
      left: TapSpace.xl,
      child: GestureDetector(
        onPanStart: (_) {},
        onPanUpdate: (details) {
          // 计算摇杆角度和幅度。
          final position = details.localPosition;
          final double magnitude = math.sqrt(position.dx * position.dx +
                  position.dy * position.dy);
          final double angle = position.dy != 0 || position.dx != 0
              ? math.atan2(position.dy, position.dx)
              : 0;
          onMove(angle, magnitude);
        },
        child: Container(
          width: 120,
          height: 120,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: TapColors.surface.withValues(alpha: 0.5),
            border: Border.all(
              color: TapColors.primary.withValues(alpha: 0.5),
              width: 2,
            ),
          ),
          child: Center(
            child: Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: TapColors.primary.withValues(alpha: 0.8),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// 动作按钮组件（T-M4-07）。
class _ActionButtonsWidget extends StatelessWidget {
  const _ActionButtonsWidget({
    required this.onMine,
    required this.onPlace,
    required this.onJump,
    required this.onSneak,
    required this.onAttack,
    required this.onUse,
  });

  final VoidCallback onMine;
  final VoidCallback onPlace;
  final VoidCallback onJump;
  final VoidCallback onSneak;
  final VoidCallback onAttack;
  final VoidCallback onUse;

  @override
  Widget build(BuildContext context) {
    return Positioned(
      bottom: TapSpace.xl * 4,
      right: TapSpace.xl,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          // 跳跃按钮（最大）。
          _ActionButton(label: '跳', icon: Icons.arrow_upward, onPressed: onJump),
          const SizedBox(height: TapSpace.sm),
          // 潜行按钮。
          _ActionButton(label: '潜', icon: Icons.arrow_downward, onPressed: onSneak),
          const SizedBox(height: TapSpace.xl),
          // 攻击/使用按钮（左右排列）。
          Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              _ActionButton(label: '攻', icon: Icons.sports_mma, onPressed: onAttack),
              const SizedBox(width: TapSpace.sm),
              _ActionButton(label: '用', icon: Icons.touch_app, onPressed: onUse),
            ],
          ),
          const SizedBox(height: TapSpace.xl),
          // 挖/放按钮（左右排列）。
          Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              _ActionButton(label: '挖', icon: Icons.minimize, onPressed: onMine),
              const SizedBox(width: TapSpace.sm),
              _ActionButton(label: '放', icon: Icons.maximize, onPressed: onPlace),
            ],
          ),
        ],
      ),
    );
  }
}

class _ActionButton extends StatelessWidget {
  const _ActionButton({
    required this.label,
    required this.icon,
    required this.onPressed,
  });

  final String label;
  final IconData icon;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: 56,
      height: 56,
      child: ElevatedButton(
        onPressed: onPressed,
        style: ElevatedButton.styleFrom(
          backgroundColor: TapColors.surface.withValues(alpha: 0.7),
          shape: const CircleBorder(),
        ),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: <Widget>[
            Icon(icon, size: 20, color: TapColors.textPrimary),
            Text(
              label,
              style: const TextStyle(fontSize: 10),
            ),
          ],
        ),
      ),
    );
  }
}

/// 快捷栏组件（T-M4-06）。
class _HotbarWidget extends StatelessWidget {
  const _HotbarWidget({required this.slot, required this.onSlotChange});

  final int slot;
  final ValueChanged<int> onSlotChange;

  @override
  Widget build(BuildContext context) {
    return Positioned(
      bottom: TapSpace.sm,
      left: 0,
      right: 0,
      child: Center(
        child: Container(
          padding: const EdgeInsets.all(TapSpace.sm),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: List.generate(9, (i) {
              final isSelected = i == slot;
              return Container(
                width: 40,
                height: 40,
                margin: const EdgeInsets.all(2),
                decoration: BoxDecoration(
                  border: Border.all(
                    color: isSelected
                        ? TapColors.primary
                        : TapColors.textTertiary.withValues(alpha: 0.3),
                    width: isSelected ? 2 : 1,
                  ),
                  color: TapColors.surface.withValues(alpha: 0.5),
                ),
                child: Center(
                  child: Text(
                    '${i + 1}',
                    style: TextStyle(
                      fontSize: TapFont.caption,
                      color: isSelected
                          ? TapColors.primary
                          : TapColors.textSecondary,
                    ),
                  ),
                ),
              );
            }),
          ),
        ),
      ),
    );
  }
}

/// 布局编辑器（T-M4-08）。
class _LayoutEditor extends StatelessWidget {
  const _LayoutEditor({
    required this.layouts,
    required this.currentLayout,
    required this.onSave,
    required this.onLoad,
    required this.onDelete,
  });

  final List<Map<String, dynamic>> layouts;
  final String? currentLayout;
  final Future<void> Function(String name) onSave;
  final ValueChanged<String> onLoad;
  final ValueChanged<String> onDelete;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('触控布局编辑器'),
        actions: <Widget>[
          TextButton(
            onPressed: () => onLoad(currentLayout ?? ''),
            child: const Text('完成'),
          ),
        ],
      ),
      body: layouts.isEmpty
          ? const Center(child: Text('暂无保存的布局'))
          : ListView.builder(
              itemCount: layouts.length,
              itemBuilder: (context, index) {
                final layout = layouts[index];
                final name = layout['name'] as String;
                return ListTile(
                  title: Text(name),
                  subtitle: Text('槽位: ${layout['hotbarSlot'] ?? '-'}'),
                  trailing: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      TextButton(
                        onPressed: () => onLoad(name),
                        child: const Text('加载'),
                      ),
                      IconButton(
                        icon: const Icon(Icons.delete_outline),
                        onPressed: () => onDelete(name),
                      ),
                    ],
                  ),
                );
              },
            ),
      floatingActionButton: FloatingActionButton(
        onPressed: () => _showSaveDialog(context),
        child: const Icon(Icons.add),
      ),
    );
  }

  void _showSaveDialog(BuildContext context) {
    final controller = TextEditingController();
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('保存布局'),
        content: TextField(
          controller: controller,
          decoration: const InputDecoration(
            hintText: '布局名称',
          ),
        ),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('取消'),
          ),
          TextButton(
            onPressed: () {
              final name = controller.text.trim();
              if (name.isNotEmpty) {
                onSave(name);
                Navigator.pop(ctx);
              }
            },
            child: const Text('保存'),
          ),
        ],
      ),
    );
  }
}
