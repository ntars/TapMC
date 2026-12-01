import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/state/game_provider.dart';
import 'package:tapmc/ui/launch/instance_dialogs.dart';
import 'package:tapmc/ui/launch/launch_page.dart';
import 'package:tapmc/ui/launch/new_instance_dialog.dart';

/// 启动页（T-M3-02）的界面契约。
///
/// 只测「看得见的东西」：列表、选中、详情、三个按钮的入口。真正的安装与
/// 启动会跨越 FFI 写到磁盘，那是 `test/ffi_test.dart` 与 CLI 的 e2e 范围，
/// 这里把 `instancesProvider` 换成固定数据，跑起来不碰原生库。
InstanceSummary _instance({
  required String id,
  required String name,
  String loader = 'fabric',
  String version = '1.20.1',
  int mods = 3,
}) {
  return InstanceSummary(
    id: id,
    name: name,
    gameVersion: version,
    loader: loader,
    loaderVersion: loader == 'vanilla' ? null : '0.15.0',
    versionId: loader == 'vanilla' ? null : '$loader-loader-0.15.0-$version',
    memoryAuto: true,
    memoryMb: 0,
    modCount: mods,
    createdAt: '2026-11-30T12:00:00Z',
  );
}

Widget _page(List<InstanceSummary> instances) {
  return ProviderScope(
    overrides: [instancesProvider.overrideWith((Ref ref) async => instances)],
    child: const MaterialApp(home: Scaffold(body: LaunchPage())),
  );
}

void main() {
  testWidgets('两个实例都在列表里，第一个默认被选中并显示详情', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      _page(<InstanceSummary>[
        _instance(id: 'a', name: '生存服'),
        _instance(id: 'b', name: '红石测试', loader: 'vanilla', mods: 0),
      ]),
    );
    await tester.pumpAndSettle();

    // 列表两项 + 详情标题一项（第一个实例的名字出现两次）。
    expect(find.text('生存服'), findsNWidgets(2));
    expect(find.text('红石测试'), findsOneWidget);
    expect(find.text('0.15.0'), findsOneWidget);
    expect(find.text('3'), findsWidgets, reason: '详情里的模组数量');
  });

  testWidgets('点第二个实例后详情跟着换', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      _page(<InstanceSummary>[
        _instance(id: 'a', name: '生存服'),
        _instance(id: 'b', name: '红石测试', loader: 'vanilla', mods: 0),
      ]),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('红石测试'));
    await tester.pumpAndSettle();

    expect(find.text('红石测试'), findsNWidgets(2), reason: '列表 + 详情标题');
    expect(find.text('生存服'), findsOneWidget, reason: '只剩列表这一处');
    expect(find.text('原版'), findsNothing, reason: 'loader 字段直接显示 vanilla');
  });

  testWidgets('取消选中后回落到第一个，右栏不会空着', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final ProviderContainer container = ProviderContainer(
      overrides: [
        instancesProvider.overrideWith(
          (Ref ref) async => <InstanceSummary>[
            _instance(id: 'a', name: '生存服'),
            _instance(id: 'b', name: '红石测试'),
          ],
        ),
      ],
    );
    addTearDown(container.dispose);

    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: const MaterialApp(home: Scaffold(body: LaunchPage())),
      ),
    );
    await tester.pumpAndSettle();

    container.read(selectedIdProvider.notifier).select('b');
    await tester.pumpAndSettle();
    container.read(selectedIdProvider.notifier).select(null);
    await tester.pumpAndSettle();

    expect(find.text('生存服'), findsNWidgets(2));
  });

  testWidgets('删除要先确认，取消后什么都不发生', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      _page(<InstanceSummary>[_instance(id: 'a', name: '生存服')]),
    );
    await tester.pumpAndSettle();

    final Finder deleteButton = find.widgetWithText(OutlinedButton, '删除');
    expect(deleteButton, findsOneWidget);
    await tester.tap(deleteButton);
    await tester.pumpAndSettle();

    expect(find.textContaining('不能撤销'), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, '取消'));
    await tester.pumpAndSettle();

    expect(find.text('生存服'), findsNWidgets(2), reason: '实例还在');
  });

  testWidgets('新建对话框能打开，必填项为空时给提示', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(_page(const <InstanceSummary>[]));
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(FilledButton, '新建'));
    await tester.pumpAndSettle();

    expect(find.text('新建实例'), findsOneWidget);
    expect(find.text('原版'), findsOneWidget, reason: '加载器默认原版');

    // 清空实例名再提交：不该发起安装，而是就地报错。
    await tester.enterText(find.widgetWithText(TextField, '实例名'), '');
    await tester.tap(find.widgetWithText(FilledButton, '开始安装'));
    await tester.pumpAndSettle();

    expect(find.text('实例名和游戏版本都要填'), findsOneWidget);
  });

  testWidgets('编辑对话框不允许把名字清空', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1400, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      _page(<InstanceSummary>[_instance(id: 'a', name: '生存服')]),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(OutlinedButton, '编辑'));
    await tester.pumpAndSettle();

    // 直接调对话框自己的保存路径，避免依赖 FFI。
    expect(find.text('编辑实例'), findsOneWidget);
    final Finder nameField = find.descendant(
      of: find.byType(AlertDialog),
      matching: find.widgetWithText(TextField, '实例名'),
    );
    await tester.enterText(nameField, '   ');
    await tester.tap(find.widgetWithText(FilledButton, '保存'));
    await tester.pumpAndSettle();

    expect(find.text('名称不能为空'), findsOneWidget);
  });

  testWidgets('showEditInstanceDialog 能从外部调用（导出给其它页面用）', (
    WidgetTester tester,
  ) async {
    late WidgetRef captured;
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          instancesProvider.overrideWith(
            (Ref ref) async => <InstanceSummary>[
              _instance(id: 'a', name: '生存服'),
            ],
          ),
        ],
        child: MaterialApp(
          home: Consumer(
            builder: (BuildContext context, WidgetRef ref, Widget? _) {
              captured = ref;
              return TextButton(
                onPressed: () => showEditInstanceDialog(
                  context,
                  captured,
                  _instance(id: 'a', name: '生存服'),
                ),
                child: const Text('open'),
              );
            },
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('编辑实例'), findsOneWidget);
  });

  testWidgets('showNewInstanceDialog 可被外壳按钮触发', (WidgetTester tester) async {
    late WidgetRef captured;
    await tester.pumpWidget(
      ProviderScope(
        child: MaterialApp(
          home: Consumer(
            builder: (BuildContext context, WidgetRef ref, Widget? _) {
              captured = ref;
              return TextButton(
                onPressed: () => showNewInstanceDialog(context, captured),
                child: const Text('open'),
              );
            },
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('新建实例'), findsOneWidget);
    expect(find.text('跳过资源下载'), findsOneWidget);
  });
}
