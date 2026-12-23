#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
: "${ANDROID_NDK_HOME:=$ANDROID_HOME/ndk/28.2.13676358}"
profile="${1:-debug}"
[[ "$profile" == debug || "$profile" == release ]] || { echo 'Usage: android/package.sh [debug|release] [arm64-v8a|x86_64]' >&2; exit 2; }
android_jar="$ANDROID_HOME/platforms/android-35/android.jar"
build_tools="$ANDROID_HOME/build-tools/35.0.0"
ndk_tools="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
abi="${2:-arm64-v8a}"
case "$abi" in
    arm64-v8a) triple=aarch64-linux-android; apk=cybercat-companion.apk;;
    x86_64) triple=x86_64-linux-android; apk=cybercat-emulator.apk;;
    *) echo "Unsupported Android ABI: $abi" >&2; exit 2;;
esac
triple_env="${triple//-/_}"
triple_upper="${triple_env^^}"
clang="$ndk_tools/${triple}26-clang"
for tool in "$android_jar" "$build_tools/aapt" "$build_tools/zipalign" "$build_tools/apksigner" "$clang"; do
    [[ -f "$tool" ]] || { echo "Missing Android tool: $tool" >&2; exit 1; }
done
export "CARGO_TARGET_${triple_upper}_LINKER=$clang"
export "CC_${triple_env}=$clang"
export "AR_${triple_env}=$ndk_tools/llvm-ar"
rustflags="CARGO_TARGET_${triple_upper}_RUSTFLAGS"
export "$rustflags=${!rustflags:-} -C link-arg=-Wl,-z,max-page-size=16384"
args=()
[[ "$profile" == release ]] && args+=(--release)
cargo build --locked --lib --target "$triple" "${args[@]}"
target_dir="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/lib/$abi" "$work/dex"
zgui_dex="$(cargo metadata --format-version 1 | python3 -c 'import json,os,sys; m=json.load(sys.stdin); print(next(os.path.join(os.path.dirname(p["manifest_path"]), "android", "zgui.dex") for p in m["packages"] if p["name"] == "zgui-platform-winit"))')"
mkdir -p "$work/java"
"$build_tools/aapt" package -f -m -J "$work" -M android/AndroidManifest.xml -S android/res -I "$android_jar"
javac --release 11 -cp "$android_jar" -sourcepath "$(dirname "$zgui_dex")" -d "$work/java" android/src/*.java "$work/dev/cybercat/companion/R.java"
jar cf "$work/scanner.jar" -C "$work/java" dev/cybercat
"$build_tools/d8" --lib "$android_jar" --min-api 26 --output "$work/dex" "$zgui_dex" "$work/scanner.jar"
cp "$target_dir/$triple/$profile/libcybercat_companion.so" "$work/lib/$abi/"
"$ndk_tools/llvm-strip" "$work/lib/$abi/libcybercat_companion.so"
# Same version scheme as CI, so local and GitHub builds install over each other.
code="${CYBERCAT_VERSION_CODE:-$((1000 + $(git rev-list --count HEAD)))}"
sed -e "s/android:versionCode=\"[0-9]*\"/android:versionCode=\"$code\"/" \
    -e "s/android:versionName=\"[^\"]*\"/android:versionName=\"${CYBERCAT_VERSION_NAME:-1.0.0}\"/" \
    android/AndroidManifest.xml > "$work/AndroidManifest.xml"
"$build_tools/aapt" package -f -M "$work/AndroidManifest.xml" -S android/res -I "$android_jar" -F "$work/cybercat.apk"
python3 - "$work" "$abi" <<'PY'
import pathlib, sys, zipfile
root = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(root / 'cybercat.apk', 'a') as apk:
    apk.write(root / 'dex/classes.dex', 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
    library = f'lib/{sys.argv[2]}/libcybercat_companion.so'
    apk.write(root / library, library, compress_type=zipfile.ZIP_STORED)
PY
mkdir -p build
output="$PWD/build/$apk"
"$build_tools/zipalign" -f -P 16 4 "$work/cybercat.apk" "$output"
# One signing key for every build, as in Roamlog: .private/signing/ (ignored by Git), and the
# same key in CI secrets. Android installs updates only over an APK signed with the same key.
signing="$(cd .. && pwd)/.private/signing"
keystore="${CYBERCAT_KEYSTORE:-$signing/cybercat.keystore}"
if [[ -z "${CYBERCAT_KEYSTORE_PASSWORD:-}" && ! -f "$keystore" ]]; then
    mkdir -p "$signing"
    (umask 077; openssl rand -hex 24 | tr -d '\n' > "$keystore.password")
    keytool -genkeypair -keystore "$keystore" -storepass "$(cat "$keystore.password")" -keypass "$(cat "$keystore.password")" \
        -alias cybercat -keyalg RSA -keysize 4096 -validity 36500 -dname 'CN=CyberCat' >/dev/null 2>&1
    chmod 600 "$keystore"
fi
password="${CYBERCAT_KEYSTORE_PASSWORD:-$(cat "$keystore.password")}"
"$build_tools/apksigner" sign --ks "$keystore" --ks-pass "pass:$password" "$output"
"$build_tools/apksigner" verify "$output"
echo "$output"
