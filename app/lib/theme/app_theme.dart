import 'package:material_ui/material_ui.dart';

import 'tokens.dart';

/// 全局主题。只在这里组装 ThemeData，页面里 `Theme.of(context)` 取。
abstract final class TapTheme {
  static ThemeData dark() {
    final ColorScheme scheme =
        ColorScheme.fromSeed(
          seedColor: TapColors.primary,
          brightness: Brightness.dark,
        ).copyWith(
          primary: TapColors.primary,
          surface: TapColors.surface,
          error: TapColors.danger,
        );
    const TextTheme text = TextTheme(
      headlineMedium: TextStyle(
        fontSize: TapFont.display,
        fontWeight: FontWeight.w600,
      ),
      titleMedium: TextStyle(
        fontSize: TapFont.title,
        fontWeight: FontWeight.w600,
      ),
      bodyMedium: TextStyle(fontSize: TapFont.body),
      labelSmall: TextStyle(
        fontSize: TapFont.caption,
        color: TapColors.textSecondary,
      ),
    );
    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      colorScheme: scheme,
      scaffoldBackgroundColor: TapColors.bg,
      canvasColor: TapColors.surface,
      dividerColor: TapColors.divider,
      textTheme: text.apply(
        bodyColor: TapColors.textPrimary,
        displayColor: TapColors.textPrimary,
      ),
      cardTheme: CardThemeData(
        color: TapColors.surface,
        elevation: 0,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(TapRadius.md),
          side: const BorderSide(color: TapColors.divider),
        ),
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          minimumSize: const Size(96, 40),
          padding: const EdgeInsets.symmetric(horizontal: TapSpace.lg),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(TapRadius.sm),
          ),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        isDense: true,
        filled: true,
        fillColor: TapColors.surfaceAlt,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(TapRadius.sm),
          borderSide: const BorderSide(color: TapColors.divider),
        ),
      ),
    );
  }
}
