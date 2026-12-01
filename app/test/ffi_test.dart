import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/rust/frb_generated.dart';

/// Dart → FFI → Rust → 磁盘 的端到端验证（T-M3-02 的前置管道）。
///
/// 这一层是**唯一**能证明「生成物签名与 Rust 实际导出函数对得上」的测试：
/// `flutter analyze` 只检查 Dart 侧签名，Rust 侧单测只检查 Rust 侧逻辑，
/// 两边都绿但 frb 版本错配（§3.3 第 2 条）时，只有真 dlopen 一次才会现形。
///
/// 跑法（必须先 `cargo build -p tapmc_ffi`）：
///
/// ```bash
/// cd app && TAPMC_ROOT=/tmp/tapmc-ffi-test flutter test test/ffi_test.dart
/// ```
///
/// `TAPMC_ROOT` 必须在**启动 test runner 之前**设：Rust 侧读的是进程环境变量，
/// 测试内部改不了它（同一进程，改的是自己看不看得见的问题，而 Rust 已经缓存了）。
void main() {
  const String dylib = '../target/debug/libtapmc_ffi.dylib';

  /// 没带 `TAPMC_ROOT` 时整组跳过，而不是失败：
  /// 这条测试会**写**实例文件，指错目录就是在用户真实存档里拉屎。
  /// 默认的 `flutter test` 不设这个变量，跳过它才是正确行为。
  final Object skipReason = (Platform.environment['TAPMC_ROOT'] ?? '').isEmpty
      ? '需要 TAPMC_ROOT 指向临时目录（见文件头注释）'
      : false;

  setUpAll(() async {
    final File lib = File(dylib);
    expect(
      lib.existsSync(),
      isTrue,
      reason: '先跑 `cargo build -p tapmc_ffi`，产物应在 ${lib.absolute.path}',
    );
    await RustLib.init(
      externalLibrary: ExternalLibrary.open(lib.absolute.path),
    );
  });

  test('front end 能读到 Rust 侧的真实数据目录', () async {
    final String root = Platform.environment['TAPMC_ROOT'] ?? '';
    expect(root, isNotEmpty, reason: '本测试必须带 TAPMC_ROOT 运行，否则会读写用户真实实例目录');
    final String reported = await dataDir();
    expect(
      Directory(reported).absolute.path,
      Directory(root).absolute.path,
      reason: 'Rust 报的根目录必须就是 TAPMC_ROOT，不允许它自己猜一个',
    );
  }, skip: skipReason);

  test('listInstances 读出磁盘上的实例并按 id 排序', () async {
    final String root = Platform.environment['TAPMC_ROOT']!;
    // 直接按 Rust 侧 schema 写两个最小实例：这条测试要验的是
    // 「Rust 能不能读出 UI 需要的字段」，不是在 Dart 里重放一遍业务逻辑。
    for (final String id in <String>['zeta', 'alpha']) {
      final Directory dir = Directory('$root/instances/$id')
        ..createSync(recursive: true);
      File('${dir.path}/instance.json').writeAsStringSync('''
{
  "id": "$id",
  "name": "$id 实例",
  "game_version": "1.20.1",
  "loader": "fabric",
  "loader_version": "0.15.11",
  "created_at": "2023-11-14T22:13:20Z"
}''');
    }
    Directory('$root/instances/alpha/.minecraft/mods')
        .createSync(recursive: true);
    File('$root/instances/alpha/.minecraft/mods/jei.jar')
        .writeAsBytesSync(<int>[1]);
    File('$root/instances/alpha/.minecraft/mods/notes.txt')
        .writeAsStringSync('x');

    final List<InstanceSummary> list = await listInstances();
    expect(list.map((InstanceSummary s) => s.id).toList(), <String>[
      'alpha',
      'zeta',
    ]);
    final InstanceSummary alpha = list.first;
    expect(alpha.name, 'alpha 实例');
    expect(alpha.loader, 'fabric');
    expect(alpha.loaderVersion, '0.15.11');
    expect(alpha.memoryAuto, isTrue);
    expect(alpha.modCount, 1, reason: '只数 jar，不数 txt');
  }, skip: skipReason);

  test('坏掉的 instance.json 不会让整个列表失败', () async {
    final String root = Platform.environment['TAPMC_ROOT']!;
    Directory('$root/instances/broken').createSync(recursive: true);
    File('$root/instances/broken/instance.json').writeAsStringSync('{ 坏');

    final List<InstanceSummary> list = await listInstances();
    expect(list.any((InstanceSummary s) => s.id == 'broken'), isFalse);
    expect(list, isNotEmpty, reason: '坏文件只跳过自己');
  }, skip: skipReason);

  test('loaderKinds 与 Rust 侧 LoaderKind::as_str 完全一致', () async {
    expect(await loaderKinds(), <String>[
      'vanilla',
      'fabric',
      'quilt',
      'legacy-fabric',
      'forge',
      'neoforge',
      'liteloader',
      'optifine',
    ]);
  }, skip: skipReason);
}
