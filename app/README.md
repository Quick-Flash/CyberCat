# CyberCat Companion

Small Android app for reading CyberCat cat status on the same Wi‑Fi network.

The app polls CyberCat's local read-only `GET /status` endpoint every five seconds. It has no remote access, broker, or account.

Build APK with `ANDROID_HOME` and `ANDROID_NDK_HOME` set, then run `android/package.sh`.

The app needs status schema 2, so update the firmware and the app together.

The phone also posts to `/limit`: its UTC offset, and once after midnight whether the finished day kept every limit (`day`, `ok`). A day waits on the phone until CyberCat accepts it, over Wi‑Fi or Bluetooth.
