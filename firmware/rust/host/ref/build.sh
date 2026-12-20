#!/usr/bin/env bash
# Builds the host reference of the Arduino UI: legacy fixtures drawn by LovyanGFX into a sprite.
# Usage: host/ref/build.sh [test]   (needs LovyanGFX 1.3.1 in build/hostref/LovyanGFX-1.3.1;
# fetch it with: git clone --depth 1 -b 1.3.1 https://github.com/lovyan03/LovyanGFX)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
lgfx="${LOVYANGFX:-$root/build/hostref/LovyanGFX-1.3.1}/src"
out="$root/build/hostref/${1:-release}"
mkdir -p "$out/src" "$out/obj"
cp "$here"/legacy/{pet,ui,art}.cpp "$here"/legacy/*.h "$out/src/"
cp "$here/host_display.h" "$out/src/display.h"
flags=(-O1 -g -std=gnu++17 -w -DLGFX_LINUX_FB -I"$here" -I"$lgfx")
[ "${1:-}" = test ] && flags+=(-DCYBERCAT_TEST_BUILD=1)
objects=()
for source in "$lgfx"/lgfx/v1/*.cpp "$lgfx"/lgfx/utility/*.c "$lgfx"/lgfx/Fonts/efont/*.c "$lgfx"/lgfx/Fonts/IPA/*.c; do
    object="$out/obj/$(basename "$source").o"
    compiler=g++
    [ "${source##*.}" = c ] && compiler="gcc -O1 -w -I$lgfx" || compiler="g++ ${flags[*]}"
    [ "$object" -nt "$source" ] || $compiler -c "$source" -o "$object"
    objects+=("$object")
done
for source in "$out"/src/{pet,ui,art}.cpp "$here/ref.cpp"; do
    object="$out/obj/$(basename "$source" .cpp).o"
    g++ "${flags[@]}" -I"$out/src" -include "$out/src/config.h" -c "$source" -o "$object"
    objects+=("$object")
done
lgfx_objects=("${objects[@]:0:${#objects[@]}-4}")
g++ "${objects[@]}" -o "$out/ref"
g++ "${flags[@]}" -I"$out/src" -include "$out/src/config.h" "$here/gfx_ref.cpp" "$out/obj/art.o" "${lgfx_objects[@]}" -o "$out/gfx_ref"
echo "$out/ref"
