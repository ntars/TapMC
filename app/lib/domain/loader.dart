/// 加载器种类（R-TAP-09 上游：决定 classpath 与启动参数分支）。
///
/// 为什么用枚举而不是字符串：拼写错误在编译期就被拦下，且 `switch` 能强制穷举。
enum LoaderKind {
  /// 原版。无 installer，直接读 version json。
  vanilla,

  /// Fabric / Quilt 共用同一套 profile json 结构。
  fabric,
  quilt,

  /// Forge 1.13+ 走 `--installClient`；1.12- 走 installer jar 的 GUI 参数。
  forge,

  /// NeoForge 1.20.2 起与 Forge 分道。
  neoforge,
}

extension LoaderKindX on LoaderKind {
  /// 持久化用的 id，与 `instance.json` 的 `loader` 字段一致。
  String get id => name;

  /// UI 展示名。
  String get label => switch (this) {
    LoaderKind.vanilla => '原版',
    LoaderKind.fabric => 'Fabric',
    LoaderKind.quilt => 'Quilt',
    LoaderKind.forge => 'Forge',
    LoaderKind.neoforge => 'NeoForge',
  };

  /// 是否需要跑 installer 才能生成 profile json。
  bool get needsInstaller => this != LoaderKind.vanilla;

  /// 是否用 `mods/` 目录装模组（服务端则是 `plugins/`）。
  bool get usesModsDir => this != LoaderKind.vanilla;

  static LoaderKind parse(String raw) => LoaderKind.values.firstWhere(
    (LoaderKind k) => k.id == raw,
    orElse: () => LoaderKind.vanilla,
  );
}

/// 一个具体的加载器实例：种类 + 版本（如 fabric `0.15.11`，forge `47.2.0`）。
class Loader {
  const Loader({required this.kind, this.version});

  final LoaderKind kind;

  /// 原版为 null；其它为加载器自身版本号。
  final String? version;

  const Loader.vanilla() : kind = LoaderKind.vanilla, version = null;

  Map<String, dynamic> toJson() => <String, dynamic>{
    'kind': kind.id,
    if (version != null) 'version': version,
  };

  factory Loader.fromJson(Map<String, dynamic> json) => Loader(
    kind: LoaderKindX.parse(json['kind'] as String? ?? 'vanilla'),
    version: json['version'] as String?,
  );

  @override
  String toString() => version == null ? kind.label : '${kind.label} $version';
}
