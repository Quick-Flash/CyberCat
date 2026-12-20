#!/usr/bin/env bash
# Runs every host/ui/*.txt script through the Arduino reference and the Rust UI and compares the
# printed state and every screenshot. A script whose first line is "# test" runs the test builds.
# Usage: host/ui_compare.sh [script...]   (KEEP=dir keeps the output of differing scripts)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
hostref="$here/../../../build/hostref"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for build in release test; do
    "$here/ref/build.sh" $([ $build = test ] && echo test) > /dev/null
    (cd "$here/sim" && cargo +stable build --release -q $([ $build = test ] && echo --features test-build))
    cp "$here/../target/host/x86_64-unknown-linux-gnu/release/cybercat-host" "$work/sim-$build"
done
failed=0
scripts=("$@")
[ ${#scripts[@]} = 0 ] && scripts=("$here"/ui/*.txt)
for script in "${scripts[@]}"; do
    name="$(basename "$script" .txt)"
    build=release
    [ "$(head -1 "$script")" = "# test" ] && build=test
    mkdir -p "$work/$name/ref" "$work/$name/rs"
    "$hostref/$build/ref" "$script" "$work/$name/ref" > "$work/$name/ref.txt"
    "$work/sim-$build" ui "$script" "$work/$name/rs" > "$work/$name/rs.txt"
    bad=""
    cmp -s "$work/$name/ref.txt" "$work/$name/rs.txt" || bad="state"
    for shot in "$work/$name/ref"/*.ppm; do
        [ -e "$shot" ] || continue
        cmp -s "$shot" "$work/$name/rs/$(basename "$shot")" || bad="$bad $(basename "$shot" .ppm)"
    done
    if [ -n "$bad" ]; then
        echo "$name differs:$bad"
        failed=1
        [ -n "${KEEP:-}" ] && mkdir -p "$KEEP" && cp -r "$work/$name" "$KEEP/"
    else
        echo "$name matches ($(ls "$work/$name/ref" | wc -l) shots, $(wc -l < "$work/$name/ref.txt") states)"
    fi
done
exit $failed
