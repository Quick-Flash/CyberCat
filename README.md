# 🐱 CyberCat - Virtual Pet for the ESP32 "Cheap Yellow Display"

CyberCat is a fork of [DigiCat](https://github.com/aquascape123/digicat) by aquascape123 (MIT License). It adds a companion Android app and a local status API.

A tiny cat that lives on your desk. Feed it, play with it, stroke it, put it to bed,
and watch it grow from kitten to adult cat. It remembers everything across power cycles.

![case preview](case/preview.png)

## ✨ CyberCat 1.0.0

- **Smooth animations**: the room is drawn off-screen and pushed in one go, so no more flicker.
- **Never blocks**: animations run while the touch screen stays responsive.
- **Saves your cat** to flash: stats and age survive a reboot.
- **Four needs**: Food, Fun, Energy, Health. All bars mean "higher is better".
- **Sleep mode**: lights off, the cat curls up and recovers energy, and the backlight dims.
- **Stroke the cat** for hearts. Stroking repeatedly keeps it purring, but it can't be spammed for points.
- **Full reset**: open the gear menu, choose **Reset everything**, then confirm. This clears the household, Wi-Fi, and touch calibration.
- **Touch calibration** on first boot, saved to flash.
- **Auto-dim** after 90 s idle. The on-board LED blinks red when the cat needs you.
- **Rust firmware** with board-specific builds.
- **New 3D-printed case** shaped like a cat's head, with a tail stand.

## 🛠️ Hardware

| Board | Display | Status |
|---|---|---|
| **ESP32-2432S024R** (CYD 2.4") | 240x320, ST7789 or ILI9341, resistive | default, case included |
| **ESP32-2432S028R** (CYD 2.8") | 240x320 ILI9341, resistive | Rust build available, hardware validation pending |
| **E32R24P** (Hosyond) | 240x320 ST7789, resistive | Rust build available |

## Installation and updates

Download the combined installation image for your board from [CyberCat releases](https://github.com/Quick-Flash/CyberCat/releases), or use the [browser installer](web_flasher/index.html) from an HTTPS host in Chrome or Edge. Choose the correct display controller and connect USB. Initial flashing installs Rust game firmware, recovery firmware and partition table.

After installation, calibrate touch, create a household and pair the Android companion. Open the app to check automatically for updates. Tap **Install update** for an Android APK, or **Update CyberCat** for board firmware. Android downloads the signed firmware over HTTPS and transfers it over CyberCat's recovery Wi-Fi. Confirm Android's Wi-Fi connection prompt when shown. Recovery verifies the signed manifest and image before selecting the new game. An interrupted game update can be retried on the recovery hotspot. **Update recovery** installs recovery firmware through the running game.

E32R24P installations from build 1081 need one USB reinstall of the combined image to restore 80 MHz QIO flash performance. Subsequent game updates use Wi-Fi.

Existing Rust households use the same save partition address. Back up the entire flash before installing the new partition layout. Arduino household migration is unsupported.

## Build Rust firmware

Install the ESP32 Rust toolchain, source its export script, and install `espflash`. Generate and keep a persistent Ed25519 signing key private. Use the same key for every compatible firmware update.

```sh
mkdir -p .private/signing
openssl genpkey -algorithm ED25519 -out .private/signing/ota.pem
chmod 600 .private/signing/ota.pem
CYBERCAT_OTA_SIGNING_KEY="$PWD/.private/signing/ota.pem" CYBERCAT_BUILD_CODE=1000 firmware/rust/build-release.sh build/ota
```

`build/ota` contains game and recovery binaries, signed metadata and combined images. Select `CYBERCAT_BOARDS=3` to build only Hosyond E32R24P. Board choices are `1` (CYD 2.4 ST7789), `1-ili9341`, `2` (CYD 2.8), and `3` (Hosyond). For USB, use `espflash write-bin --port /dev/ttyUSB0 0x0 build/ota/install-board3.bin` after backing up flash.

CI needs `CYBERCAT_OTA_SIGNING_KEY` (private PEM) in addition to Android signing secrets. See [firmware README](firmware/rust/README.md) for hardware bring-up and [update plan](OTA_UPDATE_PLAN.md) for validation status.

### Test firmware

Enable `test-build` alongside the Rust room build feature to include temporary test controls in firmware.

### Backlight

Open **Settings → Backlight** to set day and night brightness in 5% steps. Tap a brightness value to preview it. Enable the schedule, set start and end times in 30-minute steps, then tap **Save & Back**. A night schedule can cross midnight. CyberCat uses its local clock for the schedule and day brightness until the clock is synced.

### Room clock

Tap the gear icon → **Set up Wi-Fi**. Join `CyberCat Setup` using the password shown on the screen, open `192.168.4.1`, and select a 2.4 GHz Wi-Fi network. CyberCat saves the connection and gets time over SNTP on later boots. The header shows local time in 24-hour format. Rust currently uses Mountain time.

Tap **Cancel** on CyberCat to leave Wi-Fi setup. To recalibrate the resistive screen, tap the gear icon → **Calibrate touch** and follow the four targets.

### Cats and shop

On a fresh save, name your kitten and choose from 12 coats, four body types, four ear shapes, five belly options, and two genders. The preview updates as you make each choice. Rename the selected cat under **Shop → Services** for 35 coins. **Play** opens Bug Hunt, Fish Catch, Mouse Maze, Toy Tidy, Yarn Rally, and Treat Team. Both two-cat games let you pick a second cat and choose Easy, Normal, or Hard before starting. Hard Treat Team drops overlapping treats that need swaps between landings. Hard Yarn Rally keeps two balls in play. In Treat Team, tap to swap lanes so the fish cat and chicken cat get the right treats. Catch ten before three misses to earn four coins. In Yarn Rally, tap the receiving cat’s side when its mat lights up, and return the yarn eight times before three misses to earn four coins. In Mouse Maze, tap or hold in the same row or column as the cat to chase a mouse through eight nighttime mazes. The mouse makes up to three dashes through nearby paths. Nearby paths light up as you move. Explored paths stay faintly visible, and stone walls block the view. Tap **New maze** to change layouts. In Toy Tidy, tap in the same row or column as the cat to push both balls onto green mats. Three layouts rotate between rounds. Toys roll as you push them and stop when they reach a mat. Undo backs up to 64 moves, one move per tap. Finishing earns three or four coins, respectively. Bug Hunt pays a coin per three catches (up to three coins). In Fish Catch, drag the cat to catch falling fish and dodge boots. Four fish earn one coin, up to four coins. A meal costs eight coins. Tap a Food, Play, Energy, or Love meter to see its percentage. Health percentage is always visible. Tap the wall light to brighten the current room or tap the window shade pull to gradually block daylight. Each room keeps its light and shade settings until reboot. Use **Shop → Furniture** to decorate the current room. Later pages have room color, a lamp, a picture, desk drawers, and several plant options. Use **Clothes** to dress the selected cat. **Rooms** lists occupied and spare rooms. A red badge counts cats in other rooms that need care, and each room row shows the reason. Use **Invite a cat** to pick a host room and guest. Either cat can use a furnished room’s perch or scratching post on its own. Tap a placed post to send the selected awake cat over and fulfill a play wish. Cats may ask to visit a specific cat. Put those two cats together to fulfill the wish. Pick **Brush**, **Laser**, **Feather**, or **Ball** in **Items**. Drag the brush over the cat’s fur, wave the feather, or tap the floor to place or roll the ball. Watch for wishes in the room and fulfill them for Fun and affection. Repeated petting, brushing, or item use can make the cat jump away and ask for a break. Fast laser movements can also trigger this reaction. Ignoring a break makes the cat angry and costs more Love. Ball play only earns Love when you recently moved the ball for a cat that wants to play.

During visits, well-rested, well-fed cats are more likely to play. Hunger, tiredness, and a tense bond make squabbles more likely. Check gender, relationship scores, and partners in **Stats**. Use **Items** → **Put away** beside **Ball** to clear it from the current room. Once the clock is set, two minutes without touch brings up a centered clock over the live room. Tap to glide the clock back into the header.

In **Shop → Furniture**, select an item, drag it left or right in the room preview, then tap **Place**. Use **Remove** to store a placed item. Each room saves its own furniture positions. When cats visit, tap a name in the bottom strip to switch the selected cat.

In **Shop → Services**, buy a spare room for 240 coins, then adopt a listed cat for 450 coins. The shelter shows three cats with distinct looks and listed genders and ages. Listings rotate daily. Kittens reach adulthood after about two weeks with synced Wi-Fi time, or two weeks of powered play offline. Adult cats of opposite genders can form permanent couples after friendly visits. Related cats cannot pair. Couples can have kittens if the eight-cat household has capacity. A newborn alternates daily between its parents’ rooms for its first week, then moves into its own reserved room. **Stats** lists spouses, parents, children, siblings, friends, and acquaintances. To permanently rehome a cat of any age, open **Shelter → Rehome** and confirm its name. At least one cat must stay.

Cats can get sick about once a week. Tap **Stats** to see needs, health, and relationship scores from −100 to +100. Open **Vet clinic** there to view treatments. Medicine and vet visits can only be purchased while the selected cat is ill. Medicine costs 20 coins. After a day of illness, a vet visit costs 55 coins and is required. Wi-Fi time lets illness scheduling account for time with the device off. Without Wi-Fi time, care progresses during powered play.

Set drain and recovery independently in **Settings → Care difficulty**. See [Cat care and health rates](CAT_CARE.md) for exact stat changes, thresholds, and treatment rules.

### If something looks wrong
- **Wrong colours or inverted image**: install the firmware for the correct board and display controller.
- **Touch is off**: open **Settings → Calibrate touch**.
- **Testing the game**: build with the Rust `test-build` feature.

## 🎮 How to play

| | |
|---|---|
| 🐟 **FEED** | +Food. A full cat refuses, so check the bar first |
| ⚽ **PLAY** | +Fun, but costs Energy and a bit of Food. A tired cat won't play |
| 🌙 **SLEEP / WAKE** | Lights off: Energy recovers quickly. The cat wakes up by itself when rested |
| 👋 **Touch the cat** | Hearts and a little Fun |
| ⏱️ **Hold the title** | 3 s, then confirm, to start over with a new kitten |

Health drops slowly while any need is critical, and recovers while all of them are fine.
A very tired cat falls asleep on its own. Kitten → Young cat after 1 h → Adult cat after 6 h
(powered-on time). All rates are in `config.h`.

## 🖨️ The case

A cat-head shell with ears. The USB-C cable comes out between the ears, and a curled tail
holds the screen at 16°. Four parts, all in `case/stl`:

| Part | Print orientation | Notes |
|---|---|---|
| `cybercat_fit_test.stl` | face down | **Print this first** (~20 min): drop the board in and check the screen opening |
| `cybercat_body.stl` | face down (textured plate looks great) | inner ears and paw prints are 0.6 mm deep, so you can fill them with a second colour |
| `cybercat_back.stl` | outer face down | 4 posts clamp the PCB against the front |
| `cybercat_tail.stl` | on its side | the stand |

PLA/PETG, 0.2 mm layers, 3 walls, no supports.

**Hardware:** 6x M2 self-tapping screws, 6-8 mm long: 4 hold the back plate, 2 fix the tail from the inside.

**Assembly:** screw the tail onto the back plate (screw heads go on the inside) → put the board
face down into the body → close with the back plate.

### Adjusting the case
The case is generated by `case/build_case.py`. All dimensions are parameters at the top of the file.
```bash
pip install "manifold3d<4" trimesh numpy
python case/build_case.py
```
If the fit test shows the screen opening is off-centre, change `WIN_Y`. Other parameters:
For the LCDWiki/Hosyond E32R24P board run `python case/build_case.py e32r24p`; STLs go to `case/stl/e32r24p`.
`LCD_STACK` for display thickness, `TILT` for the viewing angle, `LIGHT_X/LIGHT_Y` to move the
LED glow spot.

## 📁 Project structure
```
firmware/rust/       Rust game and recovery firmware
firmware/rust/host/  Host tests and historical UI reference fixtures
case/               case generator, STL files, preview
web_flasher/        browser-based installer (ESP Web Tools)
```

## 📄 License
MIT, see [LICENSE](LICENSE).

## 🙏 Credits
LovyanGFX by lovyan03, the ESP32 Arduino core by Espressif, and the CYD community.

## Companion app

Build the Android app with `app/android/package.sh release`. The APK lands in `app/build/`. For an x86_64 emulator, install the Rust `x86_64-linux-android` target and build with `app/android/package.sh release x86_64`. CI publishes signed prereleases on every push to `main`, and the app's Settings can install them.

One key signs every build. Locally it lives at `.private/signing/cybercat.keystore`, which Git ignores; the first build creates it if it is missing. CI uses the same key through the `CYBERCAT_KEYSTORE_BASE64` and `CYBERCAT_KEYSTORE_PASSWORD` secrets. Android only installs an update signed with the same key as the installed app, so keep a backup of `.private/signing/` and never commit it.
