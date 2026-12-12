import 'package:flutter_riverpod/flutter_riverpod.dart';

/// 标签类型：实例（游戏客户端）或服务端（开服台）。
enum TabKind { instance, server }

/// 一个标签。一标签 = 一个实例或一个服务端（清单一.1/一.2）。
///
/// 手册 §2.9：**关标签 ≠ 关实例**。所以标签只是 UI 上的一个视图引用，
/// 不是进程的所有者——`instanceId` / `serverId` 指向的进程生命周期与标签无关。
class TabRef {
  const TabRef({
    required this.id,
    required this.title,
    this.instanceId,
    this.serverId,
  });

  /// 标签自身 id，与 instanceId / serverId 解耦：同一个对象可以被关掉标签再重新打开。
  final String id;
  final String title;

  /// 指向游戏实例（`TabKind.instance` 时非空）。
  final String? instanceId;

  /// 指向服务端（`TabKind.server` 时非空）。
  final String? serverId;

  TabKind get kind => serverId != null ? TabKind.server : TabKind.instance;

  /// 绑定的对象 id（实例或服务端），用于同对象单标签约束。
  String? get boundId => kind == TabKind.server ? serverId : instanceId;

  TabRef copyWith({String? title}) =>
      TabRef(id: id, title: title ?? this.title, instanceId: instanceId, serverId: serverId);
}

/// 标签集合。**唯一职责是管 UI**，不碰进程。
final NotifierProvider<TabListNotifier, List<TabRef>> tabListProvider =
    NotifierProvider<TabListNotifier, List<TabRef>>(TabListNotifier.new);

class TabListNotifier extends Notifier<List<TabRef>> {
  @override
  List<TabRef> build() => const <TabRef>[];

  void open(TabRef tab) {
    // 同一对象（实例或服务端）只允许一个标签：多开同一个对象的 UI 没有意义，
    // 而且两个标签同时改同一个对象的设置会互相覆盖。
    if (tab.boundId != null &&
        state.any((TabRef t) => t.boundId == tab.boundId)) {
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

  /// 服务端被真正删除时，连带清掉它的标签。
  void closeByServer(String serverId) {
    state = <TabRef>[
      for (final TabRef t in state)
        if (t.serverId != serverId) t,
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
