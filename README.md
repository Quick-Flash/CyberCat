# 🐱 CyberCat - Virtual Pet for the ESP32 "Cheap Yellow Display"

CyberCat is a fork of [DigiCat](https://github.com/aquascape123/digicat) by aquascape123 (MIT License). It adds a companion Android app and a local status API.

A tiny cat that lives on your desk. Feed it, play with it, stroke it, put it to bed,
and watch it grow from kitten to adult cat. It remembers everything across power cycles.

![case preview](case/preview.png)

## ✨ What's new in v2

- **Smooth animations**: the room is drawn off-screen and pushed in one go, so no more flicker.
- **Never blocks**: animations run while the touch screen stays responsive (v1 froze for up to 2 s per action).
- **Saves your cat** to flash: stats and age survive a reboot.
- **Four needs**: Food, Fun, Energy, Health. All bars mean "higher is better".
- **Sleep mode**: lights off, the cat curls up and recovers energy, and the backlight dims.
- **Stroke the cat** for hearts. Stroking repeatedly keeps it purring, but it can't be spammed for points.
- **Full reset**: open the gear menu, choose **Reset everything**, then confirm. This clears the household, Wi-Fi, and touch calibration.
- **Touch calibration** on first boot, saved to flash.
- **Auto-dim** after 90 s idle. The on-board LED blinks red when the cat needs you.
- **One sketch for both boards**, configured in code. No more copying `User_Setup.h` into a library.
- **New 3D-printed case** shaped like a cat's head, with a tail stand.

## 🛠️ Hardware

| Board | Display | Status |
|---|---|---|
| **ESP32-2432S024R** (CYD 2.4") | 240x320, ST7789 or ILI9341, resistive | default, case included |
| **ESP32-2432S028R** (CYD 2.8") | 240x320 ILI9341, resistive | set `CYBERCAT_BOARD` in `config.h` |

## 🚀 Quick start: web flasher

1. Open **[the upstream DigiCat web flasher](https://aquascape123.github.io/digicat/web_flasher)** in Chrome or Edge (it flashes DigiCat firmware, not CyberCat)
2. Pick your board size, connect it over USB, then click *Install*
3. On first boot, tap the four arrow tips to calibrate the touch screen

## 🔧 Build it yourself

1. Arduino IDE 2.x with **esp32 by Espressif** (built and tested with 2.0.14)
2. Library Manager: install **LovyanGFX**, **WiFiManager**, and **NimBLE-Arduino** (1.4.x).
3. Open `firmware/CyberCat/CyberCat.ino`, check the board in `config.h`
4. Board: **ESP32 Dev Module**, Partition Scheme: **Minimal SPIFFS (1.9MB APP with OTA)**, then Upload. Wi-Fi plus Bluetooth does not fit the default partition.

Command line, all three boards with pinned versions (companion app support on):
```bash
firmware/build.sh build/firmware
```
Single build:
```bash
arduino-cli compile --fqbn esp32:esp32:esp32:PartitionScheme=min_spiffs firmware/CyberCat
```
For the 2.8" board, add `--build-property "compiler.cpp.extra_flags=-DCYBERCAT_BOARD=2"`.

For the Hosyond 2.4" ESP32-32E (LCDWiki E32R24P), select `BOARD_E32R24P` in `config.h` or add `--build-property "compiler.cpp.extra_flags=-DCYBERCAT_BOARD=3"`.

### Test firmware

Test controls are compiled out of standard firmware. Build a separate test image with `-DCYBERCAT_TEST_BUILD=1`. For the Hosyond E32R24P, build it with both flags:

```bash
arduino-cli compile --fqbn esp32:esp32:esp32 --build-path /tmp/cybercat-test-build \
  --build-property "compiler.cpp.extra_flags=-DCYBERCAT_BOARD=3 -DCYBERCAT_TEST_BUILD=1" firmware/CyberCat
```

Test firmware shows a `-test` version suffix on boot. Open **Settings → Start test mode** to test with a temporary copy of your household and unlimited coins. **Stats** adjusts Food, Play, Energy, Health, and Love. **Age/health** sets a growth stage, adjusts age by a day, or simulates illness that needs medicine or a vet. **Family** adds adult cats, sets friendship, pairs eligible cats, and triggers kitten births for eligible couples. Use **Back to room** to try normal gameplay with the changes. Open **Test controls** to make more changes, or tap **Discard & exit** to reboot into your saved household. A restart also discards the test session.

### MQTT status prototype

An opt-in build can publish household status every 10 seconds over MQTT/TLS. It uses saved Wi-Fi and waits for a valid clock before verifying the broker certificate. Regular builds have no MQTT publisher. The prototype publishes only after a cat has been created and pauses during test mode.

Create a private `cybercat_mqtt_config.h` outside the repository with these values:

- `MQTT_STATUS_URI` and `MQTT_STATUS_TOPIC` for your broker and device topic.
- `MQTT_STATUS_CA` containing the PEM trust anchor for the broker.
- `MQTT_STATUS_USERNAME` and `MQTT_STATUS_PASSWORD` if your broker requires a login.

For Hosyond, pass `-DCYBERCAT_BOARD=3 -DCYBERCAT_MQTT_STATUS=1 -I/path/to/private/config` as `compiler.cpp.extra_flags`. The QoS 1 message includes a schema version, Unix timestamp, selected cat index, and each cat’s name, stage, needs, sleep, and illness status. Firmware built with credentials should stay private.

### Backlight

Open **Settings → Backlight** to set day and night brightness in 5% steps. Tap a brightness value to preview it. Enable the schedule, set start and end times in 30-minute steps, then tap **Save & Back**. A night schedule can cross midnight. CyberCat uses its local clock for the schedule and day brightness until the clock is synced.

### Room clock

Install WiFiManager from Arduino Library Manager. Tap the gear icon → **Set up Wi-Fi**. Join `CyberCat Setup` using the password shown on the screen, open `192.168.4.1`, and select a 2.4 GHz Wi-Fi network. CyberCat saves the connection and gets time over SNTP on later boots. The header shows local time in 24-hour format. Set `ROOM_TIMEZONE` in `config.h` for your local time zone.

Tap **Cancel** on CyberCat to leave Wi-Fi setup. To recalibrate the resistive screen, tap the gear icon → **Calibrate touch** and follow the four targets.

### Cats and shop

On a fresh save, name your kitten and choose from 12 coats, four body types, four ear shapes, five belly options, and two genders. The preview updates as you make each choice. Rename the selected cat under **Shop → Services** for 35 coins. **Play** opens Bug Hunt, Fish Catch, Mouse Maze, Toy Tidy, Yarn Rally, and Treat Team. Both two-cat games let you pick a second cat and choose Easy, Normal, or Hard before starting. Hard Treat Team drops overlapping treats that need swaps between landings. Hard Yarn Rally keeps two balls in play. In Treat Team, tap to swap lanes so the fish cat and chicken cat get the right treats. Catch ten before three misses to earn four coins. In Yarn Rally, tap the receiving cat’s side when its mat lights up, and return the yarn eight times before three misses to earn four coins. In Mouse Maze, tap or hold in the same row or column as the cat to chase a mouse through eight nighttime mazes. The mouse makes up to three dashes through nearby paths. Nearby paths light up as you move. Explored paths stay faintly visible, and stone walls block the view. Tap **New maze** to change layouts. In Toy Tidy, tap in the same row or column as the cat to push both balls onto green mats. Three layouts rotate between rounds. Toys roll as you push them and stop when they reach a mat. Undo backs up to 64 moves, one move per tap. Finishing earns three or four coins, respectively. Bug Hunt pays a coin per three catches (up to three coins). In Fish Catch, drag the cat to catch falling fish and dodge boots. Four fish earn one coin, up to four coins. A meal costs eight coins. Tap a Food, Play, Energy, or Love meter to see its percentage. Health percentage is always visible. Tap the wall light to brighten the current room or tap the window shade pull to gradually block daylight. Each room keeps its light and shade settings until reboot. Use **Shop → Furniture** to decorate the current room. Later pages have room color, a lamp, a picture, desk drawers, and several plant options. Use **Clothes** to dress the selected cat. **Rooms** lists occupied and spare rooms. A red badge counts cats in other rooms that need care, and each room row shows the reason. Use **Invite a cat** to pick a host room and guest. Either cat can use a furnished room’s perch or scratching post on its own. Tap a placed post to send the selected awake cat over and fulfill a play wish. Cats may ask to visit a specific cat. Put those two cats together to fulfill the wish. Pick **Brush**, **Laser**, **Feather**, or **Ball** in **Items**. Drag the brush over the cat’s fur, wave the feather, or tap the floor to place or roll the ball. Watch for wishes in the room and fulfill them for Fun and affection. Repeated petting, brushing, or item use can make the cat jump away and ask for a break. Fast laser movements can also trigger this reaction. Ignoring a break makes the cat angry and costs more Love. Ball play only earns Love when you recently moved the ball for a cat that wants to play.

During visits, well-rested, well-fed cats are more likely to play. Hunger, tiredness, and a tense bond make squabbles more likely. Check gender, relationship scores, and partners in **Stats**. Use **Items** → **Put away** beside **Ball** to clear it from the current room. Once the clock is set, two minutes without touch brings up a centered clock over the live room. Tap to glide the clock back into the header.

In **Shop → Furniture**, select an item, drag it left or right in the room preview, then tap **Place**. Use **Remove** to store a placed item. Each room saves its own furniture positions. When cats visit, tap a name in the bottom strip to switch the selected cat.

In **Shop → Services**, buy a spare room for 240 coins, then adopt a listed cat for 450 coins. The shelter shows three cats with distinct looks and listed genders and ages. Listings rotate daily. Kittens reach adulthood after about two weeks with synced Wi-Fi time, or two weeks of powered play offline. Adult cats of opposite genders can form permanent couples after friendly visits. Related cats cannot pair. Couples can have kittens if the eight-cat household has capacity. A newborn alternates daily between its parents’ rooms for its first week, then moves into its own reserved room. **Stats** lists spouses, parents, children, siblings, friends, and acquaintances. To permanently rehome a cat of any age, open **Shelter → Rehome** and confirm its name. At least one cat must stay.

Cats can get sick about once a week. Tap **Stats** to see needs, health, and relationship scores from −100 to +100. Open **Vet clinic** there to view treatments. Medicine and vet visits can only be purchased while the selected cat is ill. Medicine costs 20 coins. After a day of illness, a vet visit costs 55 coins and is required. Wi-Fi time lets illness scheduling account for time with the device off. Without Wi-Fi time, care progresses during powered play.

Set drain and recovery independently in **Settings → Care difficulty**. See [Cat care and health rates](CAT_CARE.md) for exact stat changes, thresholds, and treatment rules.

### If something looks wrong
- **Wrong colours or inverted image**: in `config.h`, set `PANEL_IS_ILI9341 1` (2.4" boards ship with either controller), or flip `PANEL_INVERT` / `PANEL_RGB_ORDER`.
- **Upside down**: change `SCREEN_ROTATION` (0 or 2).
- **Touch is off**: hold a finger on the screen during the splash to calibrate again.
- **Testing the game**: set `SIM_MINUTE_MS` to `1000` to run 60x faster.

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
firmware/CyberCat/   Arduino sketch (config.h, display.h, pet.*, art.*, ui.*)
case/               case generator, STL files, preview
web_flasher/        browser-based installer (ESP Web Tools)
```

## 📄 License
MIT, see [LICENSE](LICENSE).

## 🙏 Credits
LovyanGFX by lovyan03, the ESP32 Arduino core by Espressif, and the CYD community.

## Companion app

Build the Android app with `app/android/package.sh release`; the APK lands in `app/build/`. CI publishes signed prereleases on every push to `main`, and the app's Settings can install them.

One key signs every build. Locally it lives at `.private/signing/cybercat.keystore`, which Git ignores; the first build creates it if it is missing. CI uses the same key through the `CYBERCAT_KEYSTORE_BASE64` and `CYBERCAT_KEYSTORE_PASSWORD` secrets. Android only installs an update signed with the same key as the installed app, so keep a backup of `.private/signing/` and never commit it.
