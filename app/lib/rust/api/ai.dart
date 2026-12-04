// This file is manually written to match the Rust FFI exports in `app/rust/src/api/ai.rs`.
// When FRB codegen is fixed, regenerate this file and delete the manual version.

import '../frb_generated.dart';
// ignore_for_file: invalid_use_of_internal_member, unused_import

// ============================================================================
//  AI 门禁与脱敏（T-M5-00 / T-M5-01）
// ============================================================================

/// 脱敏一段文本。返回 (redacted_text, report)。
Future<(String, Map<String, dynamic>)> redactText(String text) async {
  // TODO: 当 FRB codegen 生成 crateApiAiRedactText 后取消注释
  // return RustLib.instance.api.crateApiAiRedactText(text: text);
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 截取日志（三段法）。返回头部 + 尾部拼接的字符串。
Future<String> sliceLog(String log, int headLines, int tailLines) async {
  // TODO: 当 FRB codegen 生成 crateApiAiSliceLog 后取消注释
  // return RustLib.instance.api.crateApiAiSliceLog(
  //   log: log,
  //   headLines: headLines,
  //   tailLines: tailLines,
  // );
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 开启/关闭总闸。
Future<void> aiSetMasterSwitch(bool enabled) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiSetMasterSwitch 后取消注释
  // return RustLib.instance.api.crateApiAiAiSetMasterSwitch(enabled: enabled);
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 查询总闸状态。
Future<bool> aiGetMasterSwitch() async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiGetMasterSwitch 后取消注释
  // return RustLib.instance.api.crateApiAiAiGetMasterSwitch();
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 授权一项能力。
Future<void> aiGrantFeature(String feature) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiGrantFeature 后取消注释
  // return RustLib.instance.api.crateApiAiAiGrantFeature(feature: feature);
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 撤销一项能力。
Future<void> aiRevokeFeature(String feature) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiRevokeFeature 后取消注释
  // return RustLib.instance.api.crateApiAiAiRevokeFeature(feature: feature);
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 撤销全部能力。
Future<void> aiRevokeAll() async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiRevokeAll 后取消注释
  // return RustLib.instance.api.crateApiAiAiRevokeAll();
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 已授权能力列表。
Future<List<String>> aiGrantedFeatures() async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiGrantedFeatures 后取消注释
  // return RustLib.instance.api.crateApiAiAiGrantedFeatures();
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 六项能力全表。
Future<List<String>> aiAllFeatures() async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiAllFeatures 后取消注释
  // return RustLib.instance.api.crateApiAiAiAllFeatures();
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

// ============================================================================
//  AI 后端探测（T-M5-02）
// ============================================================================

/// 探测端点连通性。返回 {reachable, models, roundtrip_ms, message}。
Future<Map<String, dynamic>> aiProbeBackend() async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiProbeBackend 后取消注释
  // return RustLib.instance.api.crateApiAiAiProbeBackend();
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

// ============================================================================
//  AI 工具执行器（T-M5-04）
// ============================================================================

/// 初始化工具执行器。指定实例根目录。
Future<void> aiInitToolExecutor(String instanceRoot) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiInitToolExecutor 后取消注释
  // return RustLib.instance.api.crateApiAiAiInitToolExecutor(
  //   instanceRoot: instanceRoot,
  // );
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

/// 执行一个工具调用。返回 {content} 或 {error}。
Future<Map<String, dynamic>> aiExecuteTool(
    String toolName, String argsJson) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiExecuteTool 后取消注释
  // return RustLib.instance.api.crateApiAiAiExecuteTool(
  //   toolName: toolName,
  //   argsJson: argsJson,
  // );
  throw UnimplementedError('FRB codegen not yet run for ai module');
}

// ============================================================================
//  AI 推理调用（T-M5-03）
// ============================================================================

/// 推理调用。返回系统提示 + 用户消息 + 工具列表的占位结果。
Future<Map<String, dynamic>> aiInfer(
    String system, String user, String? toolsJson) async {
  // TODO: 当 FRB codegen 生成 crateApiAiAiInfer 后取消注释
  // return RustLib.instance.api.crateApiAiAiInfer(
  //   system: system,
  //   user: user,
  //   toolsJson: toolsJson,
  // );
  throw UnimplementedError('FRB codegen not yet run for ai module');
}
