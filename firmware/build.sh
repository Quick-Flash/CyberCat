#!/usr/bin/env bash
# Build CyberCat firmware for each board with pinned core and libraries.
# min_spiffs: Wi-Fi plus Bluetooth needs a 1.9 MB app slot; NVS stays where it was.
# Usage: firmware/build.sh [outdir]   (needs arduino-cli on PATH)
set -euo pipefail
cd "$(dirname "$0")"
out="${1:-$PWD/../build/firmware}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"

arduino-cli core install esp32:esp32@2.0.14
arduino-cli lib install ArduinoJson@7.4.3 LovyanGFX@1.3.1 WiFiManager@2.0.17 NimBLE-Arduino@1.4.3

for board in 1 2 3; do
    arduino-cli compile --fqbn esp32:esp32:esp32:PartitionScheme=min_spiffs --build-path "$out/board$board" \
        --build-property "compiler.cpp.extra_flags=-DCYBERCAT_BOARD=$board -DCYBERCAT_LOCAL_STATUS=1" \
        CyberCat
    cp "$out/board$board/CyberCat.ino.bin" "$out/cybercat-board$board.bin"
done
