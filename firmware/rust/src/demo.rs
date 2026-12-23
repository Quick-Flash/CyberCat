//! Shared gameplay UI on E32R24P.

use crate::{
    art::{self, CatPose, Eyes, pal, rgb},
    clock::Clock,
    gfx::{Datum, Font, Gfx, Pen, Sink, Strip, fill_pixels},
    panel::{HEIGHT, Panel, STRIP_ROWS, WIDTH},
    pet::Pet,
    save::{Household, Journal, WifiCredentials},
    sys,
    touch::{Calibration, EDGES, Point, SAMPLE},
    ui::{self, BacklightSettings, Request, Ui},
};
use core::cell::RefCell;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_hal::{
    Blocking,
    gpio::{DriveMode, Level, Output, OutputConfig},
    ledc::{
        LSGlobalClkSource, Ledc, LowSpeed,
        channel::{self, ChannelHW, ChannelIFace},
        timer::{self, TimerIFace},
    },
    peripherals::{FLASH, LEDC},
    time::Rate,
    uart::Uart,
};
use esp_println::println;

const CORNERS: [Point; 4] = [(16, 16), (223, 16), (16, 303), (223, 303)];
const NOMINAL: [Point; 4] = [(350, 3830), (3700, 3830), (350, 360), (3700, 360)];

#[esp_hal::ram(reclaimed)]
static mut STAGE: core::mem::MaybeUninit<[u8; ui::STRIP_BYTES]> = core::mem::MaybeUninit::uninit();

/// The UI draws menus directly and submits composited room and game strips.
struct Screen<'a>(&'a RefCell<Panel>);

impl Sink for Screen<'_> {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
        let mut panel = self.0.borrow_mut();
        let strip_rows = panel.pixels().len() / (w * 2);
        let first = strip_rows.min(h);
        fill_pixels(&mut panel.pixels()[..first * w * 2], color);
        for offset in (0..h).step_by(strip_rows) {
            panel.submit(x, w, y + offset, strip_rows.min(h - offset));
        }
    }

    fn blend(&mut self, _: i32, _: i32, _: i32, _: i32, _: u8, _: u32) {
        // Alpha effects are drawn into the compositing strip before submission.
        unreachable!("alpha fill on the panel");
    }

    fn image(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8], stride: usize) {
        let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
        let mut panel = self.0.borrow_mut();
        let strip_rows = panel.pixels().len() / (w * 2);
        for offset in (0..h).step_by(strip_rows) {
            let rows = strip_rows.min(h - offset);
            let target = panel.pixels();
            if stride == w {
                let from = offset * w * 2;
                let bytes = rows * w * 2;
                target[..bytes].copy_from_slice(&pixels[from..from + bytes]);
            } else {
                for row in 0..rows {
                    let from = (offset + row) * stride * 2;
                    let to = row * w * 2;
                    target[to..to + w * 2].copy_from_slice(&pixels[from..from + w * 2]);
                }
            }
            panel.submit(x, w, y + offset, rows);
        }
    }
    fn flush(&mut self) {
        self.0.borrow_mut().flush();
    }
}

// Only this task borrows the panel, so holding it across calibration's awaits is safe.
#[allow(clippy::await_holding_refcell_ref)]
#[embassy_executor::task]
pub async fn run(
    mut panel: Panel,
    pwm: LEDC<'static>,
    backlight: esp_hal::gpio::AnyPin<'static>,
    leds: [esp_hal::gpio::AnyPin<'static>; 3],
    flash: FLASH<'static>,
    mut serial: Uart<'static, Blocking>,
) {
    println!("Display worker on {:?}", esp_hal::system::Cpu::current());
    let flash = esp_hal::flash::Flash::new(flash, Default::default()).unwrap();
    let (mut journal, loaded, damaged) =
        Journal::open(flash).expect("flash room with partitions-room.csv");
    let mut saved_wifi = loaded.as_ref().map(|save| save.wifi).unwrap_or_default();
    let mut saved_networks = loaded
        .as_ref()
        .map(|save| save.networks)
        .unwrap_or_default();
    let new_token = crate::companion::initialize_pair_token(&mut saved_wifi);
    crate::radio::set_wifi_credentials(saved_wifi);
    crate::radio::set_wifi_networks(saved_networks);
    if damaged != 0 {
        println!("Pet journal ignored {damaged} unreadable records");
    }
    let [mut led_red, _led_green, _led_blue] =
        leds.map(|led| Output::new(led, Level::High, OutputConfig::default()));
    let mut ledc = Ledc::new(pwm);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut timer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    timer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty8Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_khz(12),
        })
        .unwrap();
    let mut channel = ledc.channel(channel::Number::Channel7, backlight);
    channel
        .configure(channel::config::Config {
            timer: &timer,
            duty_pct: 0,
            drive_mode: DriveMode::PushPull,
        })
        .unwrap();

    panel.init().await;
    panel.set_mhz(crate::board::DISPLAY_MHZ);
    channel.set_duty_hw(204);
    splash(&mut panel);
    Timer::after_millis(1500).await;
    let saved_corners = loaded.as_ref().and_then(|household| household.corners);
    let mut corners = match saved_corners {
        Some(points) if Calibration::from_corners(points).is_some() => Some(points),
        _ => calibrate(&mut panel).await,
    };
    let mut calibration = Calibration::from_corners(corners.unwrap_or(NOMINAL))
        .unwrap_or_else(|| Calibration::from_corners(NOMINAL).unwrap());

    let panel = RefCell::new(panel);
    let mut screen = Screen(&panel);
    let mut pet = Pet::new();
    pet.begin(loaded.as_ref().map(|save| save.house));
    let stage = unsafe {
        let storage = &raw mut STAGE;
        core::ptr::write_bytes((*storage).as_mut_ptr().cast::<u8>(), 0, ui::STRIP_BYTES);
        &mut *(*storage).as_mut_ptr()
    };
    let mut ui = Ui::new(&mut screen, stage, pet);
    if let Some(save) = &loaded {
        ui.load_settings(save.backlight, save.clock_12h);
    }
    ui.begin();
    println!(
        "Gameplay ready cats={} selected={} age={} coins={} mode={:?}",
        ui.pet.count(),
        ui.pet.selected(),
        ui.pet.age_minutes(),
        ui.pet.coins(),
        ui.mode()
    );
    let mut previous_mode = ui.mode();
    let mut clock = Clock::default();
    let mut status_updated = Instant::now();
    let mut status_revision = u32::MAX;
    let mut device_id_bytes = [0; 12];
    let device_id = crate::companion::device_id(&mut device_id_bytes);
    #[cfg(not(feature = "board1"))]
    let mut raw = None;
    let mut persist = (corners.is_some() && corners != saved_corners) || new_token;
    let mut pending_save = None;
    let mut restart = Request::None;
    let mut recovery_requested = false;
    #[cfg(not(feature = "board1"))]
    let mut last_edge = Instant::now();
    let mut brightness = 204;

    loop {
        crate::companion::render_pending_preview(&ui.pet, ui.sulking());
        let now = Instant::now();
        let mut serial_bytes = [0; 32];
        let count = serial.read_buffered(&mut serial_bytes).unwrap_or_default();
        for &byte in &serial_bytes[..count] {
            if clock.receive(byte, now.as_secs()) {
                sys::set_clock(clock.unix(now.as_secs()).unwrap() as u32, now.as_secs());
                println!("[clock] set");
            }
        }
        #[cfg(feature = "board1")]
        let raw = panel.borrow_mut().sample_touch();
        #[cfg(not(feature = "board1"))]
        if let Ok(edge) = EDGES.try_receive() {
            last_edge = edge.at;
            raw = edge.raw;
        } else if raw.is_some()
            && let Some(sample) = SAMPLE.try_take().filter(|sample| sample.at >= last_edge)
        {
            raw = sample.raw;
        }

        ui.pet.update();
        if ui.pet.revision() != status_revision || now - status_updated >= Duration::from_secs(5) {
            status_revision = ui.pet.revision();
            status_updated = now;
            let mut ip_bytes = [0; 16];
            let ip_len = crate::companion::ip_address(&mut ip_bytes);
            let ip = core::str::from_utf8(&ip_bytes[..ip_len]).unwrap_or("");
            crate::companion::publish_status(
                &ui.pet,
                device_id,
                ip,
                sys::time(),
                crate::companion::phone_over_limit(sys::millis()),
                ui.sulk_seconds(sys::millis()),
            );
        }
        ui.update_wifi_setup(
            crate::radio::wifi_setup_active(),
            crate::radio::wifi_result(),
        );
        ui.update(raw.map(|point| {
            let (x, y) = calibration.map(point);
            (i32::from(x), i32::from(y))
        }));
        let request = core::mem::replace(&mut ui.request, Request::None);
        if let Some((config, networks)) = crate::radio::take_wifi_update() {
            saved_wifi = config;
            saved_networks = networks;
            persist = true;
        }
        match request {
            Request::RecalibrateTouch => {
                let result = {
                    let mut panel = panel.borrow_mut();
                    calibrate(&mut panel).await
                };
                if let Some(points) = result {
                    corners = Some(points);
                    calibration = Calibration::from_corners(points).unwrap();
                    persist = true;
                }
                #[cfg(not(feature = "board1"))]
                {
                    raw = None;
                    last_edge = Instant::now();
                }
                ui.redraw_after_calibration();
                panel.borrow_mut().flush();
            }
            Request::ConfigureWiFi => crate::radio::request_wifi_setup(),
            Request::CancelWiFiSetup => crate::radio::cancel_wifi_setup(),
            Request::ClearDeviceSettings | Request::Restart => {
                restart = request;
                persist |= request == Request::ClearDeviceSettings;
            }
            Request::None => {}
        }

        if crate::ota::RECOVERY_REQUESTED.swap(false, core::sync::atomic::Ordering::AcqRel) {
            recovery_requested = true;
            persist = true;
        }
        ui.pet.save_if_due();
        persist |= ui.pet.take_save().is_some() | core::mem::take(&mut ui.settings_changed);
        let clear = restart == Request::ClearDeviceSettings;
        if persist {
            pending_save = Some(Household {
                house: ui.pet.house,
                corners: if clear { None } else { corners },
                backlight: if clear {
                    BacklightSettings::default()
                } else {
                    ui.saved_backlight
                },
                clock_12h: !clear && ui.clock_12_hour,
                wifi: if clear {
                    WifiCredentials::default()
                } else {
                    saved_wifi
                },
                networks: if clear {
                    crate::save::WifiNetworks::default()
                } else {
                    saved_networks
                },
            });
            if clear {
                saved_wifi = WifiCredentials::default();
                saved_networks = crate::save::WifiNetworks::default();
                crate::radio::set_wifi_credentials(saved_wifi);
                crate::radio::set_wifi_networks(saved_networks);
            }
            persist = false;
        }
        if let Some(snapshot) = pending_save {
            match journal.save(snapshot) {
                Ok(sequence) => {
                    println!("Household saved seq={sequence}");
                    pending_save = None;
                }
                Err(error) => {
                    println!("Household save failed: {error:?}");
                    Timer::after_millis(250).await;
                }
            }
        }
        if pending_save.is_none()
            && let Some(request) = crate::recovery_update::REQUEST.try_take()
        {
            crate::recovery_update::install(&mut journal, request, ui.update_scratch()).await;
        }
        if pending_save.is_none() && recovery_requested {
            match journal.boot_recovery() {
                Ok(()) => esp_hal::system::software_reset(),
                Err(error) => {
                    println!("Cannot enter recovery: {error:?}");
                    recovery_requested = false;
                }
            }
        }
        if pending_save.is_none() && restart != Request::None {
            esp_hal::system::software_reset();
        }

        if previous_mode != ui.mode() {
            previous_mode = ui.mode();
            println!("Gameplay screen {previous_mode:?}");
        }
        led_red.set_level(if ui.led { Level::Low } else { Level::High });
        if brightness != ui.brightness {
            brightness = ui.brightness;
            channel.set_duty_hw(u32::from(brightness));
        }
        let after = Instant::now();
        let next_poll = (now + Duration::from_millis(4))
            .min(after + Duration::from_millis(ui.frame_poll_delay(after.as_millis() as u32)));
        Timer::at(next_poll.max(after + Duration::from_millis(1))).await;
    }
}

fn splash(panel: &mut Panel) {
    let pose = CatPose {
        eyes: Eyes::Happy,
        blush: true,
        ..CatPose::default()
    };
    for y in (0..HEIGHT).step_by(STRIP_ROWS) {
        let rows = STRIP_ROWS.min(HEIGHT - y);
        let mut strip = Strip {
            pixels: panel.pixels(),
            width: WIDTH as i32,
            top: y as i32,
        };
        let mut gfx = Gfx::new(Pen::new(WIDTH as i32, HEIGHT as i32), &mut strip);
        gfx.set_clip_rect(0, y as i32, WIDTH as i32, rows as i32);
        gfx.fill_screen(rgb(200, 187, 208));
        art::draw_cat_sitting(&mut gfx, WIDTH as i32 / 2, 190, &pose);
        gfx.set_text_datum(Datum::MiddleCenter);
        gfx.set_text_color(pal::INK);
        gfx.set_font(Font::SansBold18);
        gfx.draw_string("CyberCat", WIDTH as i32 / 2, 230);
        gfx.set_font(Font::Font2);
        gfx.set_text_color(rgb(86, 74, 102));
        gfx.draw_string(
            concat!("v", env!("CARGO_PKG_VERSION")),
            WIDTH as i32 / 2,
            262,
        );
        panel.submit(0, WIDTH, y, rows);
    }
    panel.flush();
}

async fn calibrate(panel: &mut Panel) -> Option<[(i16, i16); 4]> {
    let mut points = [(0, 0); 4];
    for (index, target) in CORNERS.into_iter().enumerate() {
        for y in (0..HEIGHT).step_by(STRIP_ROWS) {
            let rows = STRIP_ROWS.min(HEIGHT - y);
            let strip = Strip {
                pixels: panel.pixels(),
                width: WIDTH as i32,
                top: y as i32,
            };
            let mut strip = strip;
            let mut gfx = Gfx::new(Pen::new(WIDTH as i32, HEIGHT as i32), &mut strip);
            gfx.set_clip_rect(0, y as i32, WIDTH as i32, rows as i32);
            gfx.fill_screen(0);
            let (x, y_target) = (i32::from(target.0), i32::from(target.1));
            gfx.draw_ellipse(x, y_target, 8, 8, 0xffff);
            gfx.draw_fast_hline(x - 12, y_target, 25, 0xffff);
            gfx.draw_fast_vline(x, y_target - 12, 25, 0xffff);
            panel.submit(0, WIDTH, y, rows);
        }
        panel.flush();
        SAMPLE.reset();
        while EDGES.try_receive().is_ok() {}
        #[cfg(feature = "board1")]
        let raw = with_timeout(Duration::from_secs(12), async {
            let mut held = None;
            loop {
                match panel.sample_touch() {
                    Some(point) => held = Some(point),
                    None if held.is_some() => break held.unwrap(),
                    None => {}
                }
                Timer::after_millis(4).await;
            }
        })
        .await
        .ok()?;
        #[cfg(not(feature = "board1"))]
        let raw = with_timeout(Duration::from_secs(12), async {
            let mut held = None;
            loop {
                match EDGES.receive().await.raw {
                    Some(point) => held = Some(point),
                    None if held.is_some() => {
                        break SAMPLE
                            .try_take()
                            .and_then(|sample| sample.raw)
                            .or(held)
                            .unwrap();
                    }
                    None => {}
                }
            }
        })
        .await
        .ok()?;
        println!("calibration corner {} raw {},{}", index + 1, raw.0, raw.1);
        points[index] = raw;
    }
    let calibration = Calibration::from_corners(points);
    println!(
        "touch calibration {}",
        if calibration.is_some() {
            "accepted"
        } else {
            "invalid"
        }
    );
    calibration.map(|_| points)
}
