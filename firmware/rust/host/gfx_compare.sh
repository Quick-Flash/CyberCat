#!/usr/bin/env bash
# Compares src/gfx.rs with LovyanGFX over random primitive scripts. Usage: host/gfx_compare.sh [runs]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ref="$here/../../../build/hostref/release/gfx_ref"
sim="$here/../target/host/x86_64-unknown-linux-gnu/release/cybercat-host"
(cd "$here/sim" && cargo +stable build --release -q)
work="$(mktemp -d)"
failed=0
for seed in $(seq 1 "${1:-50}"); do
    python3 "$here/gfx_battery.py" "$seed" 60 > "$work/s"
    "$ref" "$work/s" "$work/a.ppm" > "$work/a.txt"
    "$sim" gfx "$work/s" "$work/b.ppm" > "$work/b.txt"
    if ! cmp -s "$work/a.ppm" "$work/b.ppm" || ! cmp -s "$work/a.txt" "$work/b.txt"; then
        echo "seed $seed differs"; failed=1
        cp "$work/s" "$work/a.ppm" "$work/b.ppm" "$work/a.txt" "$work/b.txt" "${KEEP:-/dev/null}" 2>/dev/null || true
    fi
done
rm -rf "$work"
[ $failed = 0 ] && echo "gfx matches LovyanGFX"
exit $failed
