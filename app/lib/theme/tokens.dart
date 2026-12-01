import 'package:material_ui/material_ui.dart';

/// 设计令牌单一源（手册 §T-M0-05：`theme/tokens.dart` 是颜色/间距/字号的唯一出处）。
///
/// 规则：`ui/` 与 `touch/` 下禁止出现字面量色值与魔法间距，一律引用这里。
abstract final class TapColors {
  /// 主背景：偏冷的中性深色，长时间盯屏不刺眼。
  static const Color bg = Color(0xFF12141A);
  static const Color surface = Color(0xFF1B1E26);
  static const Color surfaceAlt = Color(0xFF232733);

  /// 选中/悬停时比 [surfaceAlt] 再亮一档。
  static const Color surfaceRaised = Color(0xFF262B38);

  /// 比背景更暗：日志、控制台这类「凹陷」区域。
  static const Color surfaceSunken = Color(0xFF0E1015);
  static const Color primary = Color(0xFF5B8DEF);
  static const Color success = Color(0xFF3FB950);
  static const Color warning = Color(0xFFD29922);
  static const Color danger = Color(0xFFF85149);
  static const Color textPrimary = Color(0xFFE6E8EE);
  static const Color textSecondary = Color(0xFF9BA3B4);
  static const Color textTertiary = Color(0xFF6B7385);
  static const Color divider = Color(0xFF2E3340);
}

/// 间距梯度：4 的倍数。任何 margin/padding 只从这里取。
abstract final class TapSpace {
  static const double xs = 4;
  static const double sm = 8;
  static const double md = 12;
  static const double lg = 16;
  static const double xl = 24;
  static const double xxl = 32;
}

abstract final class TapRadius {
  static const double sm = 6;
  static const double md = 10;
  static const double lg = 16;
}

abstract final class TapFont {
  static const double display = 28;
  static const double title = 20;
  static const double body = 14;
  static const double caption = 12;
}
