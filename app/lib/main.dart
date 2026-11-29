import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:window_manager/window_manager.dart';

import 'app.dart';

/// 桌面平台才配置窗口；移动端窗口由系统管理，Web 没有原生窗口。
bool get _isDesktop =>
    !kIsWeb &&
    (defaultTargetPlatform == TargetPlatform.macOS ||
        defaultTargetPlatform == TargetPlatform.windows ||
        defaultTargetPlatform == TargetPlatform.linux);

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  if (_isDesktop) {
    // window_manager 0.7 起走 nativeapi：没有全局 `windowManager` 单例，
    // 而是先取当前 Window，再同步调用（旧版是 Future 风格）。
    final Window? window = WindowManager.instance.getCurrent();
    if (window != null) {
      window.title = 'TapMC';
      window.setSize(const Size(1180, 760).toNative(), false);
      // 最小尺寸 960x600：再窄左侧导航和内容区会挤成一列。
      window.minimumSize = const Size(960, 600).toNative();
      window.center();
      window.show();
      window.focus();
    }
  }

  runApp(const ProviderScope(child: TapMcApp()));
}
