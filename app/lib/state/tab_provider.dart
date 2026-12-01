import 'package:flutter_riverpod/flutter_riverpod.dart';

/// 一个标签。标签可以指向一个实例，也可以指向一个功能页（开服台 / 日志 / AI）。
///
/// 手册 §2.9：**关标签 ≠ 关实例**。所以标签只是 UI 上的一个视图引用，
/// 不是进程的所有者——`instanceId` 指向的进程生命周期与标签无关。
class TabRef {
  const TabRef({required this.id, required this.title, this.instanceId});

  /// 标签自身 id，与 instanceId 解耦：同一个实例可以被关掉标签再重新打开。
  final String id;
  final String title;

  /// 为 null 表示这是一个功能页标签（开服台 / 日志 / AI），不绑实例。
  final String? instanceId;

  TabRef copyWith({String? title}) =>
      TabRef(id: id, title: title ?? this.title, instanceId: instanceId);
}

/// 标签集合。**唯一职责是管 UI**，不碰进程。
final NotifierProvider<TabListNotifier, List<TabRef>> tabListProvider =
    NotifierProvider<TabListNotifier, List<TabRef>>(TabListNotifier.new);

class TabListNotifier extends Notifier<List<TabRef>> {
  @override
  List<TabRef> build() => const <TabRef>[];

  void open(TabRef tab) {
    // 同一 instanceId 只允许一个标签：多开同一个实例的 UI 没有意义，
    // 而且两个标签同时改同一个实例的设置会互相覆盖。
    if (tab.instanceId != null &&
        state.any((TabRef t) => t.instanceId == tab.instanceId)) {
      return;
    }
    state = <TabRef>[...state, tab];
  }

  /// 关闭标签。**不停进程**——这是整个设计的地基，改这里要想清楚。
  void close(String tabId) {
    state = <TabRef>[
      for (final TabRef t in state)
        if (t.id != tabId) t,
    ];
  }

  void rename(String tabId, String title) {
    state = <TabRef>[
      for (final TabRef t in state)
        t.id == tabId ? t.copyWith(title: title) : t,
    ];
  }

  /// 实例被真正删除时，连带清掉它的标签（这条是唯一该联动的地方）。
  void closeByInstance(String instanceId) {
    state = <TabRef>[
      for (final TabRef t in state)
        if (t.instanceId != instanceId) t,
    ];
  }
}

/// 当前激活的标签 id。
final NotifierProvider<ActiveTabNotifier, String?> activeTabProvider =
    NotifierProvider<ActiveTabNotifier, String?>(ActiveTabNotifier.new);

class ActiveTabNotifier extends Notifier<String?> {
  @override
  String? build() => null;

  void select(String? id) => state = id;
}
