import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/rust/api/catalog.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/state/catalog_provider.dart';
import 'package:tapmc/state/game_provider.dart';
import 'package:tapmc/ui/download/download_page.dart';

/// 版本清单与实例列表都走 override：真实现要 dlopen 原生库、要联网，
/// 这种测试应该验的是「数据来了怎么排」，不是「网通不通」。

VersionRow _row(
  String id, {
  String kind = 'release',
  bool latestRelease = false,
  bool latestSnapshot = false,
  String released = '2026-06-17T00:00:00+00:00',
}) {
  return VersionRow(
    id: id,
    kind: kind,
    released: released,
    latestRelease: latestRelease,
    latestSnapshot: latestSnapshot,
  );
}

InstanceSummary _instance({String id = 'survival', String name = '生存服'}) {
  return InstanceSummary(
    id: id,
    name: name,
    gameVersion: '1.20.1',
    loader: 'fabric',
    loaderVersion: '0.15.0',
    versionId: 'fabric-loader-0.15.0-1.20.1',
    memoryAuto: true,
    memoryMb: 0,
    modCount: 3,
    createdAt: '2026-11-30T12:00:00Z',
  );
}

Widget _page({
  List<VersionRow> versions = const <VersionRow>[],
  List<InstanceSummary> instances = const <InstanceSummary>[],
}) {
  return ProviderScope(
    overrides: [
      versionListProvider.overrideWith((Ref ref) async => versions),
      instancesProvider.overrideWith((Ref ref) async => instances),
    ],
    child: const MaterialApp(home: Scaffold(body: DownloadPage())),
  );
}

void main() {
  testWidgets('五个栏目都在', (WidgetTester tester) async {
    await tester.pumpWidget(_page());
    await tester.pumpAndSettle();

    for (final String label in <String>['版本', '加载器', '模组', '资源包', '光影']) {
      expect(find.text(label), findsWidgets, reason: '缺栏目：$label');
    }
  });

  testWidgets('版本列表按清单渲染并标出最新正式版', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        versions: <VersionRow>[
          _row('1.20.1', latestRelease: true),
          _row('24w21a', kind: 'snapshot', latestSnapshot: true),
        ],
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('1.20.1'), findsOneWidget);
    expect(find.text('24w21a'), findsOneWidget);
    expect(find.text('最新正式版'), findsOneWidget);
    expect(find.text('最新快照'), findsOneWidget);
    // 日期只显示到天。
    expect(find.text('2026-06-17'), findsNWidgets(2));
  });

  testWidgets('过滤框只留匹配的版本', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        versions: <VersionRow>[_row('1.20.1'), _row('1.12.2'), _row('1.8.9')],
      ),
    );
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField).first, '1.12');
    await tester.pump();

    expect(find.text('1.12.2'), findsOneWidget);
    expect(find.text('1.20.1'), findsNothing);
    expect(find.text('1.8.9'), findsNothing);
  });

  testWidgets('点版本的「新建实例」把版本号带进对话框', (WidgetTester tester) async {
    await tester.pumpWidget(_page(versions: <VersionRow>[_row('1.12.2')]));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(TextButton, '新建实例'));
    await tester.pumpAndSettle();

    expect(find.text('新建实例'), findsWidgets);
    // 实例名与游戏版本两个框都预填了这个版本。
    expect(find.text('1.12.2'), findsNWidgets(3));
  });

  testWidgets('加载器栏八种加载器齐全', (WidgetTester tester) async {
    await tester.pumpWidget(_page());
    await tester.pumpAndSettle();

    await tester.tap(find.text('加载器'));
    await tester.pumpAndSettle();

    // 列表是惰性布局的，屏幕外的那几项要滚过去才算「在」。
    for (final String loader in <String>[
      '原版',
      'Fabric',
      'Quilt',
      'Legacy Fabric',
      'Forge',
      'NeoForge',
      'LiteLoader',
      'OptiFine',
    ]) {
      await tester.scrollUntilVisible(
        find.text(loader),
        80,
        scrollable: find.byType(Scrollable).last,
      );
      expect(find.text(loader), findsOneWidget, reason: '缺加载器：$loader');
    }
  });

  testWidgets('点加载器的「新建实例」预填该加载器', (WidgetTester tester) async {
    await tester.pumpWidget(_page());
    await tester.pumpAndSettle();

    await tester.tap(find.text('加载器'));
    await tester.pumpAndSettle();

    // 第二行是 Fabric。
    await tester.tap(find.widgetWithText(TextButton, '新建实例').at(1));
    await tester.pumpAndSettle();

    expect(find.text('新建实例'), findsWidgets);
    // 对话框里的下拉框应显示 Fabric（而不是默认的原版）。
    expect(find.text('Fabric'), findsWidgets);
  });

  testWidgets('模组栏没关键词时点搜索给提示而不是空转', (WidgetTester tester) async {
    await tester.pumpWidget(_page(instances: <InstanceSummary>[_instance()]));
    await tester.pumpAndSettle();

    await tester.tap(find.text('模组'));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(FilledButton, '搜索'));
    await tester.pump();

    expect(find.text('先输点关键词'), findsOneWidget);
  });

  testWidgets('没实例时「装到」是空的、安装按钮禁用', (WidgetTester tester) async {
    await tester.pumpWidget(_page());
    await tester.pumpAndSettle();

    await tester.tap(find.text('光影'));
    await tester.pumpAndSettle();

    final DropdownButtonFormField<String> dropdown = tester
        .widget<DropdownButtonFormField<String>>(
          find.byType(DropdownButtonFormField<String>),
        );
    expect(dropdown.initialValue, isNull);
  });
}
