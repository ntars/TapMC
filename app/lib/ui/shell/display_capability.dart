import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/tokens.dart';

/// 平台的显示形态能力（手册 §1.5 / §2.9）。
///
/// 为什么要有这个抽象：画中画、多标签、全屏铺满三件事的实现路径完全不同，
/// 但 UI 需要知道「本端能不能做」，否则每个页面都要写一遍 `Platform.isAndroid`。
enum DisplayForm {
  /// 画中画：桌面三端。移动端没有窗口概念，Web 受 PiP API 限制（只能浮视频）。
  pictureInPicture,

  /// 多标签页：桌面三端。移动端是单栈导航，Web 的标签由浏览器管。
  tabs,

  /// 全屏 / 铺满：桌面三端有「全屏」与「铺满」两档；移动端只有「铺满」（沉浸式）。
  fullscreen,

  /// 游戏内侧拉菜单：移动三端。
  edgePanel,
}

/// 本端支持哪些显示形态。
///
/// 判定依据是平台能力，不是「我们想不想做」——
/// 移动端没有 `NSWindow.level` 这种窗口层级 API，写 `true` 只会得到一个假的开关。
abstract final class DisplayCapability {
  /// 桌面三端：Windows / macOS / Linux。Web 上 `defaultTargetPlatform`
  /// 会返回宿主 OS，所以必须先用 `kIsWeb` 挡掉，否则浏览器里会误判成桌面。
  static bool get isDesktop =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.windows ||
          defaultTargetPlatform == TargetPlatform.macOS ||
          defaultTargetPlatform == TargetPlatform.linux);

  /// 移动三端：Android / iOS / 鸿蒙（鸿蒙在 Flutter 侧按 Android 通道处理）。
  static bool get isMobile =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.android ||
          defaultTargetPlatform == TargetPlatform.iOS);

  static bool supports(DisplayForm form) => switch (form) {
    // 画中画要接管窗口句柄与层级，只有桌面有这种东西。
    DisplayForm.pictureInPicture => isDesktop,
    // 多标签是 Flutter 内部 Navigator，桌面用；移动端一屏一栈更符合直觉。
    DisplayForm.tabs => isDesktop,
    // 全屏两档（独占 / 铺满）桌面才有；移动端只有沉浸式铺满，仍返回 true。
    DisplayForm.fullscreen => true,
    // 侧拉菜单是移动端唯一能「呼出菜单又不退出游戏」的方式。
    DisplayForm.edgePanel => isMobile,
  };

  /// 本端「全屏」的语义。桌面是「独占屏幕」，移动是「隐藏状态栏与导航栏」。
  static String get fullscreenLabel => isDesktop ? '全屏' : '沉浸式全屏';

  /// 移动端不提供开服台（手册 §1.5.1）。返回 true 时页面渲染占位页，不是隐藏。
  static bool get serverIsPlaceholder => isMobile;
}

/// 平台能力不足时的统一占位页（手册 §1.5.1）。
///
/// 固定四段：本端不提供 / 为什么 / 现在怎么办 / 以后会不会做。
/// **禁止写「即将支持」「敬请期待」**——那是在骗用户等一个不存在的东西。
/// **禁止显示灰掉的开关、假按钮、进度条、锁图标**——那是在假装做了。
class CapabilityPlaceholder extends StatelessWidget {
  const CapabilityPlaceholder({
    super.key,
    required this.title,
    required this.what,
    required this.why,
    required this.workaround,
    required this.future,
    this.workaroundAction,
  });

  /// 本端不提供什么。一句话，动宾结构。
  final String what;

  /// 为什么不做。要写真实障碍，不写「暂不支持」。
  final String why;

  /// 现在怎么办。必须给替代路径，否则这个页面就只是拒绝。
  final String workaround;
  final Widget? workaroundAction;

  /// 以后会不会做。写清重新评估的前置条件，不写时间点。
  final String future;

  /// 页面标题。
  final String title;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(TapSpace.xl),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Text(
                title,
                style: const TextStyle(
                  fontSize: TapFont.title,
                  color: TapColors.textPrimary,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: TapSpace.xl),
              _Block(label: '本端不提供', body: what),
              const SizedBox(height: TapSpace.lg),
              _Block(label: '为什么', body: why),
              const SizedBox(height: TapSpace.lg),
              _Block(label: '现在怎么办', body: workaround),
              if (workaroundAction != null) ...<Widget>[
                const SizedBox(height: TapSpace.md),
                workaroundAction!,
              ],
              const SizedBox(height: TapSpace.lg),
              _Block(label: '以后会不会做', body: future),
            ],
          ),
        ),
      ),
    );
  }
}

class _Block extends StatelessWidget {
  const _Block({required this.label, required this.body});

  final String label;
  final String body;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          label,
          style: const TextStyle(
            fontSize: TapFont.caption,
            color: TapColors.primary,
            fontWeight: FontWeight.w600,
            letterSpacing: 0.5,
          ),
        ),
        const SizedBox(height: TapSpace.xs),
        Text(
          body,
          style: const TextStyle(
            fontSize: TapFont.body,
            color: TapColors.textSecondary,
            height: 1.7,
          ),
        ),
      ],
    );
  }
}
