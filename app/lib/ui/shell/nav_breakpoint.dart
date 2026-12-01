/// 导航断点（手册 §6.1.1）。
///
/// 三个断点，两种形态 + 一种手机形态：
///
/// | 断点 | 形态 | 宽度 |
/// |---|---|---|
/// | ≥ 840dp | 展开竖栏，图标 + 文字 | 200dp |
/// | 600–840dp | 收起竖栏，仅图标 | 56dp |
/// | < 600dp | 底部导航 5 项 + 「更多」 | — |
///
/// 阈值写在这里，页面里不许再出现魔法数字。
library;

/// 展开态竖栏宽度。
const double kNavExpandedWidth = 200;

/// 收起态竖栏宽度。56 是 Material 的最小可点击宽度（48）+ 两侧留白。
const double kNavCollapsedWidth = 56;

/// 展开 / 收起的断点。
const double kNavExpandedBreakpoint = 840;

/// 手机断点。低于它一律走底部导航。
const double kNavMobileBreakpoint = 600;

/// 导航形态。
enum NavLayout {
  /// 桌面宽窗口：图标 + 文字。
  expanded,

  /// 桌面窄窗口：仅图标，可手动展开。
  collapsed,

  /// 手机：底部导航。
  mobile,
}

/// 按窗口宽度判定形态。
///
/// 纯函数，不读 `MediaQuery`、不读平台——这样测试能直接喂宽度，
/// 也避免「运行时窗口拉伸后形态不跟着变」这种只在真机上才发现的问题。
NavLayout navLayoutFor(double width) {
  if (width >= kNavExpandedBreakpoint) return NavLayout.expanded;
  if (width >= kNavMobileBreakpoint) return NavLayout.collapsed;
  return NavLayout.mobile;
}
