import 'package:flutter_riverpod/flutter_riverpod.dart';

/// AI 能力的逐项授权开关（R-TAP-06：默认全关，逐项开启，随时可撤）。
///
/// 为什么是集合而不是 bool：手册要求“逐项授权”，一个总开关等于没有授权粒度。
enum AiFeature {
  /// 对话陪玩。
  chat,

  /// 只读游戏状态（血量/坐标/物品）。
  gameState,

  /// 建议合成/配方。
  recipeHelp,

  /// 联网检索（会出网，默认关）。
  webLookup,
}

class Settings {
  const Settings({
    this.themeMode = 'dark',
    this.maxConcurrent = 8,
    this.defaultMemoryMb = 4096,
    this.aiEnabled = false,
    this.aiFeatures = const <AiFeature>{},
    this.autoUpdateMods = false,
  });

  /// `dark` / `light` / `system`。
  final String themeMode;

  /// 下载并发：默认 8，范围 1–32（R-TAP-12，§15 实测 8 是甜点）。
  final int maxConcurrent;
  final int defaultMemoryMb;

  /// AI 总闸。false 时任何 AI 请求都不发出。
  final bool aiEnabled;

  /// 已授权的具体能力。
  final Set<AiFeature> aiFeatures;

  final bool autoUpdateMods;

  /// 发起 AI 请求前的唯一判定点：总闸 + 该项被授权。
  bool canUse(AiFeature f) => aiEnabled && aiFeatures.contains(f);

  Settings copyWith({
    String? themeMode,
    int? maxConcurrent,
    int? defaultMemoryMb,
    bool? aiEnabled,
    Set<AiFeature>? aiFeatures,
    bool? autoUpdateMods,
  }) => Settings(
    themeMode: themeMode ?? this.themeMode,
    maxConcurrent: maxConcurrent ?? this.maxConcurrent,
    defaultMemoryMb: defaultMemoryMb ?? this.defaultMemoryMb,
    aiEnabled: aiEnabled ?? this.aiEnabled,
    aiFeatures: aiFeatures ?? this.aiFeatures,
    autoUpdateMods: autoUpdateMods ?? this.autoUpdateMods,
  );
}

final NotifierProvider<SettingsNotifier, Settings> settingsProvider =
    NotifierProvider<SettingsNotifier, Settings>(SettingsNotifier.new);

class SettingsNotifier extends Notifier<Settings> {
  @override
  Settings build() => const Settings();

  void setMaxConcurrent(int value) {
    // 夹在 1–32：超出范围不是报错而是夹紧，避免 UI 输入把下载器打死。
    state = state.copyWith(maxConcurrent: value.clamp(1, 32));
  }

  void setDefaultMemoryMb(int value) {
    // §15：>8GB 后 GC 停顿反而变长，上限压到 8192。
    state = state.copyWith(defaultMemoryMb: value.clamp(1024, 8192));
  }

  void setAiEnabled(bool value) {
    state = value
        ? state.copyWith(aiEnabled: true)
        : state.copyWith(aiEnabled: false, aiFeatures: const <AiFeature>{});
  }

  void toggleFeature(AiFeature f, bool on) {
    final Set<AiFeature> next = <AiFeature>{...state.aiFeatures};
    on ? next.add(f) : next.remove(f);
    state = state.copyWith(aiFeatures: next);
  }

  void setThemeMode(String mode) => state = state.copyWith(themeMode: mode);
}
