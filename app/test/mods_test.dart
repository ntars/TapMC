import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/rust/api/mods.dart';
import 'package:tapmc/state/game_provider.dart';
import 'package:tapmc/state/mods_provider.dart';
import 'package:tapmc/ui/mods/mods_page.dart';

/// 模组页的界面契约：列表、启停开关、冲突提示、删除确认。
///
/// 这里不碰真实文件系统——`modsListingProvider` / `modsReportProvider` 被整条替掉，
/// 真读写由 `catalog_flow_test.dart` 与 Rust 侧单测负责。
InstanceSummary _instance({String id = 'srv', String name = '生存服'}) {
  return InstanceSummary(
    id: id,
    name: name,
    gameVersion: '1.20.1',
    loader: 'fabric',
    loaderVersion: '0.15.0',
    versionId: 'fabric-loader-0.15.0-1.20.1',
    memoryAuto: false,
    memoryMb: 4096,
    modCount: 2,
    createdAt: '2026-11-30T12:00:00Z',
  );
}

ModRow _mod({
  required String filename,
  required String name,
  bool enabled = true,
  String version = '1.0.0',
}) {
  return ModRow(
    filename: filename,
    enabled: enabled,
    size: 1024 * 512,
    id: name.toLowerCase(),
    name: name,
    version: version,
    loader: 'fabric',
    nested: false,
  );
}

ModListing _listing(List<ModRow> rows) {
  return ModListing(
    enabledCount: rows.where((ModRow row) => row.enabled).length,
    entries: rows,
    failed: const <ModFailure>[],
    ignored: 0,
  );
}

ModReport _report({List<ConflictRow> conflicts = const <ConflictRow>[]}) {
  return ModReport(
    checked: 2,
    conflicts: conflicts,
    missing: const <MissingRow>[],
    summary: 'checked=2 missing=0 conflicts=${conflicts.length}',
  );
}

Widget _page({
  required List<InstanceSummary> instances,
  required ModListing listing,
  ModReport? report,
}) {
  return ProviderScope(
    overrides: [
      instancesProvider.overrideWith((Ref ref) async => instances),
      modsListingProvider.overrideWith((Ref ref, String id) async => listing),
      modsReportProvider.overrideWith(
        (Ref ref, String id) async => report ?? _report(),
      ),
    ],
    child: const MaterialApp(home: Scaffold(body: ModsPage())),
  );
}

void main() {
  testWidgets('两个模组都列出来，副标题给启用数与文件数', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: <InstanceSummary>[_instance()],
        listing: _listing(<ModRow>[
          _mod(filename: 'sodium.jar', name: 'Sodium'),
          _mod(filename: 'iris.jar', name: 'Iris', enabled: false),
        ]),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Sodium'), findsOneWidget);
    expect(find.text('Iris'), findsOneWidget);
    expect(find.textContaining('1 个启用 · 2 个文件'), findsOneWidget);
    // 开关状态跟 enabled 走：第一行开、第二行关。
    expect(find.byType(Switch), findsNWidgets(2));
    expect(tester.widget<Switch>(find.byType(Switch).first).value, isTrue);
    expect(tester.widget<Switch>(find.byType(Switch).last).value, isFalse);
  });

  testWidgets('空模组目录给引导文案', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: <InstanceSummary>[_instance()],
        listing: _listing(const <ModRow>[]),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('里还没有模组'), findsOneWidget);
  });

  testWidgets('没有实例时提示去启动页建一个', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: const <InstanceSummary>[],
        listing: _listing(const <ModRow>[]),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('还没有实例'), findsOneWidget);
    expect(find.textContaining('去「启动」页'), findsOneWidget);
  });

  testWidgets('有冲突时给「一次只关一个、别全禁」的建议', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: <InstanceSummary>[_instance()],
        listing: _listing(<ModRow>[
          _mod(filename: 'a.jar', name: 'A'),
          _mod(filename: 'b.jar', name: 'B'),
        ]),
        report: _report(
          conflicts: const <ConflictRow>[
            ConflictRow(
              a: 'sodium',
              b: 'embeddium',
              reason: '重复功能',
              detail: '两个都改了区块渲染管线',
            ),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('1 条冲突'), findsOneWidget);
    expect(find.textContaining('一次只关一个'), findsOneWidget);
    expect(find.textContaining('别一键全禁'), findsOneWidget);
    expect(find.textContaining('sodium ↔ embeddium'), findsOneWidget);
  });

  testWidgets('依赖齐全时显示「没发现冲突」', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: <InstanceSummary>[_instance()],
        listing: _listing(<ModRow>[_mod(filename: 'a.jar', name: 'A')]),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('依赖都齐了'), findsOneWidget);
    expect(find.textContaining('一次只关一个'), findsNothing);
  });

  testWidgets('删除要先确认，取消后模组还在', (WidgetTester tester) async {
    await tester.pumpWidget(
      _page(
        instances: <InstanceSummary>[_instance()],
        listing: _listing(<ModRow>[_mod(filename: 'a.jar', name: 'A')]),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byTooltip('删除'));
    await tester.pumpAndSettle();
    expect(find.text('删除模组'), findsOneWidget);
    expect(find.textContaining('用左边的开关禁用就够了'), findsOneWidget);

    await tester.tap(find.widgetWithText(TextButton, '取消'));
    await tester.pumpAndSettle();
    expect(find.text('A'), findsOneWidget);
  });

  testWidgets('读模组目录失败时给出错误原文', (WidgetTester tester) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          instancesProvider.overrideWith(
            (Ref ref) async => <InstanceSummary>[_instance()],
          ),
          modsListingProvider.overrideWith(
            (Ref ref, String id) async => throw StateError('目录没了'),
          ),
          modsReportProvider.overrideWith(
            (Ref ref, String id) async => _report(),
          ),
        ],
        child: const MaterialApp(home: Scaffold(body: ModsPage())),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('读模组目录失败'), findsWidgets);
  });
}
