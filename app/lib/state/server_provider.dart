import 'package:flutter_riverpod/flutter_riverpod.dart';

/// 服务端信息（T-M3-07…13 占位，后续接 FFI）。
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
}

/// 服务端列表（T-M3-07…13 占位，后续接 FFI）。
final FutureProvider<List<ServerInfo>> serversProvider =
    FutureProvider<List<ServerInfo>>((ref) async => []);
