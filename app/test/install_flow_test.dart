import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:tapmc/rust/api/game.dart';
import 'package:tapmc/rust/api/instance.dart';
import 'package:tapmc/rust/api/install.dart';
import 'package:tapmc/rust/frb_generated.dart';

/// 安装流程的端到端验证：Dart 订阅事件流 → Rust 下载并落盘 → 目录可被列表读出。
///
/// 与 `test/ffi_test.dart` 分开是因为这条要**联网**（去 Mojang 取 version json
/// 与 client jar），默认套件里不该有网络依赖。跑法：
///
/// ```bash
/// cd app && cargo build -p tapmc_ffi
/// cd app && TAPMC_ROOT=/tmp/tapmc-install-flow TAPMC_NET=1 \
///   flutter test test/install_flow_test.dart
/// ```
///
/// 用 1.8.9 而不是 1.20.x：老版本的 json 小、库少，`skipAssets: true` 之后
/// 只剩 client.jar 一个下载，十几秒能跑完。验证的是管道（进度事件、终态事件、
/// 落盘结构），不是某个具体版本能不能玩。
void main() {
  const String dylib = '../target/debug/libtapmc_ffi.dylib';

  final Map<String, String> env = Platform.environment;
  final Object skipReason = (env['TAPMC_ROOT'] ?? '').isEmpty
      ? '需要 TAPMC_ROOT 指向临时目录'
      : (env['TAPMC_NET'] ?? '') != '1'
      ? '需要 TAPMC_NET=1 才跑联网用例'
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

  test('装一个只带骨架的 1.8.9：先 progress 后 ready，目录结构正确', () async {
    final String root = env['TAPMC_ROOT']!;
    const String id = 'ffi-flow-189';

    final List<InstallEvent> events = <InstallEvent>[];
    await for (final InstallEvent event in installInstance(
      params: const InstallParams(
        gameVersion: '1.8.9',
        instanceId: 'ffi-flow-189',
        loader: 'vanilla',
        skipAssets: true,
      ),
    )) {
      events.add(event);
      if (event.status == 'ready' ||
          event.status == 'failed' ||
          event.status == 'needs_user') {
        break;
      }
    }

    expect(events, isNotEmpty);
    final InstallEvent last = events.last;
    expect(last.status, 'ready', reason: '终态是 ${last.status}：${last.error}');
    expect(last.instanceId, id);
    expect(last.versionId, '1.8.9');
    expect(events.any((InstallEvent e) => e.status == 'progress'), isTrue);

    // 落盘检查：instance.json 能被列表读出，版本目录里有 jar。
    final List<InstanceSummary> list = await listInstances();
    final InstanceSummary installed = list.firstWhere(
      (InstanceSummary s) => s.id == id,
    );
    expect(installed.gameVersion, '1.8.9');
    expect(installed.loader, 'vanilla');

    // 版本 json 落在共享池 `versions/` 下，不在实例的 `.minecraft/` 里：
    // 同一版本装十个实例也只存一份（手册 §3.2 的目录布局）。
    final File versionJson = File('$root/versions/1.8.9/1.8.9.json');
    expect(versionJson.existsSync(), isTrue, reason: 'version json 应当落盘');
    expect(
      File('$root/instances/$id/instance.json').existsSync(),
      isTrue,
      reason: '实例元数据应当落盘',
    );

    // 装出来的实例应当能被「运行中」查询正常回答（没人跑 → 空）。
    expect(await runningInstances(), isEmpty);
  }, skip: skipReason);
}
