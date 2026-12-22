# CyberCat Rust firmware

CyberCat game and recovery firmware for original dual-core ESP32, revision v3.0 or later. One forked Embassy worker runs on each core. The UART probe starts a task on PRO, resumes it on APP, and wakes the PRO diagnostic with the result. See the [port plan](../../RUST_FIRMWARE_PLAN.md) for remaining milestones.

The vendored executor comes from Kameno checkout `00ce319e370d6d08536a8d9312d85f1f7638b24a`. The ESP32 adaptation maps its RAM functions to `.rwtext` for the Xtensa linker, retires the old poll before making a slot reusable, and resets affinity for each new task in that slot. The platform code uses software interrupts 2 and 3 for worker wakes and leaves interrupts 0 and 1 available to `esp-hal`. The default build binds the TIMG0 timer 0 Embassy alarm on PRO. Both cores can schedule deadlines.

## Build and install

Use the [signed release build instructions](../../README.md#build-rust-firmware) to build game and recovery images for supported boards. The combined USB image includes the OTA partition table. Back up the entire 4 MiB flash before initial installation. Keep backups private because they can contain Wi-Fi credentials and household data.

## Diagnostic boot image

Install the ESP32 toolchain with `espup install --targets esp32 --toolchain-version 1.100.0.0` and source the export script printed by espup. The default Cargo feature set builds the scheduler diagnostic for development.

```sh
cd firmware/rust
cargo +esp build --release --locked
```

Expected diagnostic serial output at 115200 baud includes `CyberCat Embassy cross-core wake and migration OK` and `CyberCat Embassy 1024 cross-core wake round trips OK`.

## Scheduler workload

The probe also checks a timer after migration and compares two synthetic RGB565 jobs with one application worker and with both workers. It reports per-core row counts, time spent in the idle path, maximum individual task poll and scheduler batch durations, timer lateness, missed deadlines, migrations, and steals. Build with `--features scheduler-soak` for three passes that take about one minute. A successful run prints `Scheduler workload outputs match with one and two workers (3 passes)`.

## Radio and DMA coexistence

Build with `--features radio-probe,scheduler-soak` to run the same workload with passive Wi-Fi scans, non-connectable BLE advertisements named `CyberCat SMP`, and 40 MHz SPI2 DMA. The DMA probe keeps display and touch chip selects inactive. It exercises the display bus and transfer-complete interrupts while panel setup remains in Phase 3.

The radio build runs the two Embassy workers as RTOS threads. Software IRQs 2 and 3 release their respective wake semaphores, so a sleeping Embassy worker gives CPU time to the preemptive radio scheduler. The Embassy alarm uses TIMG0 timer 0 on APP in this build, and the RTOS uses TIMG1 timer 0. In the diagnostic build, radio initializes on PRO to establish interrupt routing and remains on its startup core. The SPI DMA driver is non-`Send` on this HAL, so its owner stays on PRO. The DMA probe receives the latest rendered row through a single-slot signal.

The final summary includes sampled radio heap, DMA and scan counts, and per-worker stack watermarks. Stack measurements cover worker execution from the point each stack is painted and reserve space for the HAL guard and active Xtensa frames. They exclude ESP startup before worker entry and other RTOS threads.

## E32R24P interactive room

The release script builds this configuration with `room-e32r24p` and the OTA partition table. For direct USB installation, use its `install-board3.bin` image.

This selects the E32R24P ST7789 panel at 80 MHz and its dedicated SPI3 touch bus. The UI composites into a 240 × 40 RGB565 strip while SPI2 DMA transfers the previous strip from a second buffer. Active animation targets 60 FPS. E32R24P release images use 80 MHz QIO flash and 80 MHz display SPI.

The display stays on PRO and the Wi-Fi/BLE task initializes on APP. The vendored `esp-radio` 1.0.0-rc.0 patch selects the ESP32 native BLE controller core from the initializing CPU and places unspecified Wi-Fi driver jobs on their creating CPU. Touch uses blocking SPI3 and releases its scheduler boot pin after initialization. The two work-stealing Embassy workers can then schedule touch on either core.

Lift after each calibration cross. Reopen calibration from **Setup**. Name the first cat, choose its appearance, and tap **Start**. Fresh households start with zero coins. **Play** opens all six games. **Cats**, **Toys**, **Shop** and **Setup** open the other screens. Earn coins to buy decor, outfits, or a spare room for adoption. Add `test-build` for temporary stats, illness, and family controls.

The 64 KiB journal stores up to 32 2 KiB full-household records across sixteen flash sectors, spreading erase wear and retaining older save states. Records include cats, relationships, purchases, room customization, care settings, clock format, brightness, touch calibration, pairing, and saved Wi-Fi networks. It reads legacy single-cat Rust records. Flash the older Rust app together with its saved partition backup if rolling back to that save format.

Send `T` followed by ten Unix timestamp digits and a newline over UART at 115200 to sync time. Night brightness and overnight simulation use the UTC offset sent by the companion app, or Mountain time with daylight saving until then. Backlight previews commit on **Save & Back**.

Run host checks from `firmware/rust`. The drawing comparison uses LovyanGFX 1.3.1 under `build/hostref` at the repository root. See `host/ref/build.sh` for its source location. `host/ui_compare.sh` and `host/ui` compare against the old Arduino screens, which the current layout no longer matches.

```sh
cargo +stable test --manifest-path host/sim/Cargo.toml
host/gfx_compare.sh
```

The room build includes Wi-Fi setup, saved networks, DHCP, SNTP, local status and portraits, mDNS, and the companion BLE service. Open **Setup → Set up Wi-Fi** to pair or change networks. The optional non-room `radio-probe` runs passive Wi-Fi scans and a diagnostic BLE advertisement named `CyberCat SMP`. See the port plan for remaining hardware checks.
