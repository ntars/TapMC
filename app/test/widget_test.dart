import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/app.dart';

/// M0 冒烟：外壳能挂载、左侧导航六个区都在。
///
/// 不测“点击后能启动游戏”——那是 M1 的 e2e，这里的边界就是渲染。
void main() {
  testWidgets('外壳挂载并渲染六个导航区', (WidgetTester tester) async {
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    expect(find.text('TapMC'), findsOneWidget);
    for (final String label in <String>['启动', '下载', '模组', '开服', 'AI', '设置']) {
      expect(find.text(label), findsWidgets, reason: '导航缺少「$label」');
    }
  });

  testWidgets('无实例时启动页显示空态而不是假按钮', (WidgetTester tester) async {
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    expect(find.textContaining('实例列表为空'), findsOneWidget);
    // 无实例时不渲染启动按钮：宁可少一个按钮，也不放一个点了没反应的假入口（§12）。
    expect(find.widgetWithText(FilledButton, '启动'), findsNothing);
  });
}
