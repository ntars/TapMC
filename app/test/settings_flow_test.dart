import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:tapmc/rust/api/settings.dart';
import 'package:tapmc/rust/frb_generated.dart';
import 'package:tapmc/state/settings_provider.dart';

/// 设置页的判据（手册 §16 T-M3-05）：「每项改动能持久化」。
///
/// 这里走的是真路径：真 dylib、真 `settings.json`、真 `SettingsNotifier`。
/// 三道断言：① 改完立刻能在文件里看到 ② 用一个全新的容器（等价于重启进程）
/// 读回来还是这些值 ③ 越界值落盘前就被夹紧。
///
/// ```
/// cd app
/// TAPMC_ROOT=/tmp/tapmc-settings-e2e flutter test test/settings_flow_test.dart
/// ```
const String _dylib = '../target/debug/libtapmc_ffi.dylib';

Object get _skipReason {
  if ((Platform.environment['TAPMC_ROOT'] ?? '').isEmpty) {
    return '需要 TAPMC_ROOT 指向临时目录（见文件头注释）';
  }
  return false;
}

/// 起一个新的容器：就是「重启进程」在测试里的等价物——没有内存态可言，
/// 所有值只能来自 `settingsLoad()`。
Future<ProviderContainer> _boot() async {
  final ProviderContainer container = ProviderContainer(
    overrides: [
      settingsProvider.overrideWith(() => SettingsNotifier(loadedSettings())),
    ],
  );
  container.listen(settingsProvider, (Settings? _, Settings _) {});
  await container.read(settingsProvider.notifier).reload();
  return container;
}

/// `overrideWith` 的回调是同步的，而这里要 await——所以提前读好放在变量里，
/// 再由 `reload()` 覆盖成磁盘上的真值（初始值只是为了让 Notifier 有个 fromData 之外的构造）。
late Settings _loaded;

Settings loadedSettings() => _loaded;

Settings _fromFfi(SettingsData data) => Settings.fromData(data);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    if (_skipReason case final String _) {
      return;
    }
    await RustLib.init(
      externalLibrary: ExternalLibrary.open(File(_dylib).absolute.path),
    );
  });

  test(
    '每项改动都落盘，换一个容器能读回来',
    () async {
      final String root = Platform.environment['TAPMC_ROOT']!;
      _loaded = _fromFfi(await settingsReset());

      final ProviderContainer first = await _boot();
      addTearDown(first.dispose);
      final SettingsNotifier notifier = first.read(settingsProvider.notifier);

      // 六组各改一项（账户组用 accountId，AI 组用总闸 + 两项授权）。
      notifier.setRootOverride('$root/alt-root');
      notifier.setJavaPath('/opt/java/21/bin/java');
      notifier.setJavaMajor(21);
      notifier.setDefaultMemoryMb(6144);
      notifier.setAutoMemory(false);
      notifier.setMaxConcurrent(12);
      notifier.setDownloadMirror('bmclapi');
      notifier.setKeepCache(false);
      notifier.setThemeMode('light');
      notifier.setTabsEnabled(false);
      notifier.setPipEnabled(true);
      notifier.setAutoUpdateMods(true);
      notifier.setAccountId('offline-tester');
      notifier.setAiEnabled(true);
      notifier.toggleFeature(AiFeature.crashAnalysis, true);
      notifier.toggleFeature(AiFeature.takeover, true);
      await notifier.flush();

      // ① 文件真的在那儿，而且是能解析的 JSON。
      final File file = File('$root/settings.json');
      expect(file.existsSync(), isTrue, reason: '设置文件没写出来');
      final Map<String, Object?> json =
          jsonDecode(file.readAsStringSync()) as Map<String, Object?>;
      expect(json['theme_mode'], 'light');
      expect(json['max_concurrent'], 12);
      expect(json['default_memory_mb'], 6144);
      expect(json['download_mirror'], 'bmclapi');
      expect(json['java_major'], 21);
      expect(json['account_id'], 'offline-tester');
      expect(json['ai_enabled'], isTrue);
      expect(
        (json['ai_features']! as List<Object?>).cast<String>().toSet(),
        <String>{'crashAnalysis', 'takeover'},
      );
      // 原子写不该留下临时文件。
      expect(File('$root/settings.json.tmp').existsSync(), isFalse);

      // ② 全新容器（等价重启）：值只能从磁盘来。
      _loaded = _fromFfi(await settingsLoad());
      final ProviderContainer second = await _boot();
      addTearDown(second.dispose);
      final Settings restored = second.read(settingsProvider);

      expect(restored.rootOverride, '$root/alt-root');
      expect(restored.javaPath, '/opt/java/21/bin/java');
      expect(restored.javaMajor, 21);
      expect(restored.defaultMemoryMb, 6144);
      expect(restored.autoMemory, isFalse);
      expect(restored.maxConcurrent, 12);
      expect(restored.downloadMirror, 'bmclapi');
      expect(restored.keepCache, isFalse);
      expect(restored.themeMode, 'light');
      expect(restored.tabsEnabled, isFalse);
      expect(restored.pipEnabled, isTrue);
      expect(restored.autoUpdateMods, isTrue);
      expect(restored.accountId, 'offline-tester');
      expect(restored.aiEnabled, isTrue);
      expect(restored.aiFeatures, <AiFeature>{
        AiFeature.crashAnalysis,
        AiFeature.takeover,
      });

      // ③ 关总闸：磁盘上不该留下任何授权项。
      second.read(settingsProvider.notifier).setAiEnabled(false);
      await second.read(settingsProvider.notifier).flush();
      final Map<String, Object?> after =
          jsonDecode(file.readAsStringSync()) as Map<String, Object?>;
      expect(after['ai_enabled'], isFalse);
      expect(after['ai_features'], isEmpty);

      // 收尾：把根目录覆盖清掉，免得后续用例（或本机）被指到 /tmp。
      second.read(settingsProvider.notifier).setRootOverride(null);
      second.read(settingsProvider.notifier).setJavaPath(null);
      await second.read(settingsProvider.notifier).flush();
    },
    skip: _skipReason,
    timeout: const Timeout(Duration(minutes: 2)),
  );

  test(
    '越界值在落盘前就被夹紧',
    () async {
      final String root = Platform.environment['TAPMC_ROOT']!;
      _loaded = _fromFfi(await settingsReset());

      final ProviderContainer container = await _boot();
      addTearDown(container.dispose);
      final SettingsNotifier notifier = container.read(
        settingsProvider.notifier,
      );
      notifier.setMaxConcurrent(999);
      notifier.setDefaultMemoryMb(64);
      notifier.setThemeMode('neon');
      await notifier.flush();

      final Map<String, Object?> json = jsonDecode(
        File('$root/settings.json').readAsStringSync(),
      ) as Map<String, Object?>;
      expect(json['max_concurrent'], 32, reason: '并发上限 32');
      expect(json['default_memory_mb'], 512, reason: '内存下限 512MB');
      expect(json['theme_mode'], 'dark', reason: '未知主题回落深色');
    },
    skip: _skipReason,
    timeout: const Timeout(Duration(minutes: 2)),
  );
}
