# DigiCat companion plan

Status as of 2026-12-13: everything is built and pushed to Quick-Flash/CyberCat; what is left is device testing, marked **Remaining** in each section, then deleting this file.

DigiCat Companion will show the household, warn when a cat needs care, and optionally remind you when you spend too long in a chosen Android app. Cat data stays on local Wi-Fi. App usage stays on the phone. Keep building the Android interface in Zgui at the fork and revision used by Roamlog.

## 1. Make the local connection dependable

- Set up from the app: it joins the board's setup hotspot, reads `/pair` (device ID and token), sends the home Wi-Fi, then finds the board over Bluetooth and reads its IP. Manual IP entry stays as a fallback. The QR code and camera are gone. Give the board a stable device ID and advertise it on local Wi-Fi with mDNS. Remember the ID and last address after pairing. If the address stops responding, rediscover the same board. Verify that replies belong to the paired board before displaying them or issuing care alerts.
- Keep the five-second refresh while My Cats is visible. Stop the foreground polling loop when the screen closes. Keep the last snapshot and label its age when the board is unreachable.
- Extend the status payload with stable cat IDs and appearance values. Keep current fields readable by older builds. The app displays stats even if appearance fields are missing.
- Check on Hosyond and Pixel that two cats update independently, app restart restores pairing, and reconnect works after changing the board's address.
- Add a payload version to `/status`. When the board's firmware is older than the app expects, the app says so instead of hiding missing fields.
- `/status` stays read-only and unauthenticated on local Wi-Fi. Anyone on the network can read cat stats. The only write, `POST /limit`, needs the pairing token, kept in NVS and given out only on the setup hotspot's `/pair`.

**Done:** polling pauses in the background (`CompanionActivity.isForeground()` over JNI) and resumes on return. The app reads `schema` from `/status` and warns when the board's firmware is older.

**Remaining:** the device checks above (Hosyond and Pixel, two cats, restart, address change, reconnect). Those need the boards in hand.

## 2. Give the phone and board one visual source

Start with Hosyond's existing cat designs. Extract the appearance values and geometry used by its renderer into a small shared source under `design/`. Keep existing saved enum values intact. Send stable named keys for coat, markings, body, ears, belly, outfit, and life stage in the status payload. The phone uses those keys to assemble a matching portrait locally.

Keep one checked-in source for each kind of shared design data:

| Shared source | Hosyond output | Zgui output |
| --- | --- | --- |
| Cat palette and geometry for coat, body, ears, belly, and life stage | Generated C++ constants for the existing cat renderer | Generated Rust data for a Zgui portrait |
| Semantic colors for Food, Play, Energy, Health, Love, and alerts | Generated RGB565 values | Generated CSS variables with light and dark palettes |
| Care icons from shared master artwork | Small device sprites | Scalable phone icons |

Use one generator with no runtime dependency on either device. Check generated outputs into the repo so ordinary firmware and APK builds still work. Add a check that regenerates them and fails when outputs differ. Make shared design edits at the source and review both outputs in the same change.

Build **My Cats** around portraits, five labeled stat bars, and a short care callout when needed. Use the firmware's icon shapes and terminology. Use Android safe areas and larger phone typography. Keep **App Limits** and **Settings** separate from My Cats. Match visual identity across displays while letting each layout fit its screen.

Before signing off on shared artwork, compare renders for each life stage and representative combinations of coats, ears, body shapes, and bellies. Check a normal cat and an urgent alert on both displays, including phone dark mode. Add new appearance options to both previews when the firmware gains them.

**Done:** `design/theme.json` (stat, level, alert colours and the phone's light and dark palettes) and `design/icons.json` (stat icons as simple shapes on a 24-unit grid) feed `design/generate.py`, which writes `theme.h`, `icons.h`, `theme.css`, and `design.rs`; CI runs it with `--check`. The board draws stat icons from the generated bitmaps; the phone draws the same bitmaps in the board's RGB565 colours, pixelated like the portraits. Portraits come from the board's own renderer, so the generated Rust cat palette and the CSS cat were removed. The app has My Cats, Limits, and Settings tabs, follows the phone's dark mode, and fills in the current Wi-Fi name and the last password used for it.

**Remaining:** look at the board's stat row after the icon change, and the urgent alert on both displays.

## 3. Add care alerts without a continuous service

- Let users enable care notifications and grant Android notification permission. Start with illness and vet care, then add a critical need only when its threshold is defined in firmware or shared care rules.
- Schedule one periodic Android job for the whole household. Start at a 15-minute interval and expect Android to delay runs. Check board status only on local Wi-Fi. Use a short timeout and avoid repeated immediate retries.
- Notify once when a cat enters an alert state. Track that state by cat ID and alert type, then clear it when a fresh response confirms recovery. An unreachable board or stale snapshot never triggers a care alert.
- Test with the app closed, phone locked, Wi-Fi disconnected, and Wi-Fi restored. Measure delivery delay and check that one illness produces one alert.

**Remaining:** the job, Wi-Fi gate, once-per-alert tracking, and sick and vet alerts are built. Run the tests above.

## 4. Track selected apps and send reminders

- Add an opt-in Android Usage Access flow. Let user choose apps and set both session and daily limits for each. Show time spent today in selected apps.
- Read Android usage events since last processed timestamp. Count foreground time per selected app and local calendar day. End session when user switches apps or locks screen. Alert once per exceeded session and once per exceeded day; persist last processed event, totals, and alert state across restarts.
- Batch usage reads for history and delayed reminders. Prototype timely reminders with one opt-in foreground monitor that checks only while the screen is active, uses no network, and stops when disabled. Validate Android foreground service requirements before shipping that mode. Keep the persistent notification visible while it runs.
- App limits work without the board. When paired by QR, the cat reacts by default: while the foreground app is over its session or daily limit, the monitor sends `POST /limit` (pairing token plus over flag) every 15 seconds. The cat looks sad, shows "Too much phone", and loses 1 love every 5 minutes. The board drops the state 2 minutes after the last report. Only the over flag leaves the phone, never app names or times. No Love bonus, voice, or manual focus session.

**Remaining:** Usage Access, per-app limits, persisted state, the opt-in foreground monitor, and the cat reaction are built. Test the reaction after a QR pairing. Validate the `specialUse` foreground service against current Android rules; Play distribution needs a written justification for it. Test across reboot, day rollover, and screen lock.

## 5. Build, CI releases, and in-app updates

Follow Roamlog (`~/dev/traveler`): its `.github/workflows/ci.yml` android job, `src/updates.rs`, and `android/src/dev/roamlog/android/Updates.java` already do this with the same zgui revision. Copy them rather than redesigning.

- Check in a firmware build script that pins the ESP32 Arduino core (2.0.14), required libraries, and board flags, and installs pyserial for esptool. The tools in `/tmp/digicat-tools` do not survive a reboot.
- Create one release signing key, kept outside the repo and backed up. Store it in CI as base64 keystore and password secrets. Android installs updates only over an APK signed with the same key, so local builds use it too once updates ship. `build/debug.keystore` is only for development builds before then.
- CI on every push runs `cargo check`, the app tests, `design/generate.py --check`, and the firmware compile for each board.
- On the default branch, CI builds the release APK and the firmware images and publishes them as a GitHub prerelease with a `SHA256SUMS` file. `versionCode` is 1000 plus the commit count, and `versionName` comes from it, so every build installs over the previous one.
- The app checks the repo's GitHub releases at startup and from Settings. When a newer `versionCode` exists, it shows the notes, downloads the APK with a size limit, checks its SHA-256 against the release digest, and hands it to the Android installer (`REQUEST_INSTALL_PACKAGES` plus the zgui file provider). No silent installs. The user confirms each one.
- The update check uses the network only to reach GitHub. Cat data and app usage stay local, as before.
- The release repo is the one from section 7. Point the updater at `Quick-Flash/CyberCat` from the start so there is no second switch later.
- Test: install build N, publish N+1, update from inside the app, and confirm pairing, care alerts, and limits survive.

**Done:** `firmware/build.sh` pins core 2.0.14 and the libraries and builds all three boards. `.github/workflows/ci.yml` runs checks on every push and publishes `nightly-<code>-<run>-<attempt>` prereleases with `cybercat.apk`, firmware, and `SHA256SUMS` from `main`. As in Roamlog, one key signs every build: `.private/signing/cybercat.keystore` (ignored by Git; `app/android/package.sh` uses it by default, so local and GitHub builds update each other) and the repo secrets `CYBERCAT_KEYSTORE_BASE64` and `CYBERCAT_KEYSTORE_PASSWORD`.

**Remaining:** the in-app update test above, and a backup of the release key.

## 6. Add a Bluetooth connection

Wi-Fi stays the main link because it usually reaches farther. Bluetooth Low Energy (BLE) covers travel and places with no shared Wi-Fi network, such as a hotel, a car, or outdoors.

- The board advertises over BLE whenever it runs, including when Wi-Fi is set up. One read-only GATT service carries the same status JSON as `GET /status`, including device ID and payload version. Notify on change so the phone does not poll.
- The status JSON is up to ~2.2 KB, over the 512-byte attribute limit: the app writes a byte offset to a cursor characteristic and reads 480-byte chunks; offset 0 freezes a snapshot. A notify characteristic carries the pet revision.
- Use NimBLE, not Bluedroid. Firmware already uses 85% of the 1.25 MB app partition, and Bluedroid is too large. Measure flash and RAM with Wi-Fi and BLE both enabled before building the rest. If it does not fit, switch to a partition scheme with a larger app slot.
- Pairing records both transports. The board advertises as `CyberCat-<last four of device ID>`. The app finds it by device ID during setup, or on its first Wi-Fi connection, and stores the BLE address next to the Wi-Fi address.
- The app tries Wi-Fi first and falls back to BLE when the board is unreachable or the phone is off Wi-Fi. My Cats shows which link is in use. Snapshot age and stale rules match Wi-Fi.
- Care alerts use the same job. Off Wi-Fi, it makes one short BLE connection to the paired address, with no scan, then disconnects. The same unreachable and stale rules apply.
- Android needs `BLUETOOTH_CONNECT` and `BLUETOOTH_SCAN` (scan marked `neverForLocation`) on Android 12 and later. Ask only when the user enables Bluetooth mode.
- Status stays read-only over BLE, like Wi-Fi. Anyone nearby can read cat stats. No writes until there is a pairing secret.
**Done:** NimBLE 1.4.3 on the `min_spiffs` partition (69% of 1.9 MB; NVS kept, so saved cats survive). Verified: PC read the paged status over BLE; the Pixel found the board over Wi-Fi, then with phone Wi-Fi off showed "Connected over Bluetooth" with live stats. Care job reads over BLE when off Wi-Fi and no longer requires a network.

**Remaining:** run a full app-driven setup (hotspot, `/pair`, BLE find), BLE range, care alerts off Wi-Fi with the phone locked.

- Test on Hosyond and Pixel: phone off Wi-Fi, board with no Wi-Fi configured, switching between Wi-Fi and BLE while the app is open, and care alerts with the phone locked and off Wi-Fi. Measure BLE range indoors.

## 7. Rename to CyberCat and release 1.0.0

Push the code to https://github.com/Quick-Flash/CyberCat, rename DigiCat to CyberCat everywhere, and release version 1.0.0.

- Rename everything: firmware Preferences namespaces, the mDNS name (`cybercat-{id}.local`), the BLE device name, and the Android package ID. Existing saved cats, Wi-Fi credentials, pairing, and limits are lost. That is fine: the only user accepts a fresh start, so no migration or dual naming is needed.
- Keep the MIT license with the original "Copyright (c) 2025 Aqua" notice, and credit DigiCat as the upstream project in the README.

## 8. Close out the plan

When every section above is done and pushed to the upstream CyberCat repo, delete this file in a final commit. Commits and pull requests for this project carry no Claude or AI attribution lines.
