# 🐱 CyberCat - Virtual Pet for the ESP32 "Cheap Yellow Display"

CyberCat is a fork of [DigiCat](https://github.com/aquascape123/digicat) by aquascape123 (MIT License). It adds a companion Android app and a local status API.

A tiny cat that lives on your desk. Feed it, play with it, stroke it, put it to bed,
and watch it grow from kitten to adult cat. It remembers everything across power cycles.

[![Watch the CyberCat demo video](docs/demo.jpg)](https://youtu.be/rLVrx-d7fhA)

![case preview](case/preview.png)

## ✨ CyberCat 1.0.0

- **Smooth animations**: the room is drawn off-screen and pushed in one go, so no more flicker.
- **Never blocks**: animations run while the touch screen stays responsive.
- **Saves your cat** to flash: stats and age survive a reboot.
- **Four needs**: Food, Fun, Energy, Health. All bars mean "higher is better".
- **Sleep mode**: lights off, the cat curls up and recovers energy, and the backlight dims.
- **Stroke the cat** for hearts. Stroking repeatedly keeps it purring, but it can't be spammed for points.
- **Full reset**: open **Setup**, choose **Reset everything**, then confirm. This clears the household, Wi-Fi, and touch calibration.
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

Open **Setup → Backlight** to set day and night brightness in 5% steps. Tap a brightness value to preview it. Enable the schedule, set start and end times in 30-minute steps, then tap **Save & Back**. A night schedule can cross midnight. CyberCat uses its local clock for the schedule and day brightness until the clock is synced.

### Room clock

Tap **Setup → Set up Wi-Fi**. Join `CyberCat Setup` using the password shown on the screen, open `192.168.4.1`, and select a 2.4 GHz Wi-Fi network. CyberCat saves the connection and gets time over SNTP on later boots. The header shows local time in 24-hour format. The companion app sends your phone's UTC offset. Without the app, CyberCat uses Mountain time.

Tap **Cancel** on CyberCat to leave Wi-Fi setup. To recalibrate the resistive screen, tap **Setup → Calibrate touch** and follow the four targets.

### A day with CyberCat

The bottom tabs are **Cats**, **Toys**, **Shop** and **Setup**. The day starts at 5:00 and daily limits reset then.

- **Morning:** the first touch brings a greeting, then the coins for a good phone day.
- **Coins:** winning a game pays 3 to 4, and the first play of each game each day adds 3. A white bubble is a whim, worth 1 coin and gone after five minutes. A gold bubble is a wish, worth 3 coins and there until bedtime. Tap it to see it, start it, or swap it once a day. Five whims a day and five wishes per cat pay. Wishes for things you do not own pay nothing.
- **Box:** one free box a day holds coins, a free meal, a visitor, or one of 24 finds. Nothing repeats until its group is complete, then a duplicate is worth 2 coins.
- **Finds:** **Shop → Finds** lists everything a box can hold, by kind, with a ? for what is still missing. Give a cat a box toy from there or from **Toys**. Each cat has one secret favourite. The 60-coin shelf in **Shop → Room** shows three finds. Things from outside can bring a visitor to the window, and the rare finds each do something.
- **Clothes:** a cat wears one item each on its head, neck and body.
- **Bed:** one hour before the night hours set under Backlight, **Sleep** becomes **Bed**. It tucks everyone in and shows the day. At night, hold the screen to wake the cats.
- **Birthdays:** a cat has parties at one month, half a year and every year. A missed party waits for you. After 30 days together, counted while CyberCat is on, a cat learns a trick.
- **Good phone days:** set app limits in the companion app. Each day you keep them moves the streak up and pays 2 to 10 coins the next morning, with the most from day 14. A minute or more over drops the streak five days and pays nothing the next morning.

### Cats and shop

On a fresh save, name your kitten and choose from 12 coats, four body types, four ear shapes, five belly options, and two genders. The preview updates as you make each choice. Rename the selected cat under **Shop → Cats** for 35 coins. **Play** opens Bug Hunt, Fish Catch, Mouse Maze, Toy Tidy, Yarn Rally, and Treat Team. Both two-cat games let you pick a second cat and choose Easy, Normal, or Hard before starting. Hard Treat Team drops overlapping treats that need swaps between landings. Hard Yarn Rally keeps two balls in play. In Treat Team, tap to swap lanes so the fish cat and chicken cat get the right treats. Catch ten before three misses to earn four coins. A quick gold treat counts three and costs nothing to miss. In Yarn Rally, tap the receiving cat’s side when its mat lights up, and return the yarn eight times before three misses to earn four coins. After a win in either game, **Endless** carries on and speeds up until three misses. In Mouse Maze, tap or hold in the same row or column as the cat to walk through a dark maze that is new every time. The mouse moves only when the cat does. Follow its squeaks and paw prints, and corner it in a dead end. A firefly lights a large area for a while, and two cat doors lead to each other. Fewer steps earn more stars. In Toy Tidy, tap in the same row or column as the cat to push every toy onto a mat. It has 24 levels in four rooms, and each room adds something new. Boxes move one tile, yarn rolls until it bumps into something, and a toy mouse runs from the cat. Cushions stop yarn, toys slide across rugs, and only the cat fits through a cat door. Levels open in order, and you can skip one. Fewer moves earn more stars, and undo goes back up to 64 moves. The game says when a toy is stuck for good. Catching the mouse pays three coins. A level pays four coins the first time and one after that, plus five when a whole room has three stars. Bug Hunt pays a coin per three points (up to three coins). Every third quick catch in a row counts one extra, a gold butterfly counts three, and a bee costs a point and a short daze. Up to three bees fly around at once, so time your pounce. In Fish Catch, drag the cat to catch falling fish and dodge boots. A round pays one coin per star, up to three. Pink minnows are quick and count two, a gold fish counts three, and boots and jellyfish cost one. A clock bubble slows time, and six catches in a row start a fish rush. Wind and then a storm push everything sideways, and a gull steals fish on the way down. These two and the two-cat games keep your best score and give up to three stars. Reaching three stars the first time pays 5 coins. A meal costs five coins. Tap a Food, Play, Energy, or Love meter to see its percentage. Health percentage is always visible. Tap the wall light to brighten the current room or tap the window shade pull to gradually block daylight. Each room keeps its light and shade settings until reboot. Use **Shop → Room** to decorate the current room. Later pages have room color, a lamp, a picture, desk drawers, and several plant options. Use **Shop → Clothes** to dress the selected cat. **Cats** lists occupied and spare rooms. A red badge counts cats in other rooms that need care, and each room row shows the reason. Use **Arrange a visit** to pick a host room and guest. Either cat can use a furnished room’s perch or scratching post on its own. Tap a placed post to send the selected awake cat over and fulfill a play wish. Cats may ask to visit a specific cat. Put those two cats together to fulfill the wish. Pick **Brush**, **Laser**, **Feather**, or **Ball** in **Toys**. Drag the brush over the cat’s fur, wave the feather, or tap the floor to place or roll the ball. Watch for wishes in the room and fulfill them for Fun and affection. Repeated petting, brushing, or item use can make the cat jump away and ask for a break. Fast laser movements can also trigger this reaction. Ignoring a break makes the cat angry and costs more Love. Ball play only earns Love when you recently moved the ball for a cat that wants to play.

During visits, well-rested, well-fed cats are more likely to play. Hunger, tiredness, and a tense bond make squabbles more likely. Check gender, relationship scores, and partners on the cat's page under **Cats**. Use **Toys → Put the ball away** to clear it from the current room. Once the clock is set, two minutes without touch brings up a centered clock over the live room. Tap the clock at the top to bring it up right away, and tap the screen to go back.

In **Shop → Room**, select an item, drag it left or right in the room preview, then tap **Place**. Use **Remove** to store a placed item. Each room saves its own furniture positions. When cats visit, tap a name in the bottom strip to switch the selected cat.

In **Shop → Cats**, buy a spare room for 240 coins, then adopt a listed cat for 450 coins. The shelter shows three cats with distinct looks and listed genders and ages. Listings rotate daily. Kittens reach adulthood after about two weeks with synced Wi-Fi time, or two weeks of powered play offline. Adult cats of opposite genders can form permanent couples after friendly visits. Related cats cannot pair. Couples can have kittens if the eight-cat household has capacity. A newborn alternates daily between its parents’ rooms for its first week, then moves into its own reserved room. The cat's page lists spouses, parents, children, siblings, friends, and housemates. To permanently rehome a cat of any age, open **Shelter → Rehome** and confirm its name. At least one cat must stay.

A well-kept cat gets sick every two to three weeks, a neglected one sooner, and only one cat at a time. Tap **Check** and use the three tools to find the problem. Medicine costs 20 coins and takes two doses. Rest is free and takes four days. A sore paw left for a day needs a 55-coin vet visit, and the cat wears a cone until the next day. Wi-Fi time lets illness scheduling account for time with the device off. Without Wi-Fi time, care progresses during powered play.

Set drain and recovery independently in **Setup → Care difficulty**. See [Cat care and health rates](CAT_CARE.md) for exact stat changes, thresholds, and treatment rules.

### If something looks wrong
- **Wrong colours or inverted image**: install the firmware for the correct board and display controller.
- **Touch is off**: open **Setup → Calibrate touch**.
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

## 🔧 Checks

`cargo xtask` lists every command. Run `cargo xtask pre-commit` before committing: it formats the code, then runs what CI runs (generated files, tests, and lints for the app, simulator, and every board, where any warning fails). It needs the `esp` toolchain from `espup` and an Android NDK.

`cargo xtask deploy` builds the firmware and flashes it over USB, keeping saves and Wi-Fi.

## 📁 Project structure
```
firmware/rust/       Rust game and recovery firmware
firmware/rust/host/  Host tests and historical UI reference fixtures
xtask/              checks and builds (`cargo xtask`)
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
