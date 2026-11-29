/// 账户种类。离线账户只用于本地/自建服，不联网校验。
enum AccountKind { offline, microsoft, authlib }

extension AccountKindX on AccountKind {
  String get id => name;

  String get label => switch (this) {
    AccountKind.offline => '离线',
    AccountKind.microsoft => '微软',
    AccountKind.authlib => '外置登录',
  };

  /// 只有微软与外置登录会发网络请求，离线账户永远不走网络（R-TAP-06 精神：默认不外联）。
  bool get isOnline => this != AccountKind.offline;
}

/// 账户模型。**token 绝不落日志、绝不进崩溃包**（§6.11 崩溃包不含账户 token）。
class Account {
  const Account({
    required this.id,
    required this.name,
    required this.kind,
    this.uuid,
    this.expiresAt,
  });

  final String id;
  final String name;
  final AccountKind kind;

  /// 32 位无连字符 UUID；离线账户由 `OfflinePlayer:<name>` 派生。
  final String? uuid;
  final DateTime? expiresAt;

  bool get hasExpired =>
      expiresAt != null && expiresAt!.isBefore(DateTime.now());

  /// 到期前 5 分钟即视为需要刷新，避免“点启动才失败”。
  bool get needsRefresh =>
      expiresAt != null &&
      expiresAt!.isBefore(DateTime.now().add(const Duration(minutes: 5)));

  Account copyWith({String? name, String? uuid, DateTime? expiresAt}) =>
      Account(
        id: id,
        name: name ?? this.name,
        kind: kind,
        uuid: uuid ?? this.uuid,
        expiresAt: expiresAt ?? this.expiresAt,
      );

  /// 展示用：`Steve（微软）`。
  String get displayName => '$name（${kind.label}）';
}
