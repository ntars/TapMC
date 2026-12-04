import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../rust/api/server.dart' as rust;

/// 服务端信息（T-M3-07…13 FFI 已接）。
class ServerInfo {
  const ServerInfo({
    required this.id,
    required this.name,
    required this.core,
    required this.version,
    required this.port,
    required this.running,
  });

  final String id;
  final String name;
  final String core;
  final String version;
  final int port;
  final bool running;

  /// 从 Rust FFI 的 ServerSummary 转换。
  factory ServerInfo.fromRust(rust.ServerSummary summary) {
    return ServerInfo(
      id: summary.id,
      name: summary.name,
      core: summary.core,
      version: summary.gameVersion,
      port: summary.port,
      running: summary.running,
    );
  }

  /// 创建一个新的服务端。
  static Future<String> create({
    required String id,
    required String name,
    required String core,
    required String gameVersion,
    required int memoryMb,
    required int port,
  }) async {
    return await rust.createServer(
      id: id,
      name: name,
      core: core,
      gameVersion: gameVersion,
      memoryMb: memoryMb,
      port: port,
    );
  }

  /// 启动服务端。
  static Future<ServerInfo> start({required String serverId}) async {
    final summary = await rust.startServer(serverId: serverId);
    return ServerInfo.fromRust(summary);
  }

  /// 停止服务端。
  static Future<void> stop({required String serverId}) async {
    await rust.stopServer(serverId: serverId);
  }

  /// 发送控制台命令。
  static Future<String> sendCommand({
    required String serverId,
    required String command,
  }) async {
    return await rust.sendConsoleCommand(
      serverId: serverId,
      command: command,
    );
  }

  /// 获取服务端日志。
  static Future<List<rust.LogLine>> getLogs({
    required String serverId,
    int lines = 200,
  }) async {
    return await rust.getServerLogs(
      serverId: serverId,
      lines: lines,
    );
  }

  /// 获取在线玩家列表。
  static Future<List<String>> getOnlinePlayers({required String serverId}) async {
    return await rust.getOnlinePlayers(serverId: serverId);
  }

  /// 列出服务端的世界文件。
  static Future<List<String>> listWorlds({required String serverId}) async {
    return await rust.listWorlds(serverId: serverId);
  }

  /// 列出服务端已安装的插件/模组。
  static Future<List<String>> listPlugins({required String serverId}) async {
    return await rust.listPlugins(serverId: serverId);
  }
}

/// 服务端列表（T-M3-07…13 FFI 已接）。
final FutureProvider<List<ServerInfo>> serversProvider =
    FutureProvider<List<ServerInfo>>((ref) async {
  try {
    final summaries = await rust.listServers();
    return summaries.map(ServerInfo.fromRust).toList();
  } catch (e) {
    // FFI 初始化失败时返回空列表，不影响 UI 展示占位
    return <ServerInfo>[];
  }
});

/// 检查平台是否支持开服。
final FutureProvider<String> serverCapabilityProvider =
    FutureProvider<String>((ref) async {
  try {
    return await rust.serverCapability();
  } catch (e) {
    return 'unsupported: FFI not initialized';
  }
});

// ============================================================================
/// 定时任务（T-M3-13）。
/// ============================================================================

/// 列出服务端的定时任务。
final FutureProvider<List<rust.ScheduleSummary>> schedulesProvider =
    FutureProvider<List<rust.ScheduleSummary>>((ref) async {
  try {
    return await rust.ScheduleApi.listSchedules('test-server'); // TODO: 动态服务端 ID
  } catch (e) {
    return <rust.ScheduleSummary>[];
  }
});

/// 创建定时任务。
Future<void> createSchedule({
  required String serverId,
  required rust.ScheduleType scheduleType,
  required String cron,
}) async {
  await rust.ScheduleApi.createSchedule(
    serverId: serverId,
    scheduleType: scheduleType,
    cron: cron,
  );
}

/// 删除定时任务。
Future<void> deleteSchedule(String serverId, String scheduleId) async {
  await rust.ScheduleApi.deleteSchedule(serverId, scheduleId);
}

/// 启用/禁用定时任务。
Future<void> setScheduleEnabled(
  String serverId,
  String scheduleId,
  bool enabled,
) async {
  await rust.ScheduleApi.setScheduleEnabled(serverId, scheduleId, enabled);
}
