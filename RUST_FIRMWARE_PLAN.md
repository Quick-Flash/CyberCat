# CyberCat Rust firmware port

Historical port plan and validation record. CyberCat 1.0.0 uses Rust for game and recovery firmware. See [OTA update plan](OTA_UPDATE_PLAN.md) for active release validation. Original port goal was feature parity on supported boards with smaller app images, lower peak internal RAM use, and equal or better responsiveness under matching workloads.

## Current status and next milestone

- [x] Separate [Rust build](firmware/rust/README.md), pinned dependencies, and flash and rollback instructions.
- [x] Original ESP32 v3.1 detected on connected board. Flash size is 4 MiB. Full pre-port flash backup was saved locally; it contains private device state.
- [x] Forked Embassy verified on both cores. Hardware checks cover task migration, timer delivery, 1,024 cross-core wake round trips, and three single-worker versus shared-worker workload comparisons with concurrent Wi-Fi, BLE, and display SPI DMA. Gameplay and equivalent-feature footprint comparisons remain pending.
- [x] Phase 3 verified on E32R24P. The screen shows the ported daytime room with an animated ginger kitten. Calibrated touch tracks during DMA redraw while Wi-Fi scans and a BLE link run.
- [x] Phase 4 verified on E32R24P with one-cat care and native saves.
- [x] **Phase 5 complete** E32R24P runs shared Rust gameplay UI, full household saves, and all six minigames. Host traces and a full board playthrough cover advertised gameplay actions.
- [ ] **Next** Finish Phase 6 hardware checks: validate same-IP re-pairing with the updated APK, saved-network failover, authenticated actions, and latency under concurrent radio/display load.

Stages below group dependencies. Arduino baseline capture, host-side pet logic, and native Rust save encoding can advance alongside board bring-up.

## 1. Build, flash, and measure Arduino baseline

1. Identify board model, panel controller, flash size, and silicon revision. Read physical board marking or known working Arduino build configuration. ESP32 chip revision alone leaves panel selection unresolved.
2. Record git revision, board selection, feature flags, toolchain, and partition layout for each reference run. Use `firmware/build.sh` for release-like Arduino measurements. Instrument only builds needed to collect missing numbers, and use matching instrumentation in Rust.
3. Capture the release app image size and usable app slot size separately. Record static RAM from linker output and measure runtime internal heap, largest free block, minimum free heap, task stack use, and DMA buffer sizes. Include allocation failures and resets. Count the second core stack in Rust.
4. Use the same board, CPU and SPI clocks, brightness, household fixture, radio state, and input sequence in paired runs. Take multiple runs and keep sample count, median, p95, worst stall, and raw logs. Avoid logging inside frame timing or IRQ paths. Use GPIO timestamps or a camera when measuring actual touch-to-visible latency.
5. Capture a reference run for cold boot, idle room, active room, busiest minigame, save/reload, Wi-Fi setup/reconnect, BLE connected, and companion preview while playing. Preserve a test household separately from daily-use data.
6. Keep development outputs clearly labeled by firmware and board. Leave normal web-flasher releases on their existing path until opt-in release checks pass. Record partition changes before flashing new layouts and verify rollback on a test image.

**Exit check** Arduino and Rust boots are reproducible, rollback is documented, and baseline logs identify firmware and board. Feature-level comparisons can be added as matching Rust features land.

## 2. Make both cores available to application work

### Implementation and evidence

- [x] One worker per core with a compile-time `Send` check for probe jobs. The directed wake diagnostics stay on their respective workers to exercise both directions. Software IRQ 2 targets PRO, software IRQ 3 targets APP. The TIMG0 timer 0 alarm serves timers scheduled from either worker.
- [x] Embassy clock and deadlines on ESP32. The migrated probe scheduled a timer on APP and resumed on PRO. The timer driver serializes updates to the integrated queue and comparator in the same cross-core critical section.
- [x] Compare one worker with both workers on identical synthetic RGB565 row jobs. Three pairs completed 26,880 rows in about 63 seconds with matching per-job hashes and zero missed 5 ms deadlines. First pair took 31,464 µs for the pinned burst and 15,806 µs for the shared burst, with worst wake lateness of 212 µs and 77 µs respectively. These are CPU-only diagnostic measurements. The first soak exposed stale affinity in reused Embassy task slots. Resetting the initial pin on each spawn let all three pinned runs stay on PRO while the shared runs used both cores.
- [x] Measure stack high-water marks for both workers. The final coexistence run reported PRO 2,560/10,992 bytes and APP 2,384/4,096 bytes, covering worker execution after stack paint. The probe reports individual task polls and executor batches separately.
- [x] Verify simultaneous Wi-Fi scans, BLE advertising, and display SPI DMA. Host observed the BLE advertisement. The final three-pass soak matched hashes for 26,880 rendered rows and logged zero missed renderer deadlines in either mode. First burst took 11.51 ms pinned and 5.39 ms shared. The 575,232-byte diagnostic image completed 18 Wi-Fi scans during measurement and 13,355 DMA strips, including 777 rendered-row updates. DMA completions were PRO 2,466 and APP 10,889. Minimum sampled radio heap free was 9,336 bytes.
- [x] Audit DMA completion and IRQ routing under radio load. DMA submit-to-resume peaked at 49.80 ms overall and 5.67 ms during measurement, with two transfers over the 5 ms submission period. Transfers completed without timeouts. Chip selects stayed inactive, so Phase 3 still needs real panel redraw and touch timing.
- [x] Verify fork task-slot reuse. Restore boot affinity on each spawn and keep storage claimed until the old poll retires. Host tests cover late, duplicate, and competing wakes. The ESP32 soak exercises repeated pinned and migratable use of the same pool.

### Work and exit checks

1. Retain one Embassy worker per physical core. Let each `Send` application task release the fork's initial boot pin once its future has been checked for safe migration. Use a compile-time `Send` check at the spawn boundary. Keep non-`Send` state inside the peripheral owner that requires it.
2. Give UI state, pet state, and each SPI bus a logical owner. A task may retain exclusive ownership across polls and still move between cores when its state and driver permit it. Pin only for demonstrated HAL, peripheral, interrupt, or radio constraints. Document each pin and remove it when that constraint is resolved.
3. Preserve the ESP32 wait/wake handshake in [executor.rs](firmware/rust/src/executor.rs). Exercise both directions with ready work before sleep, wakes while asleep, simultaneous wakes, and repeated wakes between idle transitions. Verify timeouts and timer delivery after migration.
4. Integrate a monotonic timer source and Embassy time driver compatible with the fork. Audit ISR affinity, timer queue access, and the lock scope before introducing timed application tasks. Check periodic intervals and wake jitter while both workers have runnable tasks.
5. Add temporary counters for migrations, steals, idle time, maximum poll duration, stack high-water marks, and missed deadlines. Run idle, burst, and sustained workloads. Repeat with DMA and concurrent radio traffic as they land. Measure idle overhead so a higher core utilization number cannot mask extra busy waiting.
6. Start with independent jobs on the two workers. Candidate work includes preparing a render strip while DMA transfers the previous one, encoding a companion preview from an owned snapshot, and applying pet ticks independently of radio callbacks. Use bounded queues and coalesce stale frame/status requests. Keep client-visible actions ordered and lossless.
7. Compare the same workload with one application worker and with both workers. Split rendering further only when CPU drawing limits frame time and measured latency gains justify added buffers and synchronization. Keep SPI submission ordered through its bus owner.

**Exit check** Both workers run useful application work, timed tasks resume correctly after migration, and soak logs show no lost wakeups, stalls, stack faults, or data corruption. Hardware-required pinning is listed by task or IRQ. Repeat after enabling Wi-Fi and BLE.

### Probe ownership and interrupt routing

| Work or peripheral | Owner and affinity |
| --- | --- |
| Embassy workers | One worker per physical core. Software IRQ 2 wakes PRO and software IRQ 3 wakes APP. |
| Embassy timer | Shared integrated queue behind one cross-core critical section. TIMG0 timer 0 IRQ binds to PRO for the standalone build and APP for the radio build. The radio RTOS uses TIMG1 timer 0. |
| Directed wake probe | PRO initiator and APP responder stay on different cores to verify wake routing. Synthetic renderer tasks release their boot pins in shared mode. |
| SPI2, DMA buffer, and chip selects | One DMA task owns all three. The Xtensa HAL DMA handle is non-`Send`, so it stays on PRO, where its IRQs are installed. The renderer can publish rows through a one-slot signal and cannot overwrite an active transfer. |
| Wi-Fi and BLE | One probe task initializes both radios on PRO, then releases its boot pin. The underlying radio RTOS and interrupt bindings remain in place as the task scans from either worker. |

Use the same logical ownership when adding application UI and pet state. Keep save and radio callbacks from mutating those states directly.

## 3. Bring up display, touch, and one animated room

Use [config.h](firmware/rust/host/ref/legacy/config.h) and [display.h](https://github.com/Quick-Flash/CyberCat/blob/34e0cdd/firmware/CyberCat/display.h) as Arduino reference.

| Board | Panel | Touch SPI | Backlight GPIO | Arduino LCD write clock |
| --- | --- | --- | --- | --- |
| CYD 2.4-inch | ST7789 or ILI9341 variant | Shared SPI2 | 27 | 40 MHz |
| CYD 2.8-inch | ILI9341 | Dedicated SPI3 | 21 | 40 MHz |
| E32R24P | ST7789, inversion enabled | Dedicated SPI3 | 21 | 80 MHz |

### E32R24P evidence

- Board 3 identified by matching the pre-port ESP32 flash image byte for byte to the saved Arduino app built with `CYBERCAT_BOARD=3`. Rust uses ST7789, Arduino portrait rotation and inversion, 12 kHz backlight PWM, and XPT2046 sampling at 1 MHz on SPI3.
- Physical screen confirmed by user with the ported artwork. GRAM readback returned zeros, so hardware visual confirmation is the evidence for colors and orientation. The starter scene uses Arduino geometry and palette for the daytime room, ginger kitten, and walking gait. Fixed pet stats and buttons are visual fixtures until the game rules land.
- Four physical corner taps accepted in order and serial logs captured releases, repeated taps and sustained drags during animation. Calibration uses medians and rejects misordered corners. Calibration lives in RAM for this phase.
- Radio-enabled color bars took 75.81 ms at 20 MHz with 12-row strips, 60.83 ms at 40 MHz with 4 rows, 43.22 ms at 40 MHz with 12 rows, and 26.10 ms at 80 MHz with 12 rows. The interactive room uses 40 MHz. One 12-row DMA strip reserves 5,760 bytes for pixel data. Renderer and DMA take turns owning the same buffer.
- Host checked full-frame, 4-, 12-, and 24-row renders and a cropped dirty rectangle against the same pixels for four fixed scenes. Color bars, calibration, and two room poses are under `build/firmware/phase3/`.
- Under real BLE connection, the host and firmware confirmed link state and Wi-Fi scan count advanced from 10 to 11 during the drag. Connected samples measured 25.07–39.91 ms p95 in 32-sample windows from input sample to completed SPI redraw. Logged dirty updates transferred 7,623–9,387 pixels versus 76,800 for a whole screen. The room probe image was 623,408 bytes, its PRO worker stack reached 4,176 of 10,032 bytes, and the radio heap had at least 7,288 bytes free at sample points. These figures cover the diagnostic scene and radio workload. Visible latency also includes panel scanout.
- SPI3 and SPI2 can run concurrently on this board. The shared-SPI CYD variant requires its own board selection and physical bus verification.

1. Add explicit board selection once confirmed. Port panel reset/init, rotation, address window, color order, inversion, and backlight PWM. Start with conservative SPI timing and verify panel output before benchmarking at Arduino clock. Draw filled red, green, blue, white, and black regions plus edge markers.
2. Read XPT2046 raw axes and press/release at 1 MHz. Port four-corner calibration, axis transforms, sample filtering, and click/drag behavior. Show a movable crosshair and check corners, center, edges, held touch, and release. Persist calibration in Rust storage when Phase 4 lands.
3. Run SPI DMA for RGB565 strips. Initial Arduino reference uses two 240 × 50 strips totaling 48,000 bytes. Check buffer lifetime, alignment, addressability, and byte order. Reuse a buffer only once DMA finishes with it. Measure smaller strip sizes across draw time, transfer time, memory, and touch latency.
4. On shared SPI2, complete LCD transactions before switching device, clock, and chip select for touch. Give touch service between strips a bounded interval during full redraws. Verify that the first LCD write after touch restores its settings. On dedicated SPI3, measure touch during concurrent transfers.
5. Port room palette, cat drawing, movement, animation timing, and dirty regions from [art.cpp](firmware/rust/host/ref/legacy/art.cpp) and [ui.cpp](firmware/rust/host/ref/legacy/ui.cpp). Start with one static room and a moving cat. Capture reference screenshots at fixed poses to check color and placement.
6. Record full and partial redraw time, pixels transferred, DMA wait, p95 touch response, and memory. Exercise repeated taps and drags while redrawing. Repeat with Wi-Fi traffic and BLE connected after radio bring-up.

**Exit check** Confirmed board shows correct colors and orientation, tracks touch during DMA, and runs an animated room scene with measured timing. Shared SPI support gets its own board verification.

## 4. Port pet state and native saves

1. Keep game rules independent of HAL. Read [pet.h](firmware/rust/host/ref/legacy/pet.h) and [pet.cpp](firmware/rust/host/ref/legacy/pet.cpp) before choosing Rust types, integer widths, bounds, and time units. Pass time and controlled random input into state transitions. Keep drawing and radio callbacks outside pet mutation.
2. Implement one cat and essential actions in order. New profile, food, mood, play, sleep, clock advancement, save, reload. Compare against Arduino using deterministic action sequences, timestamps, random draws, and expected stats.
3. Start with a fresh household on first Rust boot. Use a versioned native save format with explicit field widths. Arduino save compatibility and data migration are outside the port scope.
4. Verify native save/load across reboot and power loss at write boundaries. Report unreadable records and retain the last valid Rust household when available.

**Verified** E32R24P v3.1 started with a fresh profile. Touch created a test profile and exercised Feed, Play, Sleep, and Wake. The board advanced to age 1 and saved on Wake. After injecting a newer record without its commit marker into the empty spare sector, reboot reported one unreadable record and loaded the committed test save at age 1, food 970, and 48 coins. Host comparison matched 100 Arduino state snapshots with fixed timestamps and random draws. Simulated NOR flash recovered across 4,224 interruption points in erase, write, and commit, and rejected a CRC-corrupt record.

**Exit check** First boot creates a fresh household. One cat can be played, saved, and reloaded, and an interrupted write preserves the last valid Rust save.

## 5. Restore daily gameplay incrementally

| Slice | Scope | Check against Arduino |
| --- | --- | --- |
| Care and settings | Aging, health, sleep, clocks, backlight schedules, naming, reset prompts, test controls | State changes, timing, confirmation behavior, settings persistence |
| Household | Rooms, invitations, adoption, rehoming, relationships, families | Capacity limits, action order, edge cases, save/reload |
| Shop and customization | Inventory, purchases, prices, furniture placement, outfits, painting | Balances, unlocks, placement, rendered appearance |
| Minigames | Bug Hunt, Fish Catch, Maze, Toy Puzzle, Yarn Rally, Treat Team | Controls, timers, scoring, rewards, and frame times for each game |

Land one playable slice at a time. Use Luna for source mapping, mechanical translation, and review. Compare deterministic cases on host and flash each hardware-facing slice. Include unusual input sequences such as press and drag out, rapid screen changes, reset cancellation, and timer expiry during animation.

**Care difficulty** Rust uses the Arduino drain and recovery tables for both timed simulation and care actions. Host comparison matched 2,475 Arduino snapshots across all 25 setting combinations. Unit tests cover action rounding, fractional minute rates, and Rust save v1 defaults and v2 round trips. E32R24P loaded its existing Rust profile. Touch selected 100% drain and 50% recovery, the profile loaded after reboot, and flash readback confirmed both selections in the newest CRC-valid record. Care now opens through Settings. Later host traces cover the remaining gameplay settings rows.

**Clock and brightness** Rust accepts Arduino's USB timestamp command and uses Mountain time with daylight saving for overnight sleep. E32R24P accepted an in-range timestamp and rejected an out-of-range one. Idle and sleep dimming use the Arduino thresholds and fade steps. Host tests cover USB parsing, both daylight-saving transitions, and dimming thresholds. Settings adds Arduino day and night brightness controls, half-hour schedule boundaries, previews, and clock format. Touch saved 75% day brightness, 25% night brightness, and a 22:00–07:00 schedule. CRC-valid flash readback confirmed all values. Host tests cover midnight rollover, equal start and end, percentage clamps, half-hour wrap, preview selection, dimming, and v3 save compatibility. Later host traces cover clock screens and offline aging.

**Gameplay integration** E32R24P now runs the same Rust UI as the Arduino comparison harness. Native v4 records keep all cats, household relationships, purchases, room placement, outfits, paint, care, clock, backlight, and calibration. The journal reads previous Rust single-cat saves. An isolated board replay bought a laser, placed a perch, painted a room, bought an outfit, and adopted a second cat. It saved through sequence 8, including sector rotation, and reboot loaded two cats and 167 coins. Changes made in test mode disappeared on reboot.

**Display timing** Sprite strips now overlap DMA at the Arduino board clock of 80 MHz. APP owns the SPI3 touch sampler so PRO render polls cannot delay pen-edge detection. On E32R24P, 40 MHz and 80 MHz transfers averaged 21.8 ms and 12.2 ms before overlap. Rendering averaged 22.2 ms. Skipping square roots outside antialiased edges saved about 0.3 ms across 20 room frames. Both firmware replays timed UI updates that took over 5 ms, with Wi-Fi and BLE idle. Random draws and starting save contents differed, and board-game samples include level transitions. Frame timing parity remains open. The user reported no blackout while playing on the 80 MHz build. The speed-optimized Rust build grew from 346,672 to 529,984 bytes and regressed Bug Hunt and room timings, so the firmware keeps size optimization.

| Game | Arduino p95 update | Rust p95 update |
| --- | ---: | ---: |
| Bug Hunt | 20 ms (498 updates) | 32 ms (487 updates) |
| Fish Catch | 14 ms (828 updates) | 23 ms (774 updates) |
| Mouse Maze | 47 ms (1 update) | 49 ms (6 updates) |
| Toy Tidy | 32 ms (9 updates) | 48 ms (8 updates) |
| Yarn Rally | 19 ms (183 updates) | 31 ms (173 updates) |
| Treat Team | 19 ms (221 updates) | 29 ms (226 updates) |

**Bench storage** Rust replays used spare flash sectors. The Arduino benchmark intended to move its NVS, but espflash inferred a partition-table address from the first listed partition, and Arduino booted using the existing NVS. That benchmark changed the legacy Arduino household on the test board. The full pre-port backup remains available. The normal Rust build and its original journal were restored afterward.

**Strip clipping** The E32R24P release with off-strip ellipse and triangle rejection flashed and reached Play with the existing household. Host screenshots and LovyanGFX comparisons still match. A spare-sector replay reached all six minigames and reloaded two cats with 167 coins. Rust p95 update buckets were 33, 22, 48, 49, 30, and 29 ms respectively in table order. These results show no consistent timing gain over the previous run. The user later confirmed the 80 MHz panel stayed visible during play.

**Larger strips** The 68-row buffers cut a stage draw from four strips to three and use 17,280 more bytes across the two buffers. The spare-sector E32R24P replay measured Rust p95 buckets of 28, 19, 43, 41, 26, and 25 ms in table order. Maze had one timed update. All eight host traces still match.

**Circle and triangle clipping** A repeat on spare sectors measured Rust p95 buckets of 28, 19, 42, 40, 26, and 24 ms in table order. Maze had one timed update. The test household reloaded two cats with 167 coins. Host output still matches Arduino.

**Latest board replay** The normal size-optimized build passed a fresh spare-sector replay through all six minigames and rebooted into the original two-cat, 167-coin save. Rust p95 buckets were 27 ms Bug Hunt (485 updates), 19 ms Fish Catch (785), 42 ms Maze (7), 39 ms Toy Puzzle (6), 26 ms Yarn Rally (175), and 26 ms Treat Team (225). Results track prior Rust run within 2 ms; small Maze and Toy Puzzle samples remain noisy. This replay did not provide a paired Arduino run, so it does not establish timing parity. Max update stalls reached 48 ms in Yarn Rally and Treat Team. No blackout occurred. The normal firmware and `cat_save` offset `0x3e0000` were restored after replay.

**Math benchmark** Paired Rust replays used same scripted actions and fixed test RNG. Bounded Supren polynomial trig with long-angle fallback measured p95 buckets of 22/17/42/38/22/21 ms in game order, versus 28/19/46/39/25/24 ms for `libm`. Full Rust math with double-precision angle reduction measured 25/19/81/40/25/24 ms; Maze had one update in both runs, so that comparison is noisy. Full replacement saved 4,048 app bytes in the instrumented build. The full approximation is retained for that flash saving. Sine/cosine inputs exceed 100 radians during ordinary uptime, so final code reduces the full angle range instead of falling back. Accuracy sweep across wrapping millisecond phases measured maximum error 4.6e-6 against `libm`. Eight host traces remain pixel and state identical. Final E32R24P app has no runtime `libm` dependency; host tests use `libm` as reference.

**Current E32R24P footprint** The flashed release app is 316,096 bytes of a 3,997,696-byte app slot (7.91%). ELF `.data` is 8,852 bytes and `.bss` is 71,056 bytes, totaling 79,908 bytes of initialized/static RAM. APP's 4 KiB stack is included in `.bss`. Linker reserves 116,688 bytes for the PRO stack; gameplay stack high-water has not been measured. Normal gameplay build does not enable a heap allocator.

**Physical input** The normal build accepted four calibration corners, saved the result, and logged transitions through Shop, Stats, Toy Puzzle, and Maze during physical use. Final full-math release booted the existing one-cat, 25-coin profile from `cat_save` at `0x3e0000`.

**Host parity** Eight scripted comparisons match Arduino across 118 screenshots and 62 gameplay states. State checks include spare rooms, room assignment, paint, outfits, partners, and every pairwise bond. Minigame checkpoints compare scores, board position, completion, and duo game phase and misses. They cover paid rename, cancellation, and reload. A paid meal charged eight coins and persisted the updated stats. The eight traces also matched in a separate run with 2 ms host ticks before the paid meal checkpoints were added. They also exercise all six minigame wins or reward paths, furniture placement and drag-out, clock catch-up, health and test controls, shop prices, full household capacity, family creation, invitations, rehoming and reset cancellation, and save/reload. LovyanGFX comparison also matches 50 seeds of 60 drawing commands. The Rust codec tests cover old records, CRC, sequence wrap, and every interrupted-record byte boundary.

**Exit check** Every advertised action has a matched behavior check, including one full household playthrough and save/reload on hardware.

## 6. Restore radio and companion functions

**Rust implementation in progress** Wi-Fi station reconnect, DHCP, SNTP, explicit setup hotspot and credentials page, saved credentials, pairing, local status/actions/portrait stream, and BLE status/time/owed service are wired into room runtime. Host tests cover credential form parsing, BLE discovery, status schema, and exact 96×96 portrait pixels. Saved-network selection scans for the strongest known AP; failed joins now advance through saved networks instead of retrying one candidate. This failover change passes target check and is flashed on E32R24P. After reboot, the board served `/status` at the board’s LAN address with HTTP 200 in 0.41 s; the connected Android app also fetched status before the reflash. Portrait returned HTTP 200 and 18,432 bytes, taking 2.43 s on repeat and 5.82 s on first request. Hardware failover across multiple networks remains unmeasured. A phone Wi-Fi-off trial reached BLE fallback, but Android GATT connect timed out. The Arduino MQTT/TLS publisher is compile-time opt-in and disabled by `firmware/build.sh`, so MQTT is outside default Phase 6 parity. The E32R24P now passes live BLE discovery and long reads on Linux and two consecutive scan/connect/read cycles on Pixel 9 using the companion's BLE code. The Rust controller keeps the Arduino-compatible device ID and derives a different BLE address, requiring re-pairing of previously cached addresses. The notification CCCD is attached to the changed characteristic. Local hostname resolution and HTTP service discovery pass with mDNS. Complete 18,432-byte portraits transferred in 4.59 s and 6.92 s before the final heap increase. The normal firmware now reuses the idle setup listener for a second station connection and guards the full portrait stream. Final simultaneous status and portrait requests succeeded in 0.66 s and 6.34 s. A request arriving immediately after another status request was still refused while both sockets were busy; latency parity remains open. The companion portrait deadline is extended to 20 s. Setup AP association and DHCP succeeded on Pixel after increasing reclaimed radio heap to 72 KiB, limiting the AP to one client, and deferring the STA join until credential submission. The phone's VPN initially prevented setup HTTP binding (EPERM). With VPN paused, the existing Android app completed /pair, /wifisave, /wifi-result, BLE discovery, and the board returned to its saved home network. The app retained the previous identity when re-pairing to the same IP, so the companion pairing code now explicitly saves the new ID and target. The updated APK was installed on Pixel 9 without clearing app data. Connecting through the explicit port refreshed the previous cached identity. The companion displayed Connected over Wi-Fi, switched to Connected over Bluetooth with phone Wi-Fi disabled, then returned automatically to Wi-Fi after it was re-enabled. This final normal E32R24P app image is 957,712 bytes (23.96% of the app slot). A normal firmware reboot retained Wi-Fi and the household. The unauthenticated /limit test returned HTTP 403. Setup status and timeout are displayed on the device. The 72 KiB heap leaves about 19 KiB free after station join and 11 KiB after AP+station join. Authenticated actions, multiple network failover, and radio/display coexistence measurements remain open; this phase is not complete.

1. Run an early original-ESP32 radio coexistence probe while the UI port is still small. Bring up Wi-Fi station and BLE advertising together, connect to both on lab fixtures, and measure internal heap, largest free block, IRQ behavior, and scheduler progress during DMA. Record any affinity requirements imposed by the radio stack.
2. Port Wi-Fi setup, stored networks, reconnect, SNTP, and provisioning timeout behavior from [CyberCat.ino](https://github.com/Quick-Flash/CyberCat/blob/34e0cdd/firmware/CyberCat/CyberCat.ino). Exercise wrong credentials, unavailable network, reconnect, and reboot while radio traffic is active.
3. Match the companion BLE service as currently implemented in [ble_status.cpp](https://github.com/Quick-Flash/CyberCat/blob/34e0cdd/firmware/CyberCat/ble_status.cpp). Preserve UUIDs, read/write/notify properties, cursor and chunk behavior, change notifications, and time and owed updates. Validate with the existing companion app across disconnects and reconnects.
4. Match [local_status.cpp](https://github.com/Quick-Flash/CyberCat/blob/34e0cdd/firmware/CyberCat/local_status.cpp) for status, limit update, portrait output, and pairing. Snapshot the minimum render state needed for a preview. Encode outside UI mutation with bounded scratch space. Exercise a slow client, rapid requests, and cancellation without stalling touch or exhausting memory.
5. Optional only: if the Arduino reference build enables `CYBERCAT_MQTT_STATUS`, port TLS MQTT and match reconnect/publish behavior against [mqtt_status.cpp](https://github.com/Quick-Flash/CyberCat/blob/34e0cdd/firmware/CyberCat/mqtt_status.cpp). The normal `firmware/build.sh` build leaves MQTT disabled.
6. Rerun scheduler and display workloads with Wi-Fi and BLE actively in use. Compare results to the earlier radio coexistence probe and the Arduino control.

**RAM and display performance comparison** The same-feature Arduino E32R24P build (core 2.0.14, local status and BLE enabled, default build flags) produced a 1,377,392-byte application image and reports 73,288 bytes of globals. Its two dynamically allocated display strips add 48,000 bytes. Previous Arduino board logs report 77,920–85,956 bytes of free heap after startup. The Rust 16-row build shares one HTTP snapshot and reuses the portrait strip directly, freeing about 7.5 KiB of network scratch RAM. A temporary 8-row variant freed 14.75 KiB overall but increased on-board median full redraw from 107.5 ms to 148.5 ms even with clipping optimizations. Global `opt-level = 2` increased its app image to 1,116,800 bytes and redraw to 168.7 ms, so release retains size optimization. The final 16-row renderer clips off-strip glyph, shape and wide-line work, uses FIFO transfers for small SPI messages, caches panel address windows, and measured 75.9 ms median for twelve full redraws (29% faster than the original 16-row build). PRO worker stack peaked at 18,572 bytes in the measured startup/display/network workload. Reassigning 10 KiB of spare stack capacity plus 6 KiB from the shared buffers increased radio heap to 88 KiB while retaining a 31,840-byte PRO stack. The benchmark image reported 35,284 bytes of free heap after Wi-Fi join. The normal image is 947,792 bytes, reports 35,772 bytes free after Wi-Fi join, served status successfully, and returned a complete 18,432-byte portrait in 1.71 s. The Arduino and Rust heap figures use different allocator layouts and are not peak-equivalent measurements. The new graphics path matches old Rust output in 50 primitive scripts and all six release gameplay traces; reference comparison retains the pre-existing settings screenshot differences. Further sustained gameplay, provisioning and stack high-water checks remain needed.

**Exit check** Existing companion app can pair, connect, display status and portraits, and perform supported updates. Network setup, reconnect, and previews preserve the latency and RAM budgets.

## 7. Expand board coverage and promote release

1. Verify each claimed board and panel combination on hardware. Check cold boot, colors, orientation, touch across screen, brightness range, DMA under load, radio, save/reload, and rollback. Record the exact board and silicon revision with each result. Mark variants pending until tested.
2. Produce opt-in Rust binaries by explicit board choice. Publish matching build, flash, fresh-start, and firmware rollback instructions. Check image size against the actual app slot and preserve separate Arduino artifacts.
3. Run a parity checklist and soak on each advertised board. Include repeated sleep/wake, Wi-Fi and BLE reconnects, rapid touch, save/reload, full household, minigames, and repeated preview requests.
4. Compare Arduino and Rust with equal features. Require smaller app image and lower peak internal RAM use, with stack and DMA costs included. Require no decline in p95 frame time or p95 touch-to-visible latency in agreed scenarios. Check largest free block and worst stalls under load alongside averages.
5. Keep Arduino selectable. Make Rust default only after parity, performance, and rollback checks pass.

**Release record** Track firmware revision, board and panel, feature set, app bytes, RAM and stack figures, minimum heap and largest block, frame and touch timing, native save/load and soak results, and any unverified variants.
