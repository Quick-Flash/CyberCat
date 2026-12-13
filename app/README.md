# DigiCat Companion

Small Android app for reading DigiCat cat status on the same Wi‑Fi network.

The app polls DigiCat's local read-only `GET /status` endpoint every five seconds. Enter the board's local IP address in the app. This first version has no remote access, broker, account, or controls.

Build APK with `ANDROID_HOME` and `ANDROID_NDK_HOME` set, then run `android/package.sh`.

Firmware must be built with `-DDIGICAT_LOCAL_STATUS=1` and flashed to DigiCat before live connection works. The serial log prints local status URL after Wi‑Fi connects.
