import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../domain/instance.dart';

/// 实例列表的唯一来源。真正的扫描/读写由 Rust 侧 `tapmc_install` 完成，
/// Dart 只持有投影，不在本地拼路径（R-TAP-04）。
final NotifierProvider<InstanceListNotifier, List<MinecraftInstance>>
instanceListProvider =
    NotifierProvider<InstanceListNotifier, List<MinecraftInstance>>(
      InstanceListNotifier.new,
    );

class InstanceListNotifier extends Notifier<List<MinecraftInstance>> {
  @override
  List<MinecraftInstance> build() => const <MinecraftInstance>[];

  void replaceAll(List<MinecraftInstance> items) {
    state = List<MinecraftInstance>.unmodifiable(items);
  }

  /// 按 id 插入或替换。列表顺序按 `lastPlayedAt` 倒序，最近玩的在最上面。
  void upsert(MinecraftInstance instance) {
    final List<MinecraftInstance> next =
        <MinecraftInstance>[
          for (final MinecraftInstance i in state)
            if (i.id != instance.id) i,
          instance,
        ]..sort((MinecraftInstance a, MinecraftInstance b) {
          final DateTime x =
              a.lastPlayedAt ?? DateTime.fromMillisecondsSinceEpoch(0);
          final DateTime y =
              b.lastPlayedAt ?? DateTime.fromMillisecondsSinceEpoch(0);
          return y.compareTo(x);
        });
    state = List<MinecraftInstance>.unmodifiable(next);
  }

  void remove(String id) {
    state = List<MinecraftInstance>.unmodifiable(
      state.where((MinecraftInstance i) => i.id != id),
    );
  }

  MinecraftInstance? byId(String id) {
    for (final MinecraftInstance i in state) {
      if (i.id == id) return i;
    }
    return null;
  }
}

/// 当前选中的实例 id（null = 未选中，启动页显示引导）。
final NotifierProvider<SelectedInstanceIdNotifier, String?>
selectedInstanceIdProvider =
    NotifierProvider<SelectedInstanceIdNotifier, String?>(
      SelectedInstanceIdNotifier.new,
    );

class SelectedInstanceIdNotifier extends Notifier<String?> {
  @override
  String? build() => null;

  void select(String? id) => state = id;

  void clear() => state = null;
}

/// 选中的实例对象（列表里查不到时为 null）。
final Provider<MinecraftInstance?> selectedInstanceProvider =
    Provider<MinecraftInstance?>((ref) {
      final String? id = ref.watch(selectedInstanceIdProvider);
      if (id == null) return null;
      for (final MinecraftInstance i in ref.watch(instanceListProvider)) {
        if (i.id == id) return i;
      }
      return null;
    });
