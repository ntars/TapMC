import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/app.dart';
import 'package:tapmc/state/nav_provider.dart';
import 'package:tapmc/ui/shell/mobile_nav.dart';
import 'package:tapmc/ui/shell/nav_breakpoint.dart';
import 'package:tapmc/ui/shell/nav_rail.dart';

/// M3 外壳：三断点 + 六页切换（手册 §6.1.1）。
///
/// 参数化窗口宽度是这一批测试的重点：断点判定是纯函数 `navLayoutFor`，
/// 但真正会出 bug 的是「断点变了、widget 没跟着变」，所以每个断点都
/// 用真实布局跑一遍，而不是只测纯函数。
void main() {
  /// 把测试窗口设成指定逻辑尺寸，结束后复原。
  void setWindow(WidgetTester tester, Size size) {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
  }

  testWidgets('1400dp：竖栏展开 200dp，六个区文字都在', (WidgetTester tester) async {
    setWindow(tester, const Size(1400, 900));
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    expect(find.byType(TapNavRail), findsOneWidget);
    expect(
      tester.getSize(find.byType(TapNavRail)).width,
      kNavExpandedWidth,
      reason: '展开态必须是 200dp',
    );
    for (final NavSection s in NavSection.values) {
      expect(
        find.descendant(
          of: find.byType(TapNavRail),
          matching: find.text(s.label),
        ),
        findsOneWidget,
        reason: '展开态缺少「${s.label}」',
      );
    }
  });

  testWidgets('800dp：竖栏收起 56dp，文字换成 tooltip', (WidgetTester tester) async {
    setWindow(tester, const Size(800, 600));
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    expect(
      tester.getSize(find.byType(TapNavRail)).width,
      kNavCollapsedWidth,
      reason: '收起态必须是 56dp',
    );
    // 收起态的 label 不是从树里删掉，而是被 NavigationRail 包成
    // `Visibility.maintain(visible: false)`（留给读屏的语义占位）。
    // 所以这里断的是「不可见」，不是「不存在」——断「不存在」会误判框架行为。
    final Iterable<Visibility> hiddenLabels = tester
        .widgetList<Visibility>(
          find.descendant(
            of: find.byType(TapNavRail),
            matching: find.byType(Visibility),
          ),
        )
        .where((Visibility v) => !v.visible);
    expect(
      hiddenLabels.length,
      NavSection.values.length,
      reason: '收起态六个区的文字标签都应是不可见的语义占位',
    );
    // 文字没了，名字就得换个地方给：tooltip 是收起态唯一的可读入口。
    expect(find.byTooltip('模组'), findsOneWidget);
  });

  testWidgets('390dp：底部导航四项，更多里有开服、设置和 AI', (WidgetTester tester) async {
    setWindow(tester, const Size(390, 844));
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    expect(find.byType(TapMobileNav), findsOneWidget);
    expect(find.byType(TapNavRail), findsNothing, reason: '手机没有竖栏');

    // 底部栏：四个直选位 + 更多。
    for (final NavSection s in kMobileBarPrimary) {
      expect(
        find.descendant(
          of: find.byType(TapMobileNav),
          matching: find.text(s.label),
        ),
        findsOneWidget,
      );
    }

    await tester.tap(
      find.descendant(of: find.byType(TapMobileNav), matching: find.text('更多')),
    );
    await tester.pumpAndSettle();

    final List<String> moreLabels = tester
        .widgetList<ListTile>(find.byType(ListTile))
        .map((ListTile t) => (t.title! as Text).data!)
        .toList();
    expect(moreLabels, <String>['开服', '设置', 'AI'], reason: '手册 §6.1.1：更多抽屉包含开服、设置和 AI');

    // 进「更多 → 开服」：手机上必须是占位页，不能是一个能点的假开服台。
    await tester.tap(find.text('开服'));
    await tester.pumpAndSettle();
    expect(
      tester.widget<IndexedStack>(find.byType(IndexedStack)).index,
      NavSection.server.index,
    );
    expect(find.text('手机不能开服'), findsOneWidget);
  });

  testWidgets('点导航切换内容区，七页互相可达', (WidgetTester tester) async {
    setWindow(tester, const Size(1400, 900));
    await tester.pumpWidget(const ProviderScope(child: TapMcApp()));
    await tester.pumpAndSettle();

    int currentIndex() =>
        tester.widget<IndexedStack>(find.byType(IndexedStack)).index!;

    expect(currentIndex(), NavSection.launch.index, reason: '默认停在启动页');

    for (final NavSection s in <NavSection>[
      NavSection.server,
      NavSection.download,
      NavSection.mods,
      NavSection.settings,
      NavSection.account,
      NavSection.ai,
      NavSection.launch,
    ]) {
      await tester.tap(
        find.descendant(
          of: find.byType(TapNavRail),
          matching: find.text(s.label),
        ),
      );
      await tester.pumpAndSettle();
      expect(currentIndex(), s.index, reason: '切到「${s.label}」没有生效');
    }
  });

  test('restore 按枚举名恢复，非法 id 不动状态', () {
    final ProviderContainer c = ProviderContainer();
    addTearDown(c.dispose);

    c.read(navSectionProvider.notifier).restore('mods');
    expect(c.read(navSectionProvider), NavSection.mods);

    c.read(navSectionProvider.notifier).restore('nope');
    expect(
      c.read(navSectionProvider),
      NavSection.mods,
      reason: '非法 id 必须停在原地，不能跳到一个随机页',
    );
  });
}
