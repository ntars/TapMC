/// 下载/安装进度。Rust 侧通过 FFI 以流式事件推送，Dart 侧只做展示。
///
/// 为什么区分 stage 与 label：stage 是稳定枚举（可做统计与 UI 分支），
/// label 是人话（随版本可改，不参与判断）。
enum TaskStage {
  queued,
  resolving,
  downloading,
  verifying,
  extracting,
  installing,
  launching,
  done,
  failed,
  cancelled,
}

extension TaskStageX on TaskStage {
  bool get isTerminal =>
      this == TaskStage.done ||
      this == TaskStage.failed ||
      this == TaskStage.cancelled;

  String get label => switch (this) {
    TaskStage.queued => '排队中',
    TaskStage.resolving => '解析元数据',
    TaskStage.downloading => '下载中',
    TaskStage.verifying => '校验中',
    TaskStage.extracting => '解压中',
    TaskStage.installing => '安装中',
    TaskStage.launching => '启动中',
    TaskStage.done => '完成',
    TaskStage.failed => '失败',
    TaskStage.cancelled => '已取消',
  };
}

class TaskProgress {
  const TaskProgress({
    this.stage = TaskStage.queued,
    this.label = '',
    this.done = 0,
    this.total = 0,
    this.bytesPerSecond = 0,
    this.failure,
  });

  final TaskStage stage;
  final String label;

  /// 已完成的项数（文件数或字节数，由调用方约定；同一次任务内保持一致）。
  final int done;
  final int total;
  final int bytesPerSecond;
  final String? failure;

  /// 0..1；`total == 0` 时返回 null，表示“进度未知”而不是 0（避免 UI 显示 0% 卡住）。
  double? get fraction {
    if (total <= 0) return null;
    final double f = done / total;
    return f.clamp(0.0, 1.0);
  }

  /// 剩余秒数；速度未知时返回 null。
  int? get etaSeconds {
    if (bytesPerSecond <= 0 || total <= 0) return null;
    final int remain = total - done;
    if (remain <= 0) return 0;
    return (remain / bytesPerSecond).ceil();
  }

  String get percentText =>
      fraction == null ? '—' : '${(fraction! * 100).toStringAsFixed(1)}%';

  TaskProgress copyWith({
    TaskStage? stage,
    String? label,
    int? done,
    int? total,
    int? bytesPerSecond,
    String? failure,
  }) => TaskProgress(
    stage: stage ?? this.stage,
    label: label ?? this.label,
    done: done ?? this.done,
    total: total ?? this.total,
    bytesPerSecond: bytesPerSecond ?? this.bytesPerSecond,
    failure: failure ?? this.failure,
  );
}
