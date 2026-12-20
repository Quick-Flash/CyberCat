//! RGB565 room artwork and strip renderer. Coordinates match the portrait panel.

use crate::pet::{CARE_DRAIN, CARE_GAIN, Care, Pet, Sleep};
use crate::{
    clock::display_time,
    math::{roundf, sinf, sqrtf},
    panel::{HEIGHT, WIDTH},
    touch::Point as TouchPoint,
};
use core::convert::Infallible;
use embedded_graphics::{
    Drawable,
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::{Rgb565, raw::RawU16},
    prelude::*,
    primitives::{Ellipse, Line, PrimitiveStyle, Rectangle, RoundedRectangle, Triangle},
    text::{Alignment, Text},
};

#[allow(dead_code)]
mod design {
    include!("../../../app/src/design.rs");
}

const INK: Rgb565 = rgb(40, 34, 48);
const PAPER: Rgb565 = rgb(255, 248, 238);
const WALL: Rgb565 = rgb(198, 228, 250);
const FLOOR: Rgb565 = rgb(236, 214, 182);
const FUR: Rgb565 = rgb(247, 160, 70);
const STRIPE: Rgb565 = rgb(205, 110, 40);
const BELLY: Rgb565 = rgb(255, 220, 170);
const PINK: Rgb565 = rgb(255, 150, 170);
const HAND: Rgb565 = rgb(235, 70, 80);
pub const ANIMATION_TOP: usize = 183;
pub const ANIMATION_BOTTOM: usize = 246;

const fn rgb(r: u8, g: u8, b: u8) -> Rgb565 {
    Rgb565::new(r >> 3, g >> 2, b >> 3)
}

pub enum Scene {
    Settings(bool),
    Backlight {
        settings: crate::backlight::Settings,
        preview: Option<usize>,
        synced: bool,
        clock_12h: bool,
        failed: bool,
    },
    Bars,
    Calibrate(TouchPoint),
    Profile([u8; crate::pet::NAME_CAPACITY]),
    Care(Care, &'static str),
    Room {
        cat_x: i32,
        walk: f32,
        phase: f32,
        direction: i32,
        pet: Pet,
        status: &'static str,
        crosshair: Option<TouchPoint>,
        minute: Option<u16>,
        idle_progress: f32,
        clock_12h: bool,
    },
}

pub fn render(bytes: &mut [u8], x: usize, width: usize, top: usize, rows: usize, scene: &Scene) {
    let mut strip = Strip {
        bytes: &mut bytes[..rows * width * 2],
        left: x as i32,
        width: width as i32,
        top: top as i32,
        rows: rows as i32,
    };
    match *scene {
        Scene::Bars => {
            for (i, c) in [
                Rgb565::RED,
                Rgb565::GREEN,
                Rgb565::BLUE,
                Rgb565::WHITE,
                Rgb565::BLACK,
            ]
            .into_iter()
            .enumerate()
            {
                strip.rect(0, i as i32 * 64, 240, 64, c);
            }
            strip.label("TOP", 120, 16, INK);
            strip.label("BOTTOM", 120, 307, PAPER);
            strip.rect(0, 0, 2, 320, PAPER);
            strip.rect(238, 0, 2, 320, PAPER);
        }
        Scene::Calibrate(point) => {
            strip.rect(0, 0, 240, 320, PAPER);
            strip.label("Touch calibration", 120, 141, INK);
            strip.label("Tap each cross, then lift", 120, 157, INK);
            strip.crosshair(point);
        }
        Scene::Profile(name) => {
            strip.rect(0, 0, 240, 320, PAPER);
            strip.label("Name your kitten", 120, 35, INK);
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            strip.label(
                core::str::from_utf8(&name[..end]).unwrap_or(""),
                120,
                72,
                INK,
            );
            for (i, letter) in (b'A'..=b'Z').enumerate() {
                let x = 12 + (i % 9) as i32 * 24;
                let y = 104 + (i / 9) as i32 * 48;
                strip.rounded(x, y, 22, 43, 4, WALL);
                strip.label(
                    core::str::from_utf8(&[letter]).unwrap(),
                    x + 11,
                    y + 25,
                    INK,
                );
            }
            strip.rounded(12, 259, 100, 49, 5, WALL);
            strip.rounded(124, 259, 104, 49, 5, WALL);
            strip.label("Delete", 62, 287, INK);
            strip.label("Create", 176, 287, INK);
        }
        Scene::Settings(clock_12h) => {
            let header = rgb(62, 52, 84);
            strip.rect(0, 0, 240, 320, PAPER);
            strip.rect(0, 0, 240, 34, header);
            strip.label("Settings", 120, 21, PAPER);
            let clock = if clock_12h {
                "Clock format: AM/PM"
            } else {
                "Clock format: 24-hour"
            };
            for (y, label) in [
                (98, "Calibrate touch"),
                (129, "Backlight"),
                (160, clock),
                (191, "Care difficulty"),
                (284, "Back"),
            ] {
                strip.rounded(14, y, 212, 28, 8, header);
                strip.label(label, 120, y + 14, PAPER);
            }
        }
        Scene::Backlight {
            settings,
            preview,
            synced,
            clock_12h,
            failed,
        } => {
            let header = rgb(62, 52, 84);
            strip.rect(0, 0, 240, 320, PAPER);
            strip.rect(0, 0, 240, 34, header);
            strip.label("Backlight", 120, 21, PAPER);
            for (i, (label, value)) in [
                ("Day brightness", settings.day),
                ("Night brightness", settings.night),
                ("Night starts", settings.start),
                ("Night ends", settings.end),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 45 + 42 * i as i32;
                let color = if preview == Some(i) {
                    rgb(216, 231, 212)
                } else {
                    rgb(238, 225, 208)
                };
                strip.rounded(62, y, 116, 36, 5, color);
                strip.rounded(14, y, 44, 36, 5, header);
                strip.rounded(182, y, 44, 36, 5, header);
                strip.label("-", 36, y + 18, PAPER);
                strip.label("+", 204, y + 18, PAPER);
                strip.label(label, 120, y + 9, INK);
                if i < 2 {
                    let mut text = [0; 5];
                    strip.label(number(u16::from(value), "%", &mut text), 120, y + 25, INK);
                } else {
                    let mut text = [0; 8];
                    let digits = display_time(Some(u16::from(value) * 30), clock_12h, &mut text);
                    strip.label(digits, 120, y + 25, INK);
                }
            }
            let (color, label) = if settings.enabled {
                (rgb(78, 119, 106), "Night schedule: On")
            } else {
                (header, "Night schedule: Off")
            };
            strip.rounded(14, 213, 212, 36, 5, color);
            strip.label(label, 120, 231, PAPER);
            let hint = if failed {
                "Could not save. Tap to retry."
            } else if settings.enabled && settings.start == settings.end {
                "Same times: no night hours"
            } else if settings.enabled && !synced {
                "Sync clock to use night hours"
            } else {
                ""
            };
            strip.label(hint, 120, 258, INK);
            strip.rounded(14, 268, 212, 48, 8, header);
            strip.label("Save & Back", 120, 292, PAPER);
        }
        Scene::Care(care, status) => {
            let header = rgb(62, 52, 84);
            strip.rect(0, 0, 240, 320, PAPER);
            strip.rect(0, 0, 240, 34, header);
            strip.label("Care difficulty", 120, 21, PAPER);
            let (drain, gain) = care.levels();
            for (y, label, rates, selected) in [
                (72, "Stat drain and losses", CARE_DRAIN, drain),
                (154, "Recovery and gains", CARE_GAIN, gain),
            ] {
                strip.label(label, 120, y, INK);
                for (i, percent) in rates.into_iter().enumerate() {
                    let x = 10 + 44 * i as i32;
                    let color = if i == usize::from(selected) {
                        rgb(78, 119, 106)
                    } else {
                        header
                    };
                    strip.rounded(x, y + 15, 41, 36, 5, color);
                    let mut text = [0; 5];
                    strip.label(
                        number(percent as u16, "%", &mut text),
                        x + 20,
                        y + 33,
                        PAPER,
                    );
                }
            }
            strip.label("Lower drain for easier care", 120, 232, INK);
            strip.label(status, 120, 251, INK);
            strip.rounded(14, 268, 212, 48, 8, header);
            strip.label("Back", 120, 292, PAPER);
        }
        Scene::Room {
            cat_x,
            walk,
            phase,
            direction,
            pet,
            status,
            crosshair,
            minute,
            idle_progress,
            clock_12h,
        } => {
            draw_room(&mut strip, pet, status);
            if pet.sleep == Sleep::Awake {
                draw_cat(&mut strip, cat_x, walk, phase, direction);
            } else {
                strip.oval(cat_x + 4, 225, 21, 10, FUR);
                strip.oval(cat_x - 12, 220, 14, 11, FUR);
                strip.tri(
                    [(cat_x - 24, 216), (cat_x - 23, 201), (cat_x - 14, 212)],
                    FUR,
                );
                strip.tri([(cat_x - 7, 215), (cat_x - 2, 201), (cat_x + 3, 218)], FUR);
                strip.stroke((cat_x - 21, 220), (cat_x - 17, 221), 1, INK);
                strip.stroke((cat_x - 10, 221), (cat_x - 6, 220), 1, INK);
                strip.label("z", cat_x + 15, 206, INK);
            }
            if idle_progress > 0.0 {
                let surround = rgb(57, 51, 78);
                strip.rect(
                    0,
                    0,
                    240,
                    63,
                    blend(rgb(62, 52, 84), surround, idle_progress),
                );
                strip.rect(0, 262, 240, 58, blend(PAPER, surround, idle_progress));
            }
            let y = 17.0 + (162.5 - 17.0) * idle_progress;
            let scale = 0.48 + 0.80 * idle_progress;
            if strip.intersects((y - 22.0 * scale) as i32, (y + 24.0 * scale) as i32 + 1) {
                let x = 137.5 + (120.0 - 137.5) * idle_progress;
                let mut text = [0; 8];
                draw_clock(
                    &mut strip,
                    display_time(minute, clock_12h, &mut text),
                    roundf(x) as i32,
                    roundf(y) as i32,
                    scale,
                );
            }
            if let Some(point) = crosshair {
                strip.crosshair(point);
            }
        }
    }
}

fn draw_clock(g: &mut Strip<'_>, text: &str, x: i32, y: i32, scale: f32) {
    const DIGITS: [u8; 10] = [0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f];
    const SEGMENTS: [[i32; 4]; 7] = [
        [4, -20, 19, -20],
        [23, -16, 23, -4],
        [23, 4, 23, 16],
        [4, 20, 19, 20],
        [0, 4, 0, 16],
        [0, -16, 0, -4],
        [4, 0, 19, 0],
    ];
    let on = rgb(245, 248, 225);
    let shadow = rgb(39, 43, 49);
    let (text, period) = text.split_once(' ').unwrap_or((text, ""));
    let tail = if period.is_empty() { 0.0 } else { 16.0 };
    let width = ((text.len() - 2) * 34 + 39) as f32 * scale + tail;
    let mut left = x as f32 - width / 2.0;
    let round = |value| roundf(value) as i32;
    for digit in text.bytes() {
        if digit == b':' {
            let cx = round(left + 3.0 * scale);
            for dot in [-6.0, 6.0] {
                let cy = round(y as f32 + dot * scale);
                g.rect(cx, cy, 3, 3, shadow);
                g.rect(cx - 1, cy - 1, 3, 3, on);
            }
            left += 16.0 * scale;
            continue;
        }
        let mask = if digit == b'-' {
            0x40
        } else {
            DIGITS[usize::from(digit - b'0')]
        };
        for (i, [a, b, c, d]) in SEGMENTS.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let x0 = round(left + a as f32 * scale);
            let y0 = round(y as f32 + b as f32 * scale);
            let x1 = round(left + c as f32 * scale);
            let y1 = round(y as f32 + d as f32 * scale);
            for (offset, color) in [(1, shadow), (0, on)] {
                let (x0, y0, x1, y1) = (x0 + offset, y0 + offset, x1 + offset, y1 + offset);
                if y0 == y1 {
                    g.rect(x0 + 1, y0 - 1, (x1 - x0 - 1) as u32, 3, color);
                    g.rect(x0, y0, 1, 1, color);
                    g.rect(x1, y1, 1, 1, color);
                } else {
                    g.rect(x0 - 1, y0 + 1, 3, (y1 - y0 - 1) as u32, color);
                    g.rect(x0, y0, 1, 1, color);
                    g.rect(x1, y1, 1, 1, color);
                }
            }
        }
        left += 34.0 * scale;
    }
    if !period.is_empty() {
        g.label(period, round(x as f32 + width / 2.0) - 6, y + 4, on);
    }
}

// Daytime starter room from Arduino Ui::drawRoom. Stage-local coordinates
// below include STAGE_Y=63 and ROOM_GROUND_SHIFT=28.
fn draw_room(g: &mut Strip<'_>, pet: Pet, status: &str) {
    let header = rgb(62, 52, 84);
    let trim = rgb(250, 239, 221);
    let frame = rgb(255, 245, 221);
    g.rect(0, 0, 240, 320, PAPER);
    g.rect(0, 0, 240, 34, header);
    g.label(pet.name(), 46, 13, PAPER);
    g.label(pet.stage(), 46, 27, rgb(210, 200, 235));
    g.rounded(180, 3, 54, 28, 6, rgb(90, 75, 118));
    g.label("SET", 207, 21, PAPER);

    if g.intersects(38, 59) {
        for (i, (layers, color, pct)) in [
            (
                &design::FOOD_ICON[..],
                design::FOOD,
                i32::from(pet.stats.food / 10),
            ),
            (
                &design::PLAY_ICON[..],
                design::PLAY,
                i32::from(pet.stats.fun / 10),
            ),
            (
                &design::ENERGY_ICON[..],
                design::ENERGY,
                i32::from(pet.stats.energy / 10),
            ),
            (&design::LOVE_ICON[..], design::LOVE, i32::from(pet.love)),
            (
                &design::HEALTH_ICON[..],
                design::HEALTH,
                i32::from(pet.stats.health / 10),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = i as i32 * 48 + 2;
            g.icon(x + 1, 41, layers, color);
            if i == 4 {
                let mut text = [0; 5];
                g.label(number(pct as u16, "%", &mut text), x + 30, 52, INK);
            } else {
                let c = if pct > design::GOOD_ABOVE {
                    design::GOOD
                } else {
                    design::LOW
                };
                g.rounded(x + 17, 45, 27, 7, 3, rgb(230, 222, 210));
                g.rounded(
                    x + 17,
                    45,
                    27 * pct as u32 / 100,
                    7,
                    3,
                    rgb(c[0], c[1], c[2]),
                );
            }
        }
    }

    g.rect(0, 63, 240, 199, WALL);
    g.label(mood_label(pet), 140, 101, INK);
    g.label(status, 140, 113, INK);
    g.rect(0, 190, 240, 30, blend(WALL, rgb(113, 146, 177), 0.38));
    g.rect(0, 190, 240, 3, trim);
    g.rect(0, 217, 240, 3, trim);
    g.rect(0, 220, 240, 42, FLOOR);
    let joint = rgb(192, 154, 119);
    for y in [226, 235, 246] {
        g.rect(0, y, 240, 1, joint);
    }
    for x in [24, 79, 134, 189] {
        g.rect(x, 220, 1, 6, joint);
        g.rect(x + 19, 227, 1, 8, joint);
        g.rect(x - 15, 236, 1, 10, joint);
    }

    let (wx, wy) = (43, 119);
    let sky = rgb(105, 171, 225);
    let horizon = rgb(246, 221, 177);
    g.rect(wx - 5, wy - 5, 68, 58, frame);
    for y in (0..32).step_by(3) {
        g.rect(wx, wy + y, 58, 3, blend(sky, horizon, y as f32 / 32.0));
    }
    g.oval(wx + 43, wy + 11, 8, 8, rgb(251, 209, 128));
    g.oval(wx + 43, wy + 11, 5, 5, rgb(255, 235, 167));
    let clouds = rgb(250, 235, 216);
    for (x, y, rx, ry) in [(18, 19, 9, 2), (14, 17, 4, 2), (43, 24, 11, 2)] {
        g.oval(wx + x, wy + y, rx, ry, clouds);
    }
    let ridge = rgb(108, 143, 158);
    g.tri(
        [(wx, wy + 35), (wx + 19, wy + 22), (wx + 37, wy + 35)],
        ridge,
    );
    g.tri(
        [(wx + 23, wy + 35), (wx + 43, wy + 26), (wx + 57, wy + 35)],
        ridge,
    );
    g.rect(wx, wy + 33, 58, 15, rgb(107, 172, 177));
    for i in 0..5 {
        g.rect(
            wx + 15 + (i * 11) % 27,
            wy + 34 + i * 2,
            4 + i as u32,
            1,
            blend(horizon, ridge, 0.55),
        );
    }
    let pines = rgb(54, 114, 100);
    for x in [4, 8, 49, 54] {
        let base = wy + 44 + x % 3;
        let height = 10 + x % 5;
        g.tri(
            [
                (wx + x - 4, base),
                (wx + x + 4, base),
                (wx + x, base - height),
            ],
            pines,
        );
        g.tri(
            [
                (wx + x - 3, base - 4),
                (wx + x + 3, base - 4),
                (wx + x, base - height - 2),
            ],
            pines,
        );
    }
    g.rect(wx + 28, wy, 3, 48, frame);
    g.rect(wx, wy + 24, 58, 2, frame);
    g.rect(wx - 8, wy + 49, 74, 5, frame);
    let rail = rgb(163, 110, 89);
    g.rect(wx - 3, wy - 2, 64, 7, rail);
    g.rect(wx + 50, wy + 5, 1, 17, trim);
    g.oval(wx + 50, wy + 23, 4, 4, rail);
    g.oval(wx + 50, wy + 23, 2, 2, trim);

    g.rect(203, 132, 10, 22, shade(trim));
    g.oval(208, 140, 9, 5, trim);
    let glass = rgb(132, 129, 152);
    g.tri([(194, 136), (222, 136), (200, 124)], glass);
    g.tri([(200, 124), (216, 124), (222, 136)], glass);
    g.rect(194, 136, 29, 1, shade(glass));

    let rug = rgb(213, 122, 131);
    g.oval(120, 239, 59, 9, shade(rug));
    g.oval(120, 238, 55, 7, rug);
    g.oval(120, 238, 49, 4, blend(rgb(243, 178, 169), shade(rug), 0.25));
    g.oval(120, 238, 48, 3, rug);

    for (x, label) in [(3, "Rooms"), (66, "Stats"), (109, "Items"), (170, "Shop")] {
        let end = match x {
            3 => 62,
            66 => 106,
            109 => 167,
            _ => 237,
        };
        g.rect(x, 66, (end - x) as u32, 23, header);
        g.label(label, (x + end) / 2, 81, PAPER);
    }
    g.rect(4, 92, 79, 20, PAPER);
    g.label(pet.name(), 43, 106, INK);
    for (i, (x, label, color)) in [
        (6, "FEED", rgb(250, 190, 70)),
        (84, "PLAY", rgb(110, 200, 120)),
        (162, "SLEEP", rgb(120, 140, 230)),
    ]
    .into_iter()
    .enumerate()
    {
        g.rounded(x, 268 + 4, 72, 46, 10, shade(color));
        g.rounded(x, 268, 72, 46, 10, color);
        let cx = x + 36;
        let cy = 280;
        match i {
            0 => {
                let fin = rgb(43, 94, 143);
                g.tri(
                    [(cx + 4, cy - 2), (cx + 16, cy - 7), (cx + 16, cy + 3)],
                    fin,
                );
                g.oval(cx - 4, cy - 2, 11, 5, fin);
                g.oval(cx - 4, cy - 2, 9, 4, rgb(99, 176, 218));
                g.oval(cx - 10, cy - 3, 1, 1, INK);
            }
            1 => {
                g.rounded(cx - 15, cy - 7, 31, 17, 6, INK);
                g.rect(cx - 11, cy, 9, 3, PAPER);
                g.rect(cx - 8, cy - 3, 3, 9, PAPER);
                g.oval(cx + 4, cy + 3, 2, 2, rgb(255, 215, 105));
                g.oval(cx + 10, cy - 1, 2, 2, PINK);
            }
            _ => {
                g.oval(cx - 4, cy, 8, 8, PAPER);
                g.oval(cx, cy - 3, 7, 7, color);
                g.rect(cx + 5, cy - 5, 5, 1, rgb(255, 215, 105));
                g.rect(cx + 7, cy - 7, 1, 5, rgb(255, 215, 105));
            }
        };
        g.label(
            if i == 2 && pet.sleep != Sleep::Awake {
                "WAKE"
            } else {
                label
            },
            cx,
            if i == 0 { 299 } else { 305 },
            INK,
        );
        if i == 0 {
            g.label("8 coins", cx, 310, INK);
            let mut text = [0; 12];
            g.label(number(pet.coins, " coins", &mut text), 204, 106, INK);
        }
    }
}

fn mood_label(pet: Pet) -> &'static str {
    use crate::pet::Mood::*;
    match pet.mood() {
        Happy => "Happy",
        Ok => "Okay",
        Sad => "Sad",
        Sick => "Sick",
        Sleeping => "Sleeping",
    }
}

fn number<'a>(mut value: u16, suffix: &str, out: &'a mut [u8]) -> &'a str {
    let mut start = out.len() - suffix.len();
    out[start..].copy_from_slice(suffix.as_bytes());
    loop {
        start -= 1;
        out[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    core::str::from_utf8(&out[start..]).unwrap()
}

fn shade(color: Rgb565) -> Rgb565 {
    Rgb565::new(color.r() * 2 / 3, color.g() * 2 / 3, color.b() * 2 / 3)
}
fn blend(a: Rgb565, b: Rgb565, f: f32) -> Rgb565 {
    let mix = |a: u8, b: u8| roundf(f32::from(a) * (1.0 - f) + f32::from(b) * f) as u8;
    Rgb565::new(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

// Default ginger kitten, from Arduino drawCatPose with the walk and
// standing branches. Pet state and other poses land with their game rules.
fn draw_cat(g: &mut Strip<'_>, x: i32, walk: f32, phase: f32, direction: i32) {
    let mut p = CatPainter { g, x };
    let d = direction as f32;
    let stride = sinf(phase);
    let bob = stride.abs() * 3.0 * walk;
    let body_x = -5.0 * d * walk;
    let body_y = -24.0 - 6.0 * walk - bob;
    let body_w = 28.0 + 3.0 * walk;
    let body_h = 24.0 - 8.0 * walk;
    for i in 0..=16 {
        let t = i as f32 / 16.0;
        let u = 1.0 - t;
        let x0 = 20.0 * (1.0 - walk) - 25.0 * d * walk;
        let x1 = 54.0 * (1.0 - walk) - 42.0 * d * walk;
        let x2 = 44.0 * (1.0 - walk) - 46.0 * d * walk;
        let x = u * u * x0 + 2.0 * u * t * x1 + t * t * x2;
        let y = u * u * (-8.0 - 26.0 * walk) + 2.0 * u * t * (-12.0 - 35.0 * walk) - 58.0 * t * t;
        p.oval(
            x,
            y,
            6.0 - 2.0 * t,
            6.0 - 2.0 * t,
            if i > 12 { STRIPE } else { FUR },
        );
    }
    let legs = |p: &mut CatPainter<'_, '_>, depth: f32| {
        if walk < 0.1 {
            return;
        }
        for side in [-1.0, 1.0] {
            let rest = side * 11.0;
            let anchor_x = body_x
                + rest * (1.0 - walk)
                + if side < 0.0 {
                    -21.0 * d * walk
                } else {
                    15.0 * d * walk
                };
            let step = depth * side * stride;
            let paw_x = rest * (1.0 - walk)
                + (anchor_x + d * (step * 10.0 * walk + if depth < 0.0 { 4.0 } else { 0.0 }))
                    * walk;
            let paw_y =
                -4.0 - step.max(0.0) * 6.0 * walk - if depth < 0.0 { 4.0 * walk } else { 0.0 };
            let anchor_y = body_y + body_h * if depth < 0.0 { 0.26 } else { 0.5 };
            let knee = (
                (anchor_x + paw_x) * 0.5 - d * side * 3.0 * walk,
                (anchor_y + paw_y) * 0.5,
            );
            let (fur, width, foot) = if depth < 0.0 {
                (STRIPE, 5.0, 4.0)
            } else {
                (FUR, 8.0, 5.0)
            };
            p.stroke((anchor_x, anchor_y), knee, width * walk, fur);
            p.stroke(knee, (paw_x, paw_y), width * walk, fur);
            p.oval(paw_x, paw_y, foot * walk, 4.0 * walk, fur);
        }
    };
    legs(&mut p, -1.0);
    p.oval(body_x, body_y, body_w, body_h, FUR);
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let i = i as f32;
            let back_x = side * (0.15 + 0.23 * i);
            let back_y = -sqrtf(1.0 - back_x * back_x) + 0.12;
            let x = body_x + (side * 0.86 * (1.0 - walk) + back_x * walk) * body_w;
            let y = body_y + ((-0.45 + 0.33 * i) * (1.0 - walk) + back_y * walk) * body_h;
            let tip = (
                x - side * (8.0 - 5.0 * walk) + d * walk * 2.0,
                y + 2.0 + 5.0 * walk,
            );
            p.tri(
                [
                    (x - walk * 2.2, y - 1.0 + walk),
                    (x + walk * 2.2, y + 1.0 - walk),
                    tip,
                ],
                STRIPE,
            );
            if walk < 0.5 {
                p.stroke((x, y), tip, 1.8 - 1.4 * walk, STRIPE);
            }
        }
    }
    let h = body_h * (0.65 - 0.31 * walk);
    let w = body_w * 0.55;
    let y = body_y + body_h * 0.18;
    p.oval(body_x, y - h * 0.20, w * 0.78, h, BELLY);
    p.oval(body_x + w * 0.12, y + h * 0.30, w, h * 0.58, BELLY);
    legs(&mut p, 1.0);
    if walk < 0.8 {
        for side in [-11.0, 11.0] {
            p.oval(side, -4.0, 8.0 * (1.0 - walk), 5.0 * (1.0 - walk), FUR);
            if walk < 0.4 {
                p.stroke((side, -6.0), (side, -1.0), 0.8, STRIPE);
            }
        }
    }

    let hy = -60.0 + 4.0 * walk - bob;
    p.x += CatPainter::scale(d * 14.0 * walk);
    for side in [-1.0, 1.0] {
        p.tri(
            [
                (side * 31.0, hy - 6.0),
                (side * 27.0, hy - 38.0),
                (side * 7.0, hy - 24.0),
            ],
            FUR,
        );
        p.tri(
            [
                (side * 25.0, hy - 11.0),
                (side * 24.0, hy - 31.0),
                (side * 16.0, hy - 22.0),
            ],
            PINK,
        );
    }
    p.oval(0.0, hy, 33.0, 27.0, FUR);
    for side in [-1.0, 1.0] {
        p.tri(
            [
                (side * 30.0, hy + 2.0),
                (side * 40.0, hy + 9.0),
                (side * 28.0, hy + 13.0),
            ],
            FUR,
        );
        p.stroke(
            (side * 8.0, hy - 26.0),
            (side * 6.0, hy - 18.0),
            2.0,
            STRIPE,
        );
        let eye = side * 13.0 + d * 3.0 * walk;
        p.oval(eye, hy - 2.0, 7.0, 9.0, rgb(120, 200, 90));
        p.oval(eye, hy - 1.0, 4.0, 7.0, INK);
        p.oval(eye - 2.0, hy - 5.0, 2.0, 2.0, PAPER);
        for (y, end, ty) in [(-3.0, 42.0, -7.0), (0.0, 43.0, 1.0), (3.0, 40.0, 9.0)] {
            p.stroke(
                (side * 18.0, hy + 8.0 + y),
                (side * end, hy + 8.0 + ty),
                0.8,
                INK,
            );
        }
        p.stroke((0.0, hy + 9.0), (side * 3.5, hy + 12.5), 1.6, INK);
        p.stroke((side * 3.5, hy + 12.5), (side * 7.0, hy + 9.0), 1.6, INK);
    }
    p.stroke((0.0, hy - 27.0), (0.0, hy - 19.0), 2.0, STRIPE);
    p.tri([(-4.0, hy + 5.0), (4.0, hy + 5.0), (0.0, hy + 9.0)], PINK);
}

struct CatPainter<'a, 'b> {
    g: &'a mut Strip<'b>,
    x: i32,
}
impl CatPainter<'_, '_> {
    fn scale(n: f32) -> i32 {
        roundf(n * 0.47) as i32
    }
    fn point(&self, (x, y): (f32, f32)) -> (i32, i32) {
        (self.x + Self::scale(x), 235 + Self::scale(y))
    }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb565) {
        let (x, y) = self.point((x, y));
        self.g
            .oval(x, y, Self::scale(rx).max(1), Self::scale(ry).max(1), c);
    }
    fn tri(&mut self, points: [(f32, f32); 3], c: Rgb565) {
        self.g.tri(points.map(|p| self.point(p)), c);
    }
    fn stroke(&mut self, a: (f32, f32), b: (f32, f32), radius: f32, c: Rgb565) {
        let a = self.point(a);
        let b = self.point(b);
        self.g
            .stroke(a, b, Self::scale(2.0 * radius).max(1) as u32, c);
    }
}

struct Strip<'a> {
    bytes: &'a mut [u8],
    left: i32,
    width: i32,
    top: i32,
    rows: i32,
}

impl Strip<'_> {
    fn rounded(&mut self, x: i32, y: i32, w: u32, h: u32, radius: u32, c: Rgb565) {
        if self.intersects(y, y + h as i32) {
            RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(x, y), Size::new(w, h)),
                Size::new(radius, radius),
            )
            .into_styled(PrimitiveStyle::with_fill(c))
            .draw(self)
            .unwrap();
        }
    }

    fn icon(&mut self, x: i32, y: i32, layers: &[design::Layer], stat: [u8; 3]) {
        let size = design::ICON_SIZE;
        for py in 0..size {
            if !self.intersects(y + py as i32, y + py as i32 + 1) {
                continue;
            }
            for px in 0..size {
                let mut color = PAPER;
                for layer in layers {
                    let alpha = layer.alpha[py * size + px];
                    if alpha == 0 {
                        continue;
                    }
                    let [r, g, b] = match layer.color {
                        "ink" => design::INK,
                        "white" => design::WHITE,
                        _ => stat,
                    };
                    color = blend(color, rgb(r, g, b), f32::from(alpha) / 15.0);
                }
                self.draw_iter([Pixel(Point::new(x + px as i32, y + py as i32), color)])
                    .unwrap();
            }
        }
    }
    fn intersects(&self, start: i32, end: i32) -> bool {
        start < self.top + self.rows && end > self.top
    }
    fn rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Rgb565) {
        self.fill_solid(&Rectangle::new(Point::new(x, y), Size::new(w, h)), color)
            .unwrap();
    }
    fn ellipse(&mut self, x: i32, y: i32, w: u32, h: u32, color: Rgb565) {
        if !self.intersects(y, y + h as i32) {
            return;
        }
        Ellipse::new(Point::new(x, y), Size::new(w, h))
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(self)
            .unwrap();
    }
    fn tri(&mut self, [a, b, c]: [(i32, i32); 3], color: Rgb565) {
        if !self.intersects(a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1) + 1) {
            return;
        }
        Triangle::new(a.into(), b.into(), c.into())
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(self)
            .unwrap();
    }
    fn oval(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: Rgb565) {
        self.ellipse(x - rx, y - ry, (2 * rx + 1) as u32, (2 * ry + 1) as u32, c);
    }
    fn stroke(&mut self, a: (i32, i32), b: (i32, i32), width: u32, color: Rgb565) {
        if !self.intersects(a.1.min(b.1) - width as i32, a.1.max(b.1) + width as i32 + 1) {
            return;
        }
        Line::new(a.into(), b.into())
            .into_styled(PrimitiveStyle::with_stroke(color, width))
            .draw(self)
            .unwrap();
    }
    fn label(&mut self, text: &str, x: i32, y: i32, color: Rgb565) {
        if !self.intersects(y - 10, y + 3) {
            return;
        }
        Text::with_alignment(
            text,
            Point::new(x, y),
            MonoTextStyle::new(&FONT_6X10, color),
            Alignment::Center,
        )
        .draw(self)
        .unwrap();
    }
    fn crosshair(&mut self, (x, y): TouchPoint) {
        let (x, y) = (i32::from(x), i32::from(y));
        self.rect(x - 9, y - 1, 19, 3, HAND);
        self.rect(x - 1, y - 9, 3, 19, HAND);
    }
}

impl OriginDimensions for Strip<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Strip<'_> {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(Point { x, y }, color) in pixels {
            if (self.left..self.left + self.width).contains(&x)
                && (self.top..self.top + self.rows).contains(&y)
            {
                let start = ((y - self.top) * self.width + x - self.left) as usize * 2;
                self.bytes[start..start + 2]
                    .copy_from_slice(&RawU16::from(color).into_inner().to_be_bytes());
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        let bounds = Rectangle::new(
            Point::new(self.left, self.top),
            Size::new(self.width as u32, self.rows as u32),
        );
        let area = area.intersection(&bounds);
        let bytes = RawU16::from(color).into_inner().to_be_bytes();
        for y in area.rows() {
            let start = ((y - self.top) * self.width + area.top_left.x - self.left) as usize * 2;
            for px in self.bytes[start..start + area.size.width as usize * 2].chunks_exact_mut(2) {
                px.copy_from_slice(&bytes);
            }
        }
        Ok(())
    }
}
