import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:window_manager/window_manager.dart';

import 'app.dart';
import 'rust/api/settings.dart';
import 'rust/frb_generated.dart';
import 'state/settings_provider.dart';

/// 桌面平台才配置窗口；移动端窗口由系统管理，Web 没有原生窗口。
bool get _isDesktop =>
    !kIsWeb &&
    (defaultTargetPlatform == TargetPlatform.macOS ||
        defaultTargetPlatform == TargetPlatform.windows ||
        defaultTargetPlatform == TargetPlatform.linux);

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // FFI 必须在第一个 widget 之前就位：首页一挂载就要读实例列表，
  // 那时再去 await 初始化会先闪一帧空态，看起来像「数据丢了」。
  //
  // Web 端没有 cdylib 可 dlopen（frb 的 web 走 wasm，需单独打包），
  // 这里跳过初始化；所有走 FFI 的 provider 在 Web 上会拿到一个明确的
  // 错误，而不是让整个 App 白屏。
  // 设置在第一个 widget 之前读进来：主题与「新建实例的默认内存」都要用它，
  // 等首帧之后再刷新会让用户先看到一帧深色再跳浅色。
  Settings initialSettings = const Settings();
  if (!kIsWeb) {
    try {
      await RustLib.init();
      initialSettings = Settings.fromData(await settingsLoad());
    } catch (error) {
      // FFI 起不来时用默认值继续：至少外壳与错误提示能显示出来。
      debugPrint('FFI 初始化失败：$error');
    }
  }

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

  runApp(
    ProviderScope(
      overrides: [
        settingsProvider.overrideWith(() => SettingsNotifier(initialSettings)),
      ],
      child: const TapMcApp(),
    ),
  );
}
