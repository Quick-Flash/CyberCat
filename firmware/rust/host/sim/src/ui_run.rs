//! Runs the Rust UI from a script, with the commands of host/ref/ref.cpp.

use crate::gfx::{self, Sink, Strip};
use crate::pet::Pet;
use crate::save::{self, Household, Record};
use crate::sys;
use crate::ui::{self, BacklightSettings, Request, Ui};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

/// The whole screen in memory, shared so a shot can read it while the UI draws.
struct Screen(Rc<RefCell<Vec<u8>>>);

impl Sink for Screen {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        Strip {
            pixels: &mut self.0.borrow_mut(),
            width: 240,
            top: 0,
        }
        .fill(x, y, w, h, color);
    }
    fn blend(&mut self, _: i32, _: i32, _: i32, _: i32, _: u8, _: u32) {
        unreachable!("alpha fill on the panel");
    }
    fn image(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8], stride: usize) {
        Strip {
            pixels: &mut self.0.borrow_mut(),
            width: 240,
            top: 0,
        }
        .image(x, y, w, h, pixels, stride);
    }
}

/// What the device keeps in flash.
#[derive(Default)]
struct Flash {
    record: Option<[u8; save::SIZE]>,
}

struct Run {
    screen: Rc<RefCell<Vec<u8>>>,
    flash: Flash,
    ui: Ui<'static>,
    touch: Option<(i32, i32)>,
}

fn boot(screen: &Rc<RefCell<Vec<u8>>>, flash: &Flash) -> Ui<'static> {
    let sink: &'static mut Screen = Box::leak(Box::new(Screen(screen.clone())));
    let strip: &'static mut [u8] = Box::leak(vec![0u8; ui::STRIP_BYTES].into_boxed_slice());
    let mut pet = Pet::new();
    let saved = flash
        .record
        .as_ref()
        .map(|bytes| Record::decode(bytes).unwrap().household);
    pet.begin(saved.map(|save| save.house));
    let mut ui = Ui::new(sink, strip, pet);
    if let Some(save) = saved {
        ui.load_settings(save.backlight, save.clock_12h);
    }
    ui.begin();
    ui
}

impl Run {
    fn persist(&mut self, clear_settings: bool) {
        let save =
            self.ui.pet.take_save().is_some() | core::mem::take(&mut self.ui.settings_changed);
        if save || clear_settings {
            self.flash.record = Some(
                Record {
                    sequence: 0,
                    household: Household {
                        house: self.ui.pet.house,
                        corners: None,
                        backlight: if clear_settings {
                            BacklightSettings::default()
                        } else {
                            self.ui.saved_backlight
                        },
                        clock_12h: !clear_settings && self.ui.clock_12_hour,
                        wifi: crate::save::WifiCredentials::default(),
                        networks: crate::save::WifiNetworks::default(),
                    },
                }
                .encode(),
            );
        }
    }

    fn reboot(&mut self) {
        self.touch = None;
        self.ui = boot(&self.screen, &self.flash);
        self.persist(false);
    }

    fn tick(&mut self) {
        sys::advance(4);
        self.ui.pet.update();
        self.ui.update(self.touch);
        match core::mem::replace(&mut self.ui.request, Request::None) {
            Request::Restart => return self.reboot(),
            Request::ClearDeviceSettings => {
                self.persist(true);
                return self.reboot();
            }
            _ => {}
        }
        self.ui.pet.save_if_due();
        self.persist(false);
    }

    fn wait(&mut self, ms: u32) {
        let end = sys::millis().wrapping_add(ms);
        while (sys::millis().wrapping_sub(end) as i32) < 0 {
            self.tick();
        }
    }

    fn shot(&self, path: &str) {
        let pixels = self.screen.borrow();
        let mut out = Vec::with_capacity(240 * 320 * 3 + 20);
        write!(out, "P6\n240 320\n255\n").unwrap();
        for pixel in pixels.as_chunks::<2>().0 {
            let (r, g, b) = gfx::rgb888(u16::from_be_bytes([pixel[0], pixel[1]]));
            out.extend_from_slice(&[r, g, b]);
        }
        std::fs::write(path, out).unwrap();
    }

    fn state(&self) {
        let pet = &self.ui.pet;
        print!(
            "t={} mode={} count={} sel={} coins={}",
            sys::millis(),
            self.ui.mode() as u8,
            pet.count(),
            pet.selected(),
            pet.coins()
        );
        for i in 0..pet.count() {
            let s = pet.stats_of(i);
            print!(
                " [{} f{} p{} e{} h{} l{} a{} s{}]",
                pet.name(i),
                s.food,
                s.fun,
                s.energy,
                s.health,
                pet.affection_of(i),
                pet.age_of(i),
                pet.house.cats[i as usize].sleeping
            );
        }
        print!(" spare={}", u8::from(pet.room_ready()));
        for i in 0..pet.count() {
            print!(
                " [room={} paint={} worn={} partner={} bonds=",
                pet.home_room(i),
                pet.room_color(i),
                pet.worn(i),
                pet.partner(i)
            );
            for j in 0..pet.count() {
                print!("{},", pet.bond(i, j));
            }
            print!("]");
        }
        if let Some([a, b, c]) = self.ui.game_checkpoint() {
            print!(" game={a},{b},{c}");
        }
        let light = self.ui.backlight;
        println!(
            " care={},{} test={} clock12={} light={},{},{},{},{} bright={}",
            pet.care_drain(),
            pet.care_gain(),
            u8::from(pet.test_mode()),
            u8::from(self.ui.clock_12_hour),
            light.day,
            light.night,
            light.start,
            light.end,
            light.enabled,
            self.ui.brightness
        );
    }
}

pub fn run(script: &str, out: &str) {
    let screen = Rc::new(RefCell::new(vec![0u8; 240 * 320 * 2]));
    let flash = Flash::default();
    let ui = boot(&screen, &flash);
    let mut run = Run {
        screen,
        flash,
        ui,
        touch: None,
    };
    run.persist(false);
    for line in std::fs::read_to_string(script).unwrap().lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(&op) = words.first() else { continue };
        if op.starts_with('#') {
            continue;
        }
        let n = |i: usize| words[i].parse::<i64>().unwrap();
        match op {
            "wait" => run.wait(n(1) as u32),
            "clock" => sys::set_clock(n(1)),
            "down" | "move" => {
                run.touch = Some((n(1) as i32, n(2) as i32));
                run.tick();
            }
            "up" => {
                run.touch = None;
                run.tick();
            }
            "tap" => {
                run.touch = Some((n(1) as i32, n(2) as i32));
                run.wait(80);
                run.touch = None;
                run.wait(80);
            }
            "shot" => run.shot(&format!("{out}/{}.ppm", words[1])),
            "state" => run.state(),
            "reboot" => run.reboot(),
            "seed" => sys::seed(n(1) as u32),
            "balance" => {
                assert!((0..=9999).contains(&n(1)));
                run.ui.pet.house.coins = n(1) as u16;
            }
            // Buys a room and adopts from today's shelter list, keeping the coins.
            "adopt" => {
                let pet = &mut run.ui.pet;
                let (coins, selected) = (pet.house.coins, pet.selected());
                pet.house.coins = 9999;
                assert!(pet.buy_room() && pet.adopt(pet.shelter_day(), n(1) as u8));
                pet.select(selected);
                pet.house.coins = coins;
            }
            "finds" => run.ui.pet.house.life.finds = n(1) as u32,
            // A phone day that was good (1) or bad (0).
            "report" => {
                let day = run.ui.pet.life().day;
                run.ui.pet.report_day(day, n(1) != 0);
            }
            "sick" => {
                let cat = run.ui.pet.selected() as usize;
                run.ui.pet.house.sick_since[cat] = run.ui.pet.house.care_minute.max(1);
                run.ui.pet.house.life.cats[cat].illness = n(1) as u8;
            }
            "wish" => {
                let cat = run.ui.pet.selected();
                run.ui.pet.make_wish(cat, n(1) as u8, n(2) as u8, n(3) != 0);
            }
            "born" => {
                run.ui.pet.house.life.cats[run.ui.pet.selected() as usize].born -= n(1) as u16
            }
            "played" => {
                run.ui.pet.house.cats[run.ui.pet.selected() as usize].age_minutes +=
                    n(1) as u32 * 1440
            }
            _ => panic!("bad script line: {line}"),
        }
    }
}
