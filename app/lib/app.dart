import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'state/settings_provider.dart';
import 'theme/app_theme.dart';
import 'ui/shell/app_shell.dart';

/// 应用根：主题 + 首页。路由在两个以上页面需要深链时再加（M3 开服台）。
class TapMcApp extends ConsumerWidget {
  const TapMcApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // 主题偏好真的被读出来用（设置页改完立刻换）——只是浅色配色还没做，
    // 所以 light / system 目前都由同一套深色主题提供。设置页那一行写清了这件事。
    final String mode = ref.watch(
      settingsProvider.select((Settings s) => s.themeMode),
    );
    final ThemeMode themeMode = switch (mode) {
      'light' => ThemeMode.light,
      'system' => ThemeMode.system,
      _ => ThemeMode.dark,
    };
    return MaterialApp(
      title: 'TapMC',
      debugShowCheckedModeBanner: false,
      theme: TapTheme.dark(),
      darkTheme: TapTheme.dark(),
      themeMode: themeMode,
      home: const AppShell(),
    );
  }
}
