import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:tapmc/rust/api/catalog.dart';
import 'package:tapmc/rust/api/mods.dart';
import 'package:tapmc/rust/frb_generated.dart';

/// 模组页四条链的联网 e2e：装一个真模组 → 列表看得到 → 禁用后变禁用态 →
/// 依赖报告能跑 → 刚装的是最新版。
///
/// 门槛同 `catalog_flow_test.dart`：`TAPMC_ROOT`（写盘）+ `TAPMC_NET=1`（联网）。
///
/// ```
/// cd app
/// TAPMC_ROOT=/tmp/tapmc-mods-flow TAPMC_NET=1 flutter test test/mods_flow_test.dart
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

void _seedInstance(String root, String id, String gameVersion) {
  final Directory dir = Directory('$root/instances/$id');
  if (dir.existsSync()) {
    dir.deleteSync(recursive: true);
  }
  Directory('${dir.path}/.minecraft/mods').createSync(recursive: true);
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

  test(
    '装一个真模组：列表→禁用→报告→查更新',
    () async {
      final String root = Platform.environment['TAPMC_ROOT']!;
      const String id = 'mods-flow';
      _seedInstance(root, id, '1.20.1');

      final CatalogInstalled installed = await installCatalog(
        instanceId: id,
        kind: 'mod',
        project: 'fabric-api',
      );
      expect(installed.filename, endsWith('.jar'));

      // ① 列表：真 jar 的元数据要能读出来（id/name/version 非空）。
      final ModListing listing = await modsList(instanceId: id);
      expect(listing.entries, hasLength(1));
      final ModRow row = listing.entries.single;
      expect(row.enabled, isTrue);
      expect(row.id, isNotEmpty);
      expect(row.name, isNotEmpty);
      expect(row.version, isNotEmpty);
      expect(row.size, greaterThan(1024));
      expect(listing.failed, isEmpty);

      // ② 依赖报告：fabric-api 自己没前置，应该零缺失。
      final ModReport report = await modsReport(instanceId: id);
      expect(report.checked, 1);
      expect(report.missing, isEmpty);

      // ③ 禁用：文件名换成 .disabled，列表里还在、但是禁用态。
      await modsSetEnabled(
        instanceId: id,
        filename: row.filename,
        enabled: false,
      );
      final ModListing disabled = await modsList(instanceId: id);
      expect(disabled.enabledCount, 0);
      expect(disabled.entries.single.enabled, isFalse);
      expect(disabled.entries.single.filename, endsWith('.disabled'));

      // ④ 再启用回来：路径能回去，元数据仍然读得出。
      await modsSetEnabled(
        instanceId: id,
        filename: disabled.entries.single.filename,
        enabled: true,
      );
      final ModListing again = await modsList(instanceId: id);
      expect(again.enabledCount, 1);
      expect(again.entries.single.filename, row.filename);

      // ⑤ 更新检测：刚装的是源上最新的，结果应为空。
      final List<UpdateRow> updates = await modsCheckUpdates(instanceId: id);
      expect(updates, isEmpty);

      // ⑥ 删掉：目录里那个 jar 不在了。
      await modsRemove(instanceId: id, filename: row.filename);
      final ModListing empty = await modsList(instanceId: id);
      expect(empty.entries, isEmpty);
      expect(
        File('$root/instances/$id/.minecraft/mods/${row.filename}')
            .existsSync(),
        isFalse,
      );
    },
    skip: _skipReason,
    timeout: const Timeout(Duration(minutes: 3)),
  );
}
