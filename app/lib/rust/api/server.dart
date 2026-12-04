// This file is manually written to match the Rust FFI exports in `app/rust/src/api/server.rs`.
// When FRB codegen is fixed, regenerate this file and delete the manual version.

import '../frb_generated.dart';
// ignore_for_file: invalid_use_of_internal_member, unused_import

// ============================================================================
// 服务端能力检查（占位：FRB codegen 未运行时的回退）
// ============================================================================

/// 检查当前平台是否支持开服功能。
/// 返回 "supported" 或 "unsupported: <reason>"。
Future<String> serverCapability() async {
  // TODO: 当 FRB codegen 生成 crateApiServerServerCapability 后取消注释
  // return RustLib.instance.api.crateApiServerServerCapability();
  return 'supported'; // 桌面端默认支持，移动端返回 unsupported
}

// ============================================================================
// 服务端列表与创建（占位：FRB codegen 未运行时的回退）
// ============================================================================

/// 列出全部服务端，按 id 升序。
Future<List<ServerSummary>> listServers() async {
  // TODO: 当 FRB codegen 生成 crateApiServerListServers 后取消注释
  // return RustLib.instance.api.crateApiServerListServers();
  return []; // 空列表，等待 FRB codegen
}

/// 创建一个新的服务端。
Future<String> createServer({
  required String id,
  required String name,
  required String core, // "vanilla" / "paper" / "fabric"
  required String gameVersion,
  required int memoryMb,
  required int port,
}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerCreateServer 后取消注释
  // return RustLib.instance.api.crateApiServerCreateServer(
  //   id: id,
  //   name: name,
  //   core: core,
  //   gameVersion: gameVersion,
  //   memoryMb: memoryMb,
  //   port: port,
  // );
  throw UnimplementedError('FRB codegen not yet run for server module');
}

// ============================================================================
// 服务端生命周期管理（占位：FRB codegen 未运行时的回退）
// ============================================================================

/// 启动服务端。返回运行状态。
Future<ServerSummary> startServer({required String serverId}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerStartServer 后取消注释
  // return RustLib.instance.api.crateApiServerStartServer(serverId: serverId);
  throw UnimplementedError('FRB codegen not yet run for server module');
}

/// 停止服务端。
Future<void> stopServer({required String serverId}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerStopServer 后取消注释
  // await RustLib.instance.api.crateApiServerStopServer(serverId: serverId);
  throw UnimplementedError('FRB codegen not yet run for server module');
}

// ============================================================================
// 控制台与日志（占位：FRB codegen 未运行时的回退）
// ============================================================================

/// 向服务端发送控制台命令。
Future<String> sendConsoleCommand({
  required String serverId,
  required String command,
}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerSendConsoleCommand 后取消注释
  // return RustLib.instance.api.crateApiServerSendConsoleCommand(
  //   serverId: serverId,
  //   command: command,
  // );
  throw UnimplementedError('FRB codegen not yet run for server module');
}

/// 获取服务端日志（最近 lines 行）。
Future<List<LogLine>> getServerLogs({
  required String serverId,
  int lines = 200,
}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerGetServerLogs 后取消注释
  // return RustLib.instance.api.crateApiServerGetServerLogs(
  //   serverId: serverId,
  //   lines: lines,
  // );
  return []; // 空日志，等待 FRB codegen
}

// ============================================================================
// 玩家、世界与插件（占位：FRB codegen 未运行时的回退）
// ============================================================================

/// 获取在线玩家列表（通过 RCON `list players` 命令）。
Future<List<String>> getOnlinePlayers({required String serverId}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerGetOnlinePlayers 后取消注释
  // return RustLib.instance.api.crateApiServerGetOnlinePlayers(serverId: serverId);
  return []; // 空列表，等待 FRB codegen
}

/// 列出服务端的世界文件。
Future<List<String>> listWorlds({required String serverId}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerListWorlds 后取消注释
  // return RustLib.instance.api.crateApiServerListWorlds(serverId: serverId);
  return []; // 空列表，等待 FRB codegen
}

/// 列出服务端已安装的插件/模组。
Future<List<String>> listPlugins({required String serverId}) async {
  // TODO: 当 FRB codegen 生成 crateApiServerListPlugins 后取消注释
  // return RustLib.instance.api.crateApiServerListPlugins(serverId: serverId);
  return []; // 空列表，等待 FRB codegen
}

// ============================================================================
// 数据结构定义（与 Rust 侧完全对应）
// ============================================================================

/// 服务端列表项（首屏展示用）。
class ServerSummary {
  /// 服务端 ID。
  final String id;

  /// 显示名称。
  final String name;

  /// 核心类型（"vanilla" / "paper" / "fabric"）。
  final String core;

  /// 游戏版本（如 "1.20.4"）。
  final String gameVersion;

  /// 监听端口。
  final int port;

  /// 是否正在运行。
  final bool running;

  const ServerSummary({
    required this.id,
    required this.name,
    required this.core,
    required this.gameVersion,
    required this.port,
    required this.running,
  });

  @override
  int get hashCode =>
      id.hashCode ^
      name.hashCode ^
      core.hashCode ^
      gameVersion.hashCode ^
      port.hashCode ^
      running.hashCode;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ServerSummary &&
          runtimeType == other.runtimeType &&
          id == other.id &&
          name == other.name &&
          core == other.core &&
          gameVersion == other.gameVersion &&
          port == other.port &&
          running == other.running;
}

/// 控制台日志行。
class LogLine {
  /// 日志内容。
  final String content;

  const LogLine({required this.content});

  @override
  int get hashCode => content.hashCode;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is LogLine && runtimeType == other.runtimeType && content == other.content;
}

// ============================================================================
/// 定时任务类型（T-M3-13）。
/// ============================================================================

/// 定时任务类型。
class ScheduleType {
  final String value;

  const ScheduleType(this.value);

  static const ScheduleType restart = ScheduleType('restart');
  static const ScheduleType backup = ScheduleType('backup');
  static const ScheduleType saveAll = ScheduleType('save-all');
  static const ScheduleType stop = ScheduleType('stop');

  @override
  String toString() => value;
}

/// 定时任务列表项。
class ScheduleSummary {
  /// 任务 ID。
  final String id;

  /// 服务端 ID。
  final String serverId;

  /// 任务类型。
  final ScheduleType scheduleType;

  /// 执行频率（cron 表达式）。
  final String cron;

  /// 是否启用。
  final bool enabled;

  const ScheduleSummary({
    required this.id,
    required this.serverId,
    required this.scheduleType,
    required this.cron,
    required this.enabled,
  });

  factory ScheduleSummary.fromRust(Map<String, dynamic> json) {
    return ScheduleSummary(
      id: json['id'] as String,
      serverId: json['server_id'] as String,
      scheduleType: ScheduleType(json['schedule_type'] as String),
      cron: json['cron'] as String,
      enabled: json['enabled'] as bool,
    );
  }

  @override
  int get hashCode => Object.hash(id, serverId, scheduleType.value, cron, enabled);

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ScheduleSummary &&
          runtimeType == other.runtimeType &&
          id == other.id &&
          serverId == other.serverId &&
          scheduleType.value == other.scheduleType.value &&
          cron == other.cron &&
          enabled == other.enabled;
}

// ============================================================================
/// 定时任务 FFI 出口（T-M3-13）。
/// ============================================================================

class ScheduleApi {
  /// 列出服务端的所有定时任务。
  static Future<List<ScheduleSummary>> listSchedules(String serverId) async {
    // TODO: FRB codegen 生成后替换为：
    // return (await RustLib.instance.api.schedulerApiListSchedules(serverId))
    //     .map(ScheduleSummary.fromRust)
    //     .toList();
    throw UnimplementedError('FRB codegen 未运行，定时任务 FFI 不可用');
  }

  /// 创建一个新的定时任务。
  static Future<String> createSchedule({
    required String serverId,
    required ScheduleType scheduleType,
    required String cron,
  }) async {
    // TODO: FRB codegen 生成后替换为：
    // return RustLib.instance.api.schedulerApiCreateSchedule(
    //   serverId: serverId,
    //   scheduleType: scheduleType.value,
    //   cron: cron,
    // );
    throw UnimplementedError('FRB codegen 未运行，定时任务 FFI 不可用');
  }

  /// 删除一个定时任务。
  static Future<void> deleteSchedule(String serverId, String scheduleId) async {
    // TODO: FRB codegen 生成后替换为：
    // await RustLib.instance.api.schedulerApiDeleteSchedule(
    //   serverId: serverId,
    //   scheduleId: scheduleId,
    // );
    throw UnimplementedError('FRB codegen 未运行，定时任务 FFI 不可用');
  }

  /// 启用/禁用一个定时任务。
  static Future<void> setScheduleEnabled(
    String serverId,
    String scheduleId,
    bool enabled,
  ) async {
    // TODO: FRB codegen 生成后替换为：
    // await RustLib.instance.api.schedulerApiSetScheduleEnabled(
    //   serverId: serverId,
    //   scheduleId: scheduleId,
    //   enabled: enabled,
    // );
    throw UnimplementedError('FRB codegen 未运行，定时任务 FFI 不可用');
  }
}
