import 'package:material_ui/material_ui.dart';

import 'theme/app_theme.dart';
import 'ui/shell/app_shell.dart';

/// 应用根：主题 + 首页。路由在两个以上页面需要深链时再加（M3 开服台）。
class TapMcApp extends StatelessWidget {
  const TapMcApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'TapMC',
      debugShowCheckedModeBanner: false,
      theme: TapTheme.dark(),
      home: const AppShell(),
    );
  }
}
