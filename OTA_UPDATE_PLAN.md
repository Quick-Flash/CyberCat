# CyberCat updates

## Goal

Flash CyberCat once over USB. Companion app finds app and firmware releases automatically, shows an update banner, and installs firmware over Wi-Fi. Keep a small independent recovery image so a failed game update does not require USB.

## Current implementation

- [x] Rust firmware builds for CYD 2.4-inch ST7789, CYD 2.4-inch ILI9341, CYD 2.8-inch ILI9341, and Hosyond E32R24P.
- [x] Restore Rust startup splash.
- [x] Build separate game and recovery images and signed release manifests. Ed25519 verifies board, destination slot, build number, image length, and SHA-256 before flash selection.
- [x] Reserve flash for NVS, OTA metadata, game, recovery, and 64 KiB save journal. On 4 MiB boards, game slot is 3,136 KiB and recovery slot 704 KiB. Leave 64 KiB unallocated at flash end.
- [x] Write OTA images to inactive app slot. Check flash readback and image hash before selecting the new game slot. Keep current slot bootable through interruption.
- [x] Recovery firmware starts its own password-protected Wi-Fi access point, accepts signed game images, shows progress, and reboots to game after install.
- [x] Game firmware streams recovery updates through its existing HTTP listener, protected by paired-device token. During replacement, gameplay drawing pauses and its render strip holds the withheld image header. A single 1 KiB transfer buffer is allocated for the update and freed afterward. Game remains selected during recovery replacement.
- [x] App checks for APK and matching-board firmware updates on launch and every 15 minutes while open. It displays available updates and install progress; no manual check is required.
- [x] GitHub Actions checks app and host code, builds all firmware variants, signs release images, and publishes prereleases with the APK.
- [x] Web installer selects board variant and installs combined game plus recovery image over USB.
- [x] Host tests cover signature tampering, image checksum failures, release selection, and board matching.
- [x] Save a full 4 MiB image from the connected E32R24P board before changing its partition layout. Backup is in `build/ota-backup/e32r24p-before.bin`; keep it private because it may contain credentials and household data.

## Remaining work before routine releases

- [x] Reproduce Android emulator startup abort with the ARM APK under emulation, and verify a native x86_64 APK starts and displays the companion UI. `app/android/package.sh release x86_64` builds the native emulator APK.
- [ ] Verify current ARM APK on physical Android, plus update discovery, banner and installed-version relaunch.
- [x] Fix first-boot radio panic on E32R24P. Reproduced the crash on 2026-12-20, then recovered sufficient RAM for radio and the PRO stack by using 16-row graphics strips and 1 KiB OTA chunks. Board reaches gameplay with existing household.
- [x] Verify Wi-Fi association and SNTP using the latest release-key-signed build.
- [ ] Verify display, touch and BLE pairing using the latest release-key-signed build.
- [ ] Install a signed game OTA from Android. Confirm progress, successful reboot, matching build report, and intact household saves.
- [ ] Interrupt game update at erase, write, and verification stages. Confirm device starts old game or recovery.
- [x] Reboot into recovery, transfer game image over recovery hotspot, and confirm return to game.
- [x] Update recovery from game firmware and confirm game remains active with existing household.
- [x] Boot the newly written recovery image and install a game image from it.
- [ ] Reject wrong-board, wrong-slot, invalid-signature, truncated, and corrupted images without changing active firmware.
- [ ] Test another board and all four panel variants before declaring Rust firmware the only supported firmware.
- [x] Configure and verify presence of Android and OTA signing secrets in GitHub Actions.
- [ ] Verify first GitHub Actions prerelease and automatic companion discovery.
- [x] Retire Arduino release build and legacy browser installers. Rust is the supported installation path. Historical UI reference fixtures live under `firmware/rust/host/ref/legacy`; Arduino device source and release build removed.

## Update paths

### Normal app update

App queries GitHub releases at launch and every 15 minutes while active. It offers matching APK. Android still requires its package installer to approve installation; app cannot silently replace itself.

### Game firmware update

App discovers firmware using board ID and installed build, downloads image plus signed manifest, and requests a reboot into recovery. Android joins the recovery hotspot and sends the signed image. Recovery writes the inactive game slot, reads it back, verifies its digest, then selects it for next boot. Failed validation leaves recovery selected for retry.

### Recovery update

App downloads recovery image and manifest, then game writes the recovery slot while continuing to run from game slot. Signed recovery image is checked before activation. If game firmware cannot run, recovery can still accept a signed game image through its local access point.

### USB recovery

Web installer flashes combined image and partition table. This is initial installation and fallback repair path. A full flash backup is required before replacing a device with existing user data.

## Constraints and risks

- The recovery image includes display, Wi-Fi AP, DHCP, signature checking, and flash writing. Current measured size is roughly 625 KiB, so the 704 KiB recovery partition leaves limited growth room. Track release size and stop builds that exceed the partition.
- Current recovery uses its own access point and app-mediated download/transfer. It does not join household Wi-Fi or fetch release files directly. That avoids duplicating the app's internet and credential path.
- Game and recovery share Rust source modules for board identity, display, graphics, manifests, flash writing, and DHCP. They are separate binaries; keep shared code small until hardware measurements justify more reuse.
- Two app slots consume flash, but current layout is single game plus single recovery. Safety depends on leaving running game selected while writing either inactive slot. Bootloader/OTA behavior needs confirmation on each board after partition-table change.
- No hardware OTA, power-loss, recovery-self-update, or all-board validation is complete yet. Emulator and host tests do not establish those guarantees.
- An earlier all-board build passed after recovery authentication and device-ID edits. Ed25519 signatures, image SHA-256 values, board/slot metadata, partition limits, and merged USB image offsets verified. Build used temporary test key; these artifacts are not publishable releases.
- Earlier image sizes: game 1,060,880–1,063,200 bytes; recovery 641,200–641,888 bytes. Each recovery image fits 720,896-byte slot, leaving 79,008–79,696 bytes.
- E32R24P pre-OTA Rust app measured 947,472 bytes in saved flash image. Current OTA game image is 1,062,896 bytes, an increase of 115,424 bytes for update and recovery support plus intervening game changes.
- First hardware flash on backed-up E32R24P verified partition table and bootloader image loading, then exposed radio startup crash. Restored original 4 MiB backup and confirmed its Rust game reaches `Gameplay ready`; its SHA-256 is `87806aa596eadd193797d0a03501859ce1d08ae2982670a7a02db7a4235850e5`.
- Expanded `cat_save` from 8 KiB to 64 KiB at the same offset. Each 2 KiB household record now rotates across sixteen 4 KiB sectors, retaining up to 32 records; old records remain in the first 8 KiB during partition expansion.
- Recovery firmware itself is replaced by game firmware. If a newly written recovery image is bad, game remains available to rewrite recovery; if both are unusable, USB installer restores device.

## Release gate

Do not call OTA ready for general users until a real board completes game OTA, recovery update, recovery reinstall, interrupted-write recovery, corrupt-image rejection, and save-preservation checks. Test each board/panel combination and document the exact USB rollback procedure.

## 2026-12-20 Rust 1.0.0 validation

- Native x86_64 companion APK starts successfully on Android 35 emulator. ARM translation reproduced the JNI abort; physical ARM retest is pending.
- E32R24P booted OTA layout after stack/heap fix, initialized BLE and Wi-Fi controller, and loaded its saved household. Final release-key-signed firmware joined the saved network after retry and synchronized SNTP. Authenticated recovery replacement returned HTTP 200, wrong-board and invalid-signature requests returned HTTP 400, corrupted payload returned HTTP 400, and retry successfully restored valid recovery. The game and household remained active throughout. Interrupted recovery replacement was also retried successfully. Game OTA over the recovery hotspot upgraded build 1080 to 1081: recovery rejected a truncated transfer, accepted the complete signed image, rebooted, and preserved the household. Host home Wi-Fi reconnected automatically. Physical Android transfer UI remains unverified.
- Game and recovery builds for all four board/panel variants passed. Runtime OTA sharing removes dedicated recovery HTTP listener, borrows the paused UI strip and allocates one transfer buffer on demand. Linked PRO stack is approximately 29 KiB on E32R24P. All eight Rust UI replay scripts generated identical state and screenshots with 16- and 40-row strips. Historical C++ parity comparisons retain differences from ported behavior.
- Full flash backup of the board is `build/ota-backup/e32r24p-current-20261220.bin` (private). Persistent OTA signing key is stored in ignored `.private/signing/ota.pem`.

## E32R24P performance correction (build 1082)

Measured room rendering on hardware after build 1081 regressed flash to 40 MHz DIO and strips to 16 rows: 69–71 ms render time, approximately 14 FPS. Restoring 80 MHz QIO flash and 40-row strips while reducing reserved heap restored 306 frames in 5 seconds (61.2 FPS), averaging 13.945 ms render time. Radio initialized with 30,572 bytes free and the PRO stack watermark was 20,912 of 24,992 bytes. Existing household loaded. OTA continues to reuse display/network scratch memory. Reinstall the combined image over USB once for installations with the older DIO bootloader.
