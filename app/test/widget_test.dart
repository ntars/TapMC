import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/app.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/state/game_provider.dart';

/// M0 冒烟：外壳能挂载、左侧导航六个区都在。
///
/// 不测“点击后能启动游戏”——那是 M1 的 e2e，这里的边界就是渲染。
///
/// 窗口前提是 1400×900（展开态）：手册 §6.1.1 规定 <840dp 竖栏收起、<600dp
/// 换底部导航，收起态本来就不显示「TapMC」这行字。默认的 800×600 会落到
/// 收起态，用它断言品牌文字等于在测一个不存在的布局。三断点各自的行为
/// 由 `test/shell_test.dart` 覆盖。
///
/// 实例列表在这里被 override 成空数组：真实现会去 dlopen 原生库读磁盘，
/// 单元测试里既没有库也没有目录，断言会因为「读不到」而不是「空」而通过。
void main() {
  testWidgets('外壳挂载并渲染六个导航区', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          instancesProvider.overrideWith(
            (Ref ref) async => const <InstanceSummary>[],
          ),
        ],
        child: const TapMcApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('TapMC'), findsOneWidget);
    for (final String label in <String>['启动', '下载', '模组', '开服', 'AI', '设置']) {
      expect(find.text(label), findsWidgets, reason: '导航缺少「$label」');
    }
  });

  testWidgets('无实例时启动页显示空态而不是假按钮', (WidgetTester tester) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          instancesProvider.overrideWith(
            (Ref ref) async => const <InstanceSummary>[],
          ),
        ],
        child: const TapMcApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('还没有实例'), findsOneWidget);
    // 无实例时不渲染启动按钮：宁可少一个按钮，也不放一个点了没反应的假入口（§12）。
    expect(find.widgetWithText(FilledButton, '启动'), findsNothing);
  });
}
