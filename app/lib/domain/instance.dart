import 'loader.dart';

/// 实例模型，对应磁盘上的 `instances/<id>/instance.json`（R-TAP-11 / §6.4）。
///
/// 字段刻意与 Rust 侧 `tapmc_core::Instance` 一一对应：
/// 两侧靠 JSON 通信，字段名漂移是最常见的联调故障源。
class MinecraftInstance {
  const MinecraftInstance({
    required this.id,
    required this.name,
    required this.version,
    required this.directory,
    this.loader = const Loader.vanilla(),
    this.memoryMb = 4096,
    this.javaPath,
    this.jvmArgs = const <String>[],
    this.gameArgs = const <String>[],
    this.createdAt,
    this.lastPlayedAt,
    this.iconPath,
  });

  /// 目录名与 id 必须一致，且只允许 `[a-z0-9-_]`。
  final String id;
  final String name;

  /// Minecraft 版本，如 `1.20.1`。
  final String version;

  /// 实例目录绝对路径（Dart 侧不拼路径，一律由 Rust 提供）。
  final String directory;
  final Loader loader;
  final int memoryMb;
  final String? javaPath;
  final List<String> jvmArgs;
  final List<String> gameArgs;
  final DateTime? createdAt;
  final DateTime? lastPlayedAt;
  final String? iconPath;

  /// `instance.json` 的 schema 版本。新版本必须能读旧版本（§9.6 用户数据兼容）。
  static const int schemaVersion = 1;

  MinecraftInstance copyWith({
    String? name,
    int? memoryMb,
    String? javaPath,
    Loader? loader,
    DateTime? lastPlayedAt,
  }) => MinecraftInstance(
    id: id,
    name: name ?? this.name,
    version: version,
    directory: directory,
    loader: loader ?? this.loader,
    memoryMb: memoryMb ?? this.memoryMb,
    javaPath: javaPath ?? this.javaPath,
    jvmArgs: jvmArgs,
    gameArgs: gameArgs,
    createdAt: createdAt,
    lastPlayedAt: lastPlayedAt ?? this.lastPlayedAt,
    iconPath: iconPath,
  );

  Map<String, dynamic> toJson() => <String, dynamic>{
    'schemaVersion': schemaVersion,
    'id': id,
    'name': name,
    'version': version,
    'loader': loader.toJson(),
    'memoryMb': memoryMb,
    if (javaPath != null) 'javaPath': javaPath,
    if (jvmArgs.isNotEmpty) 'jvmArgs': jvmArgs,
    if (gameArgs.isNotEmpty) 'gameArgs': gameArgs,
    if (createdAt != null) 'createdAt': createdAt!.toIso8601String(),
    if (lastPlayedAt != null) 'lastPlayedAt': lastPlayedAt!.toIso8601String(),
    if (iconPath != null) 'icon': iconPath,
  };

  factory MinecraftInstance.fromJson(
    Map<String, dynamic> json, {
    String directory = '',
  }) => MinecraftInstance(
    id: json['id'] as String,
    name: json['name'] as String? ?? json['id'] as String,
    version: json['version'] as String,
    directory: directory,
    loader: Loader.fromJson(
      (json['loader'] as Map<String, dynamic>?) ?? const <String, dynamic>{},
    ),
    memoryMb: (json['memoryMb'] as num?)?.toInt() ?? 4096,
    javaPath: json['javaPath'] as String?,
    jvmArgs:
        (json['jvmArgs'] as List<dynamic>?)?.cast<String>() ?? const <String>[],
    gameArgs:
        (json['gameArgs'] as List<dynamic>?)?.cast<String>() ??
        const <String>[],
    createdAt: DateTime.tryParse(json['createdAt'] as String? ?? ''),
    lastPlayedAt: DateTime.tryParse(json['lastPlayedAt'] as String? ?? ''),
    iconPath: json['icon'] as String?,
  );

  @override
  bool operator ==(Object other) =>
      other is MinecraftInstance && other.id == id;

  @override
  int get hashCode => id.hashCode;
}
