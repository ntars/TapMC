#!/bin/bash
# 在 Xcode 构建期间把 Rust 的 tapmc_ffi 编成 .framework 塞进 App Bundle。
#
# 为什么需要它：Flutter 只打包 Dart 侧产物，Rust cdylib 不在它的知识范围内。
# flutter_rust_bridge 的 Dart 侧用 dlopen 找 `tapmc_ffi.framework/tapmc_ffi`，
# 找不到就抛 "Failed to load dynamic library"，UI 能画出来但每个 FFI 调用都炸。
#
# 由 Runner target 的 "Build Rust FFI" 脚本阶段调用；也可手动跑：
#   bash app/macos/build_rust_ffi.sh --out <某个 .app/Contents/Frameworks>
set -euo pipefail

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

# 允许手动指定输出目录；Xcode 里则用 $BUILT_PRODUCTS_DIR + $FRAMEWORKS_FOLDER_PATH。
OUT_DIR=""
while [ $# -gt 0 ]; do
  case "$1" in
    --out) OUT_DIR="$2"; shift 2 ;;
    *) echo "未知参数: $1" >&2; exit 2 ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

if [ -z "$OUT_DIR" ]; then
  if [ -z "${BUILT_PRODUCTS_DIR:-}" ] || [ -z "${FRAMEWORKS_FOLDER_PATH:-}" ]; then
    echo "既没有 --out，也不在 Xcode 构建环境里（缺 BUILT_PRODUCTS_DIR/FRAMEWORKS_FOLDER_PATH）" >&2
    exit 2
  fi
  OUT_DIR="$BUILT_PRODUCTS_DIR/$FRAMEWORKS_FOLDER_PATH"
fi

# Debug 构建设置下要 debug profile，否则 release 的应用里塞的是未优化的库，
# 启动慢且在断点里看不出符号。
PROFILE="release"
[ "${CONFIGURATION:-Release}" = "Debug" ] && PROFILE="debug"

# ARCHS 可能同时含两种架构（通用二进制）；逐个编再 lipo 合。
case "${ARCHS:-$(uname -m)}" in
  *arm64*x86_64*|*x86_64*arm64*) TARGETS=("aarch64-apple-darwin" "x86_64-apple-darwin") ;;
  *arm64*) TARGETS=("aarch64-apple-darwin") ;;
  *) TARGETS=("x86_64-apple-darwin") ;;
esac

SLICES=()
for t in "${TARGETS[@]}"; do
  echo "==> cargo build -p tapmc_ffi --profile $PROFILE --target $t"
  cargo build --manifest-path "$REPO_ROOT/Cargo.toml" -p tapmc_ffi --profile "$PROFILE" --target "$t"
  SLICES+=("$REPO_ROOT/target/$t/$PROFILE/libtapmc_ffi.dylib")
done

FW="$OUT_DIR/tapmc_ffi.framework"
rm -rf "$FW"
mkdir -p "$FW/Versions/A/Resources"

if [ ${#SLICES[@]} -eq 1 ]; then
  cp "${SLICES[0]}" "$FW/Versions/A/tapmc_ffi"
else
  lipo -create "${SLICES[@]}" -output "$FW/Versions/A/tapmc_ffi"
fi
chmod +x "$FW/Versions/A/tapmc_ffi"

# 装一个稳定的 install name，否则 dlopen 找到文件也会因为 id 不匹配而报错。
install_name_tool -id "@rpath/tapmc_ffi.framework/Versions/A/tapmc_ffi" "$FW/Versions/A/tapmc_ffi"

cat > "$FW/Versions/A/Resources/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>tapmc_ffi</string>
  <key>CFBundleIdentifier</key><string>cn.ntars.tapmc.ffi</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>tapmc_ffi</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>CFBundleVersion</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>10.15</string>
</dict>
</plist>
PLIST

ln -sfn A "$FW/Versions/Current"
ln -sfn Versions/Current/tapmc_ffi "$FW/tapmc_ffi"
ln -sfn Versions/Current/Resources "$FW/Resources"

# 嵌套代码必须自己签，否则 Xcode 给 App 签名时会报 "code object is not signed at all"。
IDENTITY="${EXPANDED_CODE_SIGN_IDENTITY:--}"
[ -z "$IDENTITY" ] && IDENTITY="-"
codesign --force --sign "$IDENTITY" --timestamp=none "$FW" >/dev/null 2>&1 || \
  codesign --force --sign - "$FW"

echo "==> tapmc_ffi.framework → $FW"
