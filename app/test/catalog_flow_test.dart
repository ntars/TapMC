import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:tapmc/rust/api/catalog.dart';
import 'package:tapmc/rust/frb_generated.dart';

/// 下载页三条链的联网 e2e：搜模组 → 搜资源包 → 把资源包装进一个实例。
///
/// 门槛比 widget 测试高：要 `TAPMC_ROOT`（会写盘）和 `TAPMC_NET=1`（要联网）。
/// 两个都不设时整组跳过，`flutter test` 默认跑不出网。
///
/// ```
/// cd app
/// TAPMC_ROOT=/tmp/tapmc-catalog-e2e TAPMC_NET=1 flutter test test/catalog_flow_test.dart
/// ```
const String _dylib = '../target/debug/libtapmc_ffi.dylib';

Object get _skipReason {
  if ((Platform.environment['TAPMC_ROOT'] ?? '').isEmpty) {
    return '需要 TAPMC_ROOT 指向临时目录（见文件头注释）';
  }
  if (Platform.environment['TAPMC_NET'] != '1') {
    return '需要 TAPMC_NET=1 才跑联网用例';
  }
  return false;
}

/// 手写一个最小实例：联网测试只要目录结构和 `instance.json`。
///
/// 这里直接用 `dart:io` 而不走 FFI——测试要造的就是「已经装好的实例」这个前置条件，
/// 用安装流造它等于先跑一遍几十秒的下载。
void _seedInstance(String root, String id, String gameVersion) {
  final Directory dir = Directory('$root/instances/$id');
  // 每次从干净目录开始：上一次跑剩下的 zip 会让「重复装」用例在第一次装时就撞名。
  if (dir.existsSync()) {
    dir.deleteSync(recursive: true);
  }
  dir.createSync(recursive: true);
  Directory('${dir.path}/.minecraft/mods').createSync(recursive: true);
  Directory('${dir.path}/.minecraft/resourcepacks').createSync(recursive: true);
  File('${dir.path}/instance.json').writeAsStringSync(
    const JsonEncoder.withIndent('  ').convert(<String, Object?>{
      'id': id,
      'name': id,
      'game_version': gameVersion,
      'loader': 'fabric',
      'loader_version': '0.15.11',
      'version_id': 'fabric-loader-0.15.11-$gameVersion',
      'memory': <String, Object?>{'kind': 'auto'},
      'java_path': null,
      'window_width': 854,
      'window_height': 480,
      'created_at': '2026-12-01T00:00:00Z',
      'last_played_at': null,
    }),
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    if (_skipReason case final String _) {
      return;
    }
    final File lib = File(_dylib);
    await RustLib.init(
      externalLibrary: ExternalLibrary.open(lib.absolute.path),
    );
  });

  test('搜模组：sodium 在 Fabric 1.20.1 上搜得到', () async {
    final List<CatalogHit> hits = await searchCatalog(
      kind: 'mod',
      query: 'sodium',
      loader: 'fabric',
      gameVersion: '1.20.1',
      limit: 5,
    );
    expect(hits, isNotEmpty);
    expect(
      hits.any((CatalogHit hit) => hit.title.toLowerCase().contains('sodium')),
      isTrue,
      reason: '搜 sodium 却没一个标题带 sodium：${hits.map((CatalogHit h) => h.title)}',
    );
    expect(hits.first.slug, isNotEmpty);
  }, skip: _skipReason);

  test(
    '搜资源包并按类型装进去（zip 路径）',
    () async {
      final String root = Platform.environment['TAPMC_ROOT']!;
      const String id = 'catalog-test';
      _seedInstance(root, id, '1.20.1');

      final List<CatalogHit> hits = await searchCatalog(
        kind: 'resourcepack',
        query: 'faithful',
        loader: '',
        gameVersion: '',
        limit: 5,
      );
      expect(hits, isNotEmpty, reason: '资源包搜索返回空');

      final CatalogInstalled installed = await installCatalog(
        instanceId: id,
        kind: 'resourcepack',
        project: hits.first.slug,
      );
      expect(installed.filename, endsWith('.zip'));
      expect(
        File(installed.path).existsSync(),
        isTrue,
        reason: '装完文件不在：${installed.path}',
      );
      expect(installed.path, contains('/resourcepacks/'));
      // 资源包从几 MB 到几十 MB 都有，默认 30 秒不够。
    },
    skip: _skipReason,
    timeout: const Timeout(Duration(minutes: 3)),
  );

  test('重复装同一个资源包会报「已存在」而不是静默覆盖', () async {
    final String root = Platform.environment['TAPMC_ROOT']!;
    const String id = 'catalog-test';
    _seedInstance(root, id, '1.20.1');

    final List<CatalogHit> hits = await searchCatalog(
      kind: 'resourcepack',
      query: 'faithful',
      loader: '',
      gameVersion: '',
      limit: 5,
    );
    final String slug = hits.first.slug;
    final CatalogInstalled first = await installCatalog(
      instanceId: id,
      kind: 'resourcepack',
      project: slug,
    );
    expect(File(first.path).existsSync(), isTrue);

    await expectLater(
      installCatalog(instanceId: id, kind: 'resourcepack', project: slug),
      throwsA(anything),
    );
  }, skip: _skipReason);
}
