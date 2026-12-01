import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/state/settings_provider.dart';
import 'package:tapmc/ui/settings/settings_page.dart';

/// 设置页的界面契约：六组都在、控件改完就进 state、AI 总闸会清授权。
///
/// 真正的「持久化」不在这里验——它要真 FFI + 真文件，见 `settings_flow_test.dart`。
/// 这里把两个读路径的 provider 换掉，是因为 widget 测试里没有 dylib。
Widget _page(Settings initial) {
  return ProviderScope(
    overrides: [
      settingsProvider.overrideWith(() => SettingsNotifier(initial)),
      settingsFilePathProvider.overrideWith(
        (Ref ref) => '/tmp/tapmc-test/settings.json',
      ),
      settingsEffectiveRootPathProvider.overrideWith(
        (Ref ref) => '/tmp/tapmc-test',
      ),
    ],
    child: const MaterialApp(home: Scaffold(body: SettingsPage())),
  );
}

/// 设置页比一屏高，测试窗口给足高度；否则后面的组点不到。
Future<void> _bigWindow(WidgetTester tester) async {
  tester.view.physicalSize = const Size(1600, 7200);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
}

void main() {
  testWidgets('六组标题与设置文件路径都在，且没有保存按钮', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(_page(const Settings()));
    await tester.pumpAndSettle();

    for (final String group in <String>[
      '根目录',
      'Java',
      '内存',
      '下载',
      '外观',
      '账户',
      'AI 能力',
    ]) {
      expect(find.text(group), findsWidgets, reason: '缺少分组：$group');
    }
    expect(
      find.textContaining('设置文件：/tmp/tapmc-test/settings.json'),
      findsOneWidget,
    );
    // 判据是「改完就存」，页面上不该存在保存按钮。
    expect(find.widgetWithText(FilledButton, '保存'), findsNothing);
    expect(find.text('应用'), findsNWidgets(2)); // 根目录 + Java 各一个
  });

  testWidgets('主题切换立刻落到 state', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(_page(const Settings()));
    await tester.pumpAndSettle();

    await tester.tap(find.text('浅色'));
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    expect(container.read(settingsProvider).themeMode, 'light');
  });

  testWidgets('关掉 AI 总闸会同时清空六项授权', (WidgetTester tester) async {
    await _bigWindow(tester);
    const Settings initial = Settings(
      aiEnabled: true,
      aiFeatures: <AiFeature>{AiFeature.crashAnalysis, AiFeature.takeover},
    );
    await tester.pumpWidget(_page(initial));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('ai-master-switch')));
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    final Settings s = container.read(settingsProvider);
    expect(s.aiEnabled, isFalse);
    expect(s.aiFeatures, isEmpty);
  });

  testWidgets('总闸关着时六项开关禁用', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(_page(const Settings()));
    await tester.pumpAndSettle();

    final Iterable<Switch> switches = tester.widgetList<Switch>(
      find.byType(Switch),
    );
    // 前几个是内存/下载/外观的开关，它们在总闸关着时仍然可用。
    expect(
      switches.where((Switch s) => s.onChanged == null),
      hasLength(AiFeature.values.length),
      reason: '六个 AI 开关应当全部禁用',
    );
  });

  testWidgets('自动推算内存开着时内存滑块禁用，关掉后可以拖', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(_page(const Settings(autoMemory: true)));
    await tester.pumpAndSettle();

    expect(tester.widget<Slider>(find.byType(Slider).first).onChanged, isNull);

    await tester.tap(find.byKey(const Key('auto-memory-switch')));
    await tester.pumpAndSettle();

    final Slider slider = tester.widget<Slider>(find.byType(Slider).first);
    expect(slider.onChanged, isNotNull);
    slider.onChanged!(6144);
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    expect(container.read(settingsProvider).defaultMemoryMb, 6144);
  });

  testWidgets('下载源切到镜像会落进 state，非法值回落官方', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(_page(const Settings()));
    await tester.pumpAndSettle();

    await tester.tap(find.text('BMCLAPI 镜像'));
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    expect(container.read(settingsProvider).downloadMirror, 'bmclapi');

    container.read(settingsProvider.notifier).setDownloadMirror('ftp');
    expect(container.read(settingsProvider).downloadMirror, 'official');
  });

  testWidgets('恢复默认要二次确认，确认后回到出厂值', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(
      _page(
        const Settings(themeMode: 'light', maxConcurrent: 24, javaMajor: 21),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('恢复默认'));
    await tester.pumpAndSettle();
    expect(find.text('恢复默认设置'), findsOneWidget);
    expect(find.textContaining('已经装好的实例和模组不受影响'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, '恢复'));
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    final Settings s = container.read(settingsProvider);
    expect(s.themeMode, 'dark');
    expect(s.maxConcurrent, 8);
    expect(s.javaMajor, 0);
  });

  testWidgets('根目录与 Java 路径「用默认」会清空对应字段', (WidgetTester tester) async {
    await _bigWindow(tester);
    await tester.pumpWidget(
      _page(
        const Settings(
          rootOverride: '/tmp/other-root',
          javaPath: '/tmp/java/bin/java',
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('用默认'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('用自动'));
    await tester.pumpAndSettle();

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(SettingsPage)),
    );
    final Settings s = container.read(settingsProvider);
    expect(s.rootOverride, isNull);
    expect(s.javaPath, isNull);
  });
}
