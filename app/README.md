# CyberCat Companion

Small Android app for reading CyberCat cat status on the same Wi‑Fi network.

The app polls CyberCat's local read-only `GET /status` endpoint every five seconds. It has no remote access, broker, or account.

Build APK with `ANDROID_HOME` and `ANDROID_NDK_HOME` set, then run `android/package.sh`.

The app needs status schema 2, so update the firmware and the app together.

The phone also posts to `/limit`: its UTC offset, and once after midnight whether the finished day kept every limit (`day`, `ok`). A day waits on the phone until CyberCat accepts it, over Wi‑Fi or Bluetooth.

## Shop

Coins to spend, and everything the board's shop sells with its price or who owns it. Buying happens on the board. Prices are in `src/shop.rs`; a test fails when they differ from the firmware.

## Phone time

- **Early warning:** five minutes before an app reaches its daily or per-sitting limit, once each. Limits of five minutes or less get none.
- **This week:** minutes and good or bad days for the last seven days. Only apps you track are kept, only on the phone, and only for a week.
- **Morning coins:** between 6:00 and noon, one notification when a good day's coins wait on CyberCat.

## Widget

Shows the cat that needs someone most, how it is, and the limit that runs out first. It updates when you leave the app, and about every 15 minutes otherwise.

## Scrapbook

The app keeps a portrait when a cat grows up, and for a birthday or arrival if you open the app over Wi‑Fi within a week of it. They stay on the phone.
