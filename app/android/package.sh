#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
: "${ANDROID_NDK_HOME:=$ANDROID_HOME/ndk/28.2.13676358}"
profile="${1:-debug}"
[[ "$profile" == debug || "$profile" == release ]] || { echo 'Usage: android/package.sh [debug|release]' >&2; exit 2; }
android_jar="$ANDROID_HOME/platforms/android-35/android.jar"
build_tools="$ANDROID_HOME/build-tools/35.0.0"
ndk_tools="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
triple=aarch64-linux-android
clang="$ndk_tools/${triple}26-clang"
for tool in "$android_jar" "$build_tools/aapt" "$build_tools/zipalign" "$build_tools/apksigner" "$clang"; do
    [[ -f "$tool" ]] || { echo "Missing Android tool: $tool" >&2; exit 1; }
done
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$clang"
export CC_aarch64_linux_android="$clang"
export AR_aarch64_linux_android="$ndk_tools/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
args=()
[[ "$profile" == release ]] && args+=(--release)
cargo build --locked --lib --target "$triple" "${args[@]}"
target_dir="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/lib/arm64-v8a" "$work/dex"
zgui_dex="$(cargo metadata --format-version 1 | python3 -c 'import json,os,sys; m=json.load(sys.stdin); print(next(os.path.join(os.path.dirname(p["manifest_path"]), "android", "zgui.dex") for p in m["packages"] if p["name"] == "zgui-platform-winit"))')"
mkdir -p "$work/java"
javac --release 11 -cp "$android_jar" -sourcepath "$(dirname "$zgui_dex")" -d "$work/java" android/src/*.java
jar cf "$work/scanner.jar" -C "$work/java" dev/cybercat
"$build_tools/d8" --lib "$android_jar" --min-api 26 --output "$work/dex" "$zgui_dex" "$work/scanner.jar"
cp "$target_dir/$triple/$profile/libcybercat_companion.so" "$work/lib/arm64-v8a/"
"$ndk_tools/llvm-strip" "$work/lib/arm64-v8a/libcybercat_companion.so"
# CI sets the release version; local builds keep the manifest values.
sed -e "s/android:versionCode=\"[0-9]*\"/android:versionCode=\"${CYBERCAT_VERSION_CODE:-1}\"/" \
    -e "s/android:versionName=\"[^\"]*\"/android:versionName=\"${CYBERCAT_VERSION_NAME:-0.1.0}\"/" \
    android/AndroidManifest.xml > "$work/AndroidManifest.xml"
"$build_tools/aapt" package -f -M "$work/AndroidManifest.xml" -I "$android_jar" -F "$work/cybercat.apk"
python3 - "$work" <<'PY'
import pathlib, sys, zipfile
root = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(root / 'cybercat.apk', 'a') as apk:
    apk.write(root / 'dex/classes.dex', 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
    apk.write(root / 'lib/arm64-v8a/libcybercat_companion.so', 'lib/arm64-v8a/libcybercat_companion.so', compress_type=zipfile.ZIP_STORED)
PY
mkdir -p build
output="$PWD/build/cybercat-companion.apk"
"$build_tools/zipalign" -f -P 16 4 "$work/cybercat.apk" "$output"
# Release builds sign with CYBERCAT_KEYSTORE and CYBERCAT_KEYSTORE_PASSWORD; updates need the same key.
keystore="${CYBERCAT_KEYSTORE:-$PWD/build/debug.keystore}"
password="${CYBERCAT_KEYSTORE_PASSWORD:-android}"
if [[ -z "${CYBERCAT_KEYSTORE:-}" && ! -f "$keystore" ]]; then
    (umask 077; keytool -genkeypair -keystore "$keystore" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US' >/dev/null 2>&1)
fi
"$build_tools/apksigner" sign --ks "$keystore" --ks-pass "pass:$password" "$output"
"$build_tools/apksigner" verify "$output"
echo "$output"
