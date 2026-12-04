// This file is manually written to match the Rust FFI exports in `app/rust/src/api/remote.rs`.
// When FRB codegen is fixed, regenerate this file and delete the manual version.

import '../frb_generated.dart';
// ignore_for_file: invalid_use_of_internal_member, unused_import

/// 初始化遥控服务器（T-M6-02）。返回服务器句柄 ID。
Future<String> remoteInitServer(String bindAddr, int pairingExpirySecs) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteInitServer 后取消注释
  // return RustLib.instance.api.crateApiRemoteInitServer(
  //   bindAddr: bindAddr,
  //   pairingExpirySecs: pairingExpirySecs,
  // );
  throw UnimplementedError('FRB codegen not yet run for remote module');
}

/// 生成配对码（T-M6-03）。
Future<String> remoteGeneratePairCode(String serverHandle) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteGeneratePairCode 后取消注释
  // return RustLib.instance.api.crateApiRemoteGeneratePairCode(
  //   serverHandle: serverHandle,
  // );
  throw UnimplementedError('FRB codegen not yet run for remote module');
}

/// 验证配对码格式（T-M6-03）。
Future<bool> remoteValidatePairCode(String code) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteValidatePairCode 后取消注释
  // return RustLib.instance.api.crateApiRemoteValidatePairCode(code: code);
  throw UnimplementedError('FRB codegen not yet run for remote module');
}

/// 列出所有已配对的会话密钥（T-M6-04）。
Future<List<String>> remoteListSessions(String serverHandle) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteListSessions 后取消注释
  // return RustLib.instance.api.crateApiRemoteListSessions(serverHandle: serverHandle);
  throw UnimplementedError('FRB codegen not yet run for remote module');
}

/// 登出指定会话（T-M6-05）。
Future<void> remoteLogout(String serverHandle, String sessionKey) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteLogout 后取消注释
  // return RustLib.instance.api.crateApiRemoteLogout(
  //   serverHandle: serverHandle,
  //   sessionKey: sessionKey,
  // );
  throw UnimplementedError('FRB codegen not yet run for remote module');
}

/// 清理过期的配对会话（T-M6-03）。
Future<void> remoteCleanup(String serverHandle) async {
  // TODO: 当 FRB codegen 生成 crateApiRemoteCleanup 后取消注释
  // return RustLib.instance.api.crateApiRemoteCleanup(serverHandle: serverHandle);
  throw UnimplementedError('FRB codegen not yet run for remote module');
}
