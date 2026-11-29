import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../domain/progress.dart';

/// 全局任务进度（同一时刻只跑一个安装/下载任务；多任务是 v0.2 的事）。
final NotifierProvider<TaskProgressNotifier, TaskProgress>
taskProgressProvider = NotifierProvider<TaskProgressNotifier, TaskProgress>(
  TaskProgressNotifier.new,
);

class TaskProgressNotifier extends Notifier<TaskProgress> {
  @override
  TaskProgress build() => const TaskProgress();

  void begin(String label) {
    state = TaskProgress(stage: TaskStage.resolving, label: label);
  }

  void update(TaskProgress next) => state = next;

  /// 单调推进：`done` 只增不减，防止乱序事件让进度条倒退。
  void advance({int? done, int? total, int? bytesPerSecond}) {
    final int nextDone = done ?? state.done;
    state = state.copyWith(
      done: nextDone < state.done ? state.done : nextDone,
      total: total ?? state.total,
      bytesPerSecond: bytesPerSecond ?? state.bytesPerSecond,
      stage: TaskStage.downloading,
    );
  }

  void stage(TaskStage stage, {String? label}) =>
      state = state.copyWith(stage: stage, label: label);

  void fail(String reason) =>
      state = state.copyWith(stage: TaskStage.failed, failure: reason);

  void finish() =>
      state = state.copyWith(stage: TaskStage.done, done: state.total);

  void reset() => state = const TaskProgress();
}

/// 是否应显示进度条：仅“进行中”显示，终态由调用方单独提示。
final Provider<bool> taskRunningProvider = Provider<bool>((ref) {
  final TaskProgress p = ref.watch(taskProgressProvider);
  return p.stage != TaskStage.queued && !p.stage.isTerminal;
});
