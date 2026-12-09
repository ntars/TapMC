import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../rust/api/game.dart' as game;
import '../rust/api/api/game.dart' as _gen;
import '../rust/api/instance.dart' show listInstances, InstanceSummary;

/// 实例列表。真实数据来自 Rust（`tapmc-install` 扫磁盘），Dart 不拼路径。
///
/// 用 `FutureProvider` 而不是 `Notifier`：列表没有「本地编辑」这一步，
/// 所有变更都发生在 Rust 侧，改完 `ref.invalidate` 重扫一遍即可，
/// 免得两边各存一份、谁也不知道哪份是真的。
final FutureProvider<List<InstanceSummary>> instancesProvider =
    FutureProvider<List<InstanceSummary>>((Ref ref) => listInstances());

/// 正在运行的实例 id 集合。
///
/// 只在收到「启停」事件时刷新，不做轮询——轮询会让界面每两秒重绘一次，
/// 而这个状态本来只有用户点按钮才会变。
final NotifierProvider<RunningNotifier, Set<String>> runningProvider =
    NotifierProvider<RunningNotifier, Set<String>>(RunningNotifier.new);

class RunningNotifier extends Notifier<Set<String>> {
  @override
  Set<String> build() {
    // 第一次读时对齐一次磁盘/进程真实状态（比如上次退出时游戏还在跑）。
    unawaited(refresh());
    return const <String>{};
  }

  Future<void> refresh() async {
    try {
      state = (await game.runningInstances()).toSet();
    } catch (_) {
      // 进程表读不到不影响界面：当作没有在跑的实例。
      state = const <String>{};
    }
  }

  void markRunning(String id, {required bool running}) {
    final Set<String> next = <String>{...state};
    if (running) {
      next.add(id);
    } else {
      next.remove(id);
    }
    state = next;
  }
}

/// 游戏日志（启动页右侧面板）。
///
/// 只保留最近 [maxLines] 行：一个整合包启动能刷几万行，全留着会把内存吃干，
/// 而用户真正会往回翻的也就最后几百行。
final NotifierProvider<GameLogNotifier, List<game.GameLogLine>> gameLogProvider =
    NotifierProvider<GameLogNotifier, List<game.GameLogLine>>(GameLogNotifier.new);

class GameLogNotifier extends Notifier<List<game.GameLogLine>> {
  /// 保留的最大行数。
  static const int maxLines = 2000;

  StreamSubscription<_gen.GameLogLine>? _subscription;

  @override
  List<game.GameLogLine> build() {
    ref.onDispose(() {
      unawaited(_subscription?.cancel());
      _subscription = null;
    });
    return const <game.GameLogLine>[];
  }

  /// 当前是否有日志流在跑。
  bool get isAttached => _subscription != null;

  /// 订阅一个实例的启动日志；返回的 future 在游戏退出时带着退出码完成。
  Future<int> attach(String instanceId, {bool offline = true}) async {
    unawaited(_subscription?.cancel());
    state = const <game.GameLogLine>[];
    final Completer<int> exited = Completer<int>();
    _subscription = game.launchInstance(instanceId: instanceId, offline: offline)
        .listen(
          (_gen.GameLogLine line) {
            final game.GameLogLine converted = game.GameLogLine.fromGen(line);
            final List<game.GameLogLine> next = <game.GameLogLine>[...state, converted];
            state = next.length <= maxLines
                ? next
                : next.sublist(next.length - maxLines);
          },
          onError: (Object error) {
            state = <game.GameLogLine>[
              ...state,
              game.GameLogLine(level: 'ERROR', message: '启动失败：$error'),
            ];
            _detach();
            if (!exited.isCompleted) exited.complete(-1);
          },
          onDone: () {
            _detach();
            if (!exited.isCompleted) exited.complete(0);
          },
          cancelOnError: false,
        );
    return exited.future;
  }

  void _detach() {
    _subscription = null;
  }

  void clear() {
    unawaited(_subscription?.cancel());
    _detach();
    state = const <game.GameLogLine>[];
  }
}

/// 当前选中的实例 id（启动页左栏高亮哪一项）。
final NotifierProvider<SelectedIdNotifier, String?> selectedIdProvider =
    NotifierProvider<SelectedIdNotifier, String?>(SelectedIdNotifier.new);

class SelectedIdNotifier extends Notifier<String?> {
  @override
  String? build() => null;

  void select(String? id) => state = id;
}
