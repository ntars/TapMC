//! 下载页的数据源。
//!
//! 搜索与安装都是「用户点一下才有结果」的动作，状态留在页面里就够了；
//! 只有版本清单需要预热（进页面就该有列表），所以放这里做 provider。

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../rust/api/catalog.dart';

/// 版本列表要不要带快照。
class ShowSnapshotsNotifier extends Notifier<bool> {
  @override
  bool build() => false;

  /// 切换。
  void set(bool value) => state = value;
}

/// 版本列表要不要带快照的开关。
final NotifierProvider<ShowSnapshotsNotifier, bool> showSnapshotsProvider =
    NotifierProvider<ShowSnapshotsNotifier, bool>(ShowSnapshotsNotifier.new);

/// 官方版本清单（走本地缓存，断网时拿上次的结果）。
final FutureProvider<List<VersionRow>> versionListProvider =
    FutureProvider<List<VersionRow>>((Ref ref) {
      final bool snapshots = ref.watch(showSnapshotsProvider);
      // 只取前 200 条：清单里有一千多个老版本，全铺出来既没人翻也拖慢首屏。
      return versionList(includeSnapshots: snapshots, limit: 200);
    });

/// 搜索用的内容类型（与 Modrinth 的 `project_type` 对齐）。
enum ContentTab {
  /// 模组。
  mod('mod', '模组', '.jar'),

  /// 资源包。
  resourcePack('resourcepack', '资源包', '.zip'),

  /// 光影。
  shader('shader', '光影', '.zip');

  const ContentTab(this.id, this.label, this.extension);

  /// 传给 Rust 的字面量。
  final String id;

  /// 界面上的名字。
  final String label;

  /// 落盘的扩展名（只是给界面提示用）。
  final String extension;
}
