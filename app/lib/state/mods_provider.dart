import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../rust/api/mods.dart';
import 'game_provider.dart';

/// 模组页当前操作的实例。
///
/// 默认跟着全局选中实例走（启动页选谁这里就是谁）；用户在本页的下拉里换实例
/// 会覆盖它，但不写回 `selectedIdProvider`——页面之间的选择互不打扰。
final NotifierProvider<ModsInstanceNotifier, String?> modsInstanceProvider =
    NotifierProvider<ModsInstanceNotifier, String?>(ModsInstanceNotifier.new);

/// 模组页实例选择。
class ModsInstanceNotifier extends Notifier<String?> {
  @override
  String? build() => ref.watch(selectedIdProvider);

  /// 手选一个实例。
  void pick(String? id) => state = id;
}

/// 某个实例的已装模组。
final modsListingProvider = FutureProvider.family<ModListing, String>(
  (Ref ref, String instanceId) => modsList(instanceId: instanceId),
);

/// 某个实例的依赖/冲突报告。
final modsReportProvider = FutureProvider.family<ModReport, String>(
  (Ref ref, String instanceId) => modsReport(instanceId: instanceId),
);
