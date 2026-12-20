#!/usr/bin/env bash
set -euo pipefail
out="$(realpath -m "${1:-build/firmware}")"
mkdir -p "$out"

: "${CYBERCAT_OTA_SIGNING_KEY:?Set path to Ed25519 private PEM}"
: "${CYBERCAT_BUILD_CODE:?Set firmware build number}"
key="$(realpath "$CYBERCAT_OTA_SIGNING_KEY")"
cd "$(dirname "$0")"
export CYBERCAT_OTA_PUBLIC_KEY="$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | xxd -p -c 64)"
export CYBERCAT_BUILD_CODE
elf=target/xtensa-esp32-none-elf/release
for board in ${CYBERCAT_BOARDS:-1 2 3 1-ili9341}; do
    features=""
    case "$board" in
        1) features=,board1;;
        2) features=,board2;;
        3) ;;
        1-ili9341) features=,board1,ili9341;;
        *) echo "Unknown board: $board" >&2; exit 1;;
    esac
    flash_mode=dio
    flash_freq=40mhz
    if [[ "$board" == 3 ]]; then
        flash_mode=qio
        flash_freq=80mhz
    fi
    flash=(espflash save-image --skip-update-check --chip esp32 --flash-size 4mb --flash-mode "$flash_mode" --flash-freq "$flash_freq" --partition-table partitions-ota.csv)
    cargo +esp build --release --locked --features "room-e32r24p$features" --bin cybercat-esp32
    cargo +esp build --release --locked --features "recovery$features" --bin cybercat-recovery
    game="$out/cybercat-board$board.bin"
    recovery="$out/recovery-board$board.bin"
    "${flash[@]}" --target-app-partition game "$elf/cybercat-esp32" "$game"
    "${flash[@]}" --target-app-partition recovery "$elf/cybercat-recovery" "$recovery"
    "${flash[@]}" --target-app-partition game --merge --skip-padding "$elf/cybercat-esp32" "$out/install-board$board.bin"
    python3 - "$out" "$board" "$CYBERCAT_BUILD_CODE" "$key" <<'PY'
import hashlib, pathlib, struct, subprocess, sys, tempfile
out, board, build, key = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]), sys.argv[4]
board_id = 4 if board == '1-ili9341' else int(board)
for slot, name in enumerate(('cybercat', 'recovery')):
    image = out / f'{name}-board{board}.bin'
    payload = image.read_bytes()
    header = struct.pack('<4sBBHII32s', b'CCU1', board_id, slot, 0, build, len(payload), hashlib.sha256(payload).digest())
    with tempfile.NamedTemporaryFile() as manifest:
        manifest.write(header)
        manifest.flush()
        sig = subprocess.check_output(['openssl', 'pkeyutl', '-sign', '-rawin', '-inkey', key, '-in', manifest.name])
    assert len(sig) == 64
    image.with_suffix('.manifest').write_bytes(header + sig)
install = out / f'install-board{board}.bin'
with install.open('r+b') as f:
    f.seek(0, 2)
    size = f.tell()
    assert size <= 0x330000
    f.write(b'\xff' * (0x330000 - size))
    f.write((out / f'recovery-board{board}.bin').read_bytes())
PY
done
