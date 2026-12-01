import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:tapmc/rust/api/settings.dart';

/// AI 能力六项（手册 §6.10.1）。**对外只有这六个名字**，别再造第二套说法。
///
/// 为什么六项各自独立、而不是一个总开关：六项的后果完全不同——
/// 崩溃分析只读日志，写完整模组会落磁盘并跑 gradle，接管操作会动用户实例。
/// 一个总开关把「读日志」和「改文件」捆在一起授权，等于没有授权粒度。
///
/// 默认全关。开启总闸不自动授权任何一项；关闭总闸会清空全部授权
/// （见 `SettingsNotifier.setAiEnabled`）。
///
/// 枚举名（`name`）就是落盘值：改名字等于把老用户的授权清空，
/// `tapmc-settings` 的 `AI_FEATURES` 必须与这里逐字一致。
enum AiFeature {
  /// 崩溃分析：读日志、匹配本地规则库，未命中时才问模型。
  crashAnalysis,

  /// 写数据包：生成 `datapack/` 下的 JSON 并落盘。
  writeDatapack,

  /// 写脚本：生成 KubeJS / CraftTweaker 脚本并落盘。
  writeScript,

  /// 写完整模组：生成完整模组工程并执行 `gradle build`。
  writeFullMod,

  /// 接管操作：下载模组 / 改设置 / 启动游戏 / 起服务端 / 执行命令，逐动作授权。
  takeover,

  /// 陪玩：`azalea` 协议机器人连服务器，按行为白名单行动。
  companion,
}

/// 六项的静态元信息。UI 只从这里取文案，别在页面里写 switch。
extension AiFeatureMeta on AiFeature {
  /// 展示名——与手册、README、CLI `--help` 必须完全一致。
  String get label => switch (this) {
    AiFeature.crashAnalysis => '崩溃分析',
    AiFeature.writeDatapack => '写数据包',
    AiFeature.writeScript => '写脚本',
    AiFeature.writeFullMod => '写完整模组',
    AiFeature.takeover => '接管操作',
    AiFeature.companion => '陪玩',
  };

  /// 一句话说明「它到底会动什么」。授权弹窗直接显示这句。
  String get detail => switch (this) {
    AiFeature.crashAnalysis => '读日志并在本机匹配规则；未命中时才把脱敏片段发给模型',
    AiFeature.writeDatapack => '在实例的 datapack/ 下生成 JSON，不改动已有文件',
    AiFeature.writeScript => '在实例的 kubejs/ 或 scripts/ 下生成脚本文件',
    AiFeature.writeFullMod => '生成完整模组工程并执行 gradle build（需要 JDK）',
    AiFeature.takeover => '下载模组 / 改设置 / 启动游戏 / 起服务端 / 执行命令，逐动作确认',
    AiFeature.companion => '协议机器人登录服务器并按白名单行动，不接管你的客户端',
  };

  /// 是否写磁盘。写磁盘的三项必须在授权弹窗里单独标出来。
  bool get writesDisk =>
      this == AiFeature.writeDatapack ||
      this == AiFeature.writeScript ||
      this == AiFeature.writeFullMod;

  /// 是否需要逐动作二次确认（只有接管操作是）。
  bool get needsPerActionConfirm => this == AiFeature.takeover;
}

/// 下载源白名单（与 `tapmc-settings::DOWNLOAD_MIRRORS` 一致）。
const List<String> kDownloadMirrors = <String>['official', 'bmclapi'];

/// 下载源展示名。
String downloadMirrorLabel(String id) => switch (id) {
  'bmclapi' => 'BMCLAPI 镜像',
  _ => 'Mojang 官方',
};

/// 全局设置的内存快照。
///
/// 与 `tapmc-settings` 的 `Settings` 一一对应；`fromData` / `toData` 是唯一的
/// 序列化边界——页面里别手拼 `SettingsData`。
class Settings {
  const Settings({
    this.schema = 1,
    this.rootOverride,
    this.javaPath,
    this.javaMajor = 0,
    this.themeMode = 'dark',
    this.maxConcurrent = 8,
    this.defaultMemoryMb = 4096,
    this.autoMemory = true,
    this.downloadMirror = 'official',
    this.keepCache = true,
    this.aiEnabled = false,
    this.aiFeatures = const <AiFeature>{},
    this.autoUpdateMods = false,
    this.pipEnabled = false,
    this.tabsEnabled = true,
    this.accountId,
  });

  /// 从 FFI 结构体还原。未知的 AI 能力名直接丢掉（新版本写的项老版本读不懂）。
  factory Settings.fromData(SettingsData data) => Settings(
    schema: data.schema,
    rootOverride: data.rootOverride,
    javaPath: data.javaPath,
    javaMajor: data.javaMajor,
    themeMode: data.themeMode,
    maxConcurrent: data.maxConcurrent,
    defaultMemoryMb: data.defaultMemoryMb,
    autoMemory: data.autoMemory,
    downloadMirror: data.downloadMirror,
    keepCache: data.keepCache,
    aiEnabled: data.aiEnabled,
    aiFeatures: data.aiFeatures
        .map(_featureByName)
        .whereType<AiFeature>()
        .toSet(),
    autoUpdateMods: data.autoUpdateMods,
    pipEnabled: data.pipEnabled,
    tabsEnabled: data.tabsEnabled,
    accountId: data.accountId,
  );

  /// 设置文件版本，只读。
  final int schema;

  /// 根目录覆盖；`null` = 用平台默认目录。
  final String? rootOverride;

  /// 手动指定的 Java 路径；`null` = 自动挑。
  final String? javaPath;

  /// 强制 Java 大版本；`0` = 自动。
  final int javaMajor;

  /// `dark` / `light` / `system`。
  final String themeMode;

  /// 下载并发：默认 8，范围 1–32（R-TAP-12，§15 实测 8 是甜点）。
  final int maxConcurrent;

  /// 新建实例的默认内存（MB）。
  final int defaultMemoryMb;

  /// 新建实例是否自动推算内存。
  final bool autoMemory;

  /// 下载源：`official` / `bmclapi`。
  final String downloadMirror;

  /// 装完保留 `cache/`（重装不用再下一次）。
  final bool keepCache;

  /// AI 总闸。false 时任何 AI 请求都不发出（R-TAP-06）。
  final bool aiEnabled;

  /// 已授权的具体能力。总闸关时恒为空集。
  final Set<AiFeature> aiFeatures;

  final bool autoUpdateMods;

  /// 画中画总开关（仅桌面三端，手册 §2.9）。
  final bool pipEnabled;

  /// 多标签页（桌面三端默认开；移动端不适用）。
  final bool tabsEnabled;

  /// 当前账户 id；`null` = 未登录。
  final String? accountId;

  /// 发起 AI 请求前的唯一判定点：总闸 + 该项被授权。
  ///
  /// 这条注释要留着：曾经出过「先调模型、再把结果丢掉」的实现，
  /// 日志里能看到请求，门禁形同虚设。判定必须收在这一个方法里。
  bool canUse(AiFeature f) => aiEnabled && aiFeatures.contains(f);

  /// 写给 FFI。
  SettingsData toData() => SettingsData(
    schema: schema,
    rootOverride: rootOverride,
    javaPath: javaPath,
    javaMajor: javaMajor,
    defaultMemoryMb: defaultMemoryMb,
    autoMemory: autoMemory,
    maxConcurrent: maxConcurrent,
    downloadMirror: downloadMirror,
    keepCache: keepCache,
    themeMode: themeMode,
    pipEnabled: pipEnabled,
    tabsEnabled: tabsEnabled,
    autoUpdateMods: autoUpdateMods,
    accountId: accountId,
    aiEnabled: aiEnabled,
    aiFeatures: aiFeatures.map((AiFeature f) => f.name).toList(),
  );

  /// 三个可空字段（根目录 / Java 路径 / 账户）用 `clear*` 布尔区分「不改」与
  /// 「清空」——Dart 的可选参数分不出这两种情况，而清空是真实操作
  /// （把根目录改回默认、把账户退出登录）。
  Settings copyWith({
    String? themeMode,
    int? maxConcurrent,
    int? defaultMemoryMb,
    bool? autoMemory,
    bool? aiEnabled,
    Set<AiFeature>? aiFeatures,
    bool? autoUpdateMods,
    bool? pipEnabled,
    bool? tabsEnabled,
    String? downloadMirror,
    bool? keepCache,
    String? rootOverride,
    bool clearRootOverride = false,
    String? javaPath,
    bool clearJavaPath = false,
    int? javaMajor,
    String? accountId,
    bool clearAccountId = false,
  }) => Settings(
    schema: schema,
    rootOverride: clearRootOverride
        ? null
        : (rootOverride ?? this.rootOverride),
    javaPath: clearJavaPath ? null : (javaPath ?? this.javaPath),
    javaMajor: javaMajor ?? this.javaMajor,
    themeMode: themeMode ?? this.themeMode,
    maxConcurrent: maxConcurrent ?? this.maxConcurrent,
    defaultMemoryMb: defaultMemoryMb ?? this.defaultMemoryMb,
    autoMemory: autoMemory ?? this.autoMemory,
    downloadMirror: downloadMirror ?? this.downloadMirror,
    keepCache: keepCache ?? this.keepCache,
    aiEnabled: aiEnabled ?? this.aiEnabled,
    aiFeatures: aiFeatures ?? this.aiFeatures,
    autoUpdateMods: autoUpdateMods ?? this.autoUpdateMods,
    pipEnabled: pipEnabled ?? this.pipEnabled,
    tabsEnabled: tabsEnabled ?? this.tabsEnabled,
    accountId: clearAccountId ? null : (accountId ?? this.accountId),
  );

  /// 值相等。`_update` 靠它跳过「改成同一个值」——否则拖滑块把值拖回原位
  /// 也会触发一次写盘，而写盘在 UI 线程上是同步可见的开销。
  @override
  bool operator ==(Object other) =>
      other is Settings &&
      other.schema == schema &&
      other.rootOverride == rootOverride &&
      other.javaPath == javaPath &&
      other.javaMajor == javaMajor &&
      other.themeMode == themeMode &&
      other.maxConcurrent == maxConcurrent &&
      other.defaultMemoryMb == defaultMemoryMb &&
      other.autoMemory == autoMemory &&
      other.downloadMirror == downloadMirror &&
      other.keepCache == keepCache &&
      other.aiEnabled == aiEnabled &&
      setEquals(other.aiFeatures, aiFeatures) &&
      other.autoUpdateMods == autoUpdateMods &&
      other.pipEnabled == pipEnabled &&
      other.tabsEnabled == tabsEnabled &&
      other.accountId == accountId;

  @override
  int get hashCode => Object.hash(
    schema,
    rootOverride,
    javaPath,
    javaMajor,
    themeMode,
    maxConcurrent,
    defaultMemoryMb,
    autoMemory,
    downloadMirror,
    keepCache,
    aiEnabled,
    Object.hashAllUnordered(aiFeatures),
    autoUpdateMods,
    pipEnabled,
    tabsEnabled,
    accountId,
  );
}

AiFeature? _featureByName(String name) {
  for (final AiFeature f in AiFeature.values) {
    if (f.name == name) {
      return f;
    }
  }
  return null;
}

/// 设置文件路径（设置页底部「存在哪」那一行）。
final FutureProvider<String> settingsFilePathProvider = FutureProvider<String>(
  (Ref ref) => settingsPath(),
);

/// 实际生效的根目录（考虑 `root_override` 之后）。改根目录后要 invalidate 它。
final FutureProvider<String> settingsEffectiveRootPathProvider =
    FutureProvider<String>((Ref ref) => settingsEffectiveRoot());

final NotifierProvider<SettingsNotifier, Settings> settingsProvider =
    NotifierProvider<SettingsNotifier, Settings>(SettingsNotifier.new);

/// 设置的唯一写入口：改内存 → 立刻落盘。
///
/// 为什么每次改动都写盘而不是「退出时保存」：桌面端用户会直接关窗口，
/// 关窗口这件事在 Flutter 侧不一定等得到回调；而 `settings.json` 只有几百字节，
/// 一次原子写花不了 1ms。**改了就存**是这里唯一可靠的策略。
///
/// 并发调用会被合并：写盘期间再改，只记一个「脏」标记，写完再补一次。
/// 拖滑块会连着触发几十次 setter，不合并的话 FFI 线程会被小文件写淹没。
class SettingsNotifier extends Notifier<Settings> {
  SettingsNotifier([this._initial = const Settings()]);

  final Settings _initial;

  bool _saving = false;
  bool _dirty = false;
  Object? _lastError;

  /// 最近一次写盘失败的原因；UI 上用来提示「改了但没存下来」。
  Object? get lastError => _lastError;

  /// 写盘成功后由 Rust 返回的绝对路径。
  String? lastSavedPath;

  @override
  Settings build() => _initial;

  /// 从磁盘重新读一遍（设置页「重新加载」用）。
  Future<void> reload() async {
    try {
      state = Settings.fromData(await settingsLoad());
      _lastError = null;
    } catch (error) {
      // Web 端没有 FFI，读不到是正常的；保留当前内存值。
      _lastError = error;
      debugPrint('读取设置失败：$error');
    }
  }

  /// 恢复默认值并落盘。
  Future<void> resetToDefaults() async {
    try {
      state = Settings.fromData(await settingsReset());
      _lastError = null;
    } catch (error) {
      state = const Settings();
      _lastError = error;
      debugPrint('恢复默认设置失败：$error');
    }
  }

  /// 等「当前这次写盘 + 排队中的补写」都完成（测试与「退出前」用）。
  ///
  /// 不直接 `return _persist()`：写盘正在进行时 `_persist` 只记一个脏标记就返回，
  /// 调用方会以为已经存好了。这里按 5ms 粒度等到两样都清干净为止，
  /// 上限 100 次（500ms）——设置文件写入不该超过这个数量级。
  Future<void> flush() async {
    for (int i = 0; i < 100 && (_saving || _dirty); i++) {
      await Future<void>.delayed(const Duration(milliseconds: 5));
    }
  }

  void _update(Settings next) {
    if (next == state) {
      return;
    }
    state = next;
    unawaited(_persist());
  }

  Future<void> _persist() async {
    if (_saving) {
      _dirty = true;
      return;
    }
    _saving = true;
    try {
      lastSavedPath = await settingsSave(data: state.toData());
      _lastError = null;
    } catch (error) {
      _lastError = error;
      // 不把错误抛给调用方：写失败不该让按钮看起来没响应。
      debugPrint('保存设置失败：$error');
    } finally {
      _saving = false;
      if (_dirty) {
        _dirty = false;
        unawaited(_persist());
      }
    }
  }

  void setMaxConcurrent(int value) {
    // 夹在 1–32：超出范围不是报错而是夹紧，避免 UI 输入把下载器打死。
    _update(state.copyWith(maxConcurrent: value.clamp(1, 32)));
  }

  void setDefaultMemoryMb(int value) {
    // §15：>8GB 后 GC 停顿反而变长，滑块上限压到 8192，
    // 但落盘区间按实例编辑的 512–65536 留足（手改文件的人不该被这里夹死）。
    _update(state.copyWith(defaultMemoryMb: value.clamp(512, 65536)));
  }

  void setAutoMemory(bool value) => _update(state.copyWith(autoMemory: value));

  /// 关总闸 = 撤销全部单项授权。
  ///
  /// 这条不能省：如果只关总闸而留着授权项，下次一开总闸就等于「全部默许」，
  /// 用户以为自己关过，实际上从来没关干净。
  void setAiEnabled(bool value) => _update(
    value
        ? state.copyWith(aiEnabled: true)
        : state.copyWith(aiEnabled: false, aiFeatures: const <AiFeature>{}),
  );

  void toggleFeature(AiFeature f, bool on) {
    final Set<AiFeature> next = <AiFeature>{...state.aiFeatures};
    on ? next.add(f) : next.remove(f);
    _update(state.copyWith(aiFeatures: next));
  }

  /// 一键撤销全部授权（安全页那个按钮）。
  void revokeAllFeatures() =>
      _update(state.copyWith(aiFeatures: const <AiFeature>{}));

  void setThemeMode(String mode) => _update(state.copyWith(themeMode: mode));

  void setPipEnabled(bool value) => _update(state.copyWith(pipEnabled: value));

  void setTabsEnabled(bool value) =>
      _update(state.copyWith(tabsEnabled: value));

  void setDownloadMirror(String mirror) => _update(
    state.copyWith(
      downloadMirror: kDownloadMirrors.contains(mirror) ? mirror : 'official',
    ),
  );

  void setKeepCache(bool value) => _update(state.copyWith(keepCache: value));

  void setAutoUpdateMods(bool value) =>
      _update(state.copyWith(autoUpdateMods: value));

  /// 设置根目录覆盖。空串等价于「用默认目录」。
  void setRootOverride(String? path) {
    final String trimmed = (path ?? '').trim();
    _update(
      trimmed.isEmpty
          ? state.copyWith(clearRootOverride: true)
          : state.copyWith(rootOverride: trimmed),
    );
  }

  /// 设置手工 Java 路径。空串等价于「自动挑」。
  void setJavaPath(String? path) {
    final String trimmed = (path ?? '').trim();
    _update(
      trimmed.isEmpty
          ? state.copyWith(clearJavaPath: true)
          : state.copyWith(javaPath: trimmed),
    );
  }

  /// 强制 Java 大版本；`0` = 自动。
  void setJavaMajor(int major) =>
      _update(state.copyWith(javaMajor: major < 0 ? 0 : major));

  /// 当前账户（T-M3-06 会写它）。传 `null` = 退出登录。
  void setAccountId(String? id) {
    final String trimmed = (id ?? '').trim();
    _update(
      trimmed.isEmpty
          ? state.copyWith(clearAccountId: true)
          : state.copyWith(accountId: trimmed),
    );
  }
}
