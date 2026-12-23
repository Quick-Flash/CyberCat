//! Host runs of the firmware's HAL-free modules, for comparing with the Arduino reference.
//! Usage: cybercat-host gfx <script> <out.ppm>

// Most firmware modules are only partly used here. The firmware build reports their dead code.
#![allow(dead_code)]

#[path = "../../../src/art.rs"]
mod art;
#[path = "../../../src/backlight.rs"]
mod backlight;
#[path = "../../../src/ble_gatt.rs"]
mod ble_gatt;
#[path = "../../../src/clock.rs"]
mod clock;
#[path = "../../../src/companion.rs"]
mod companion;
#[path = "../../../src/fonts.rs"]
#[rustfmt::skip] // generated
mod fonts;
#[path = "../../../src/gfx.rs"]
mod gfx;
#[path = "../../../src/icons.rs"]
#[rustfmt::skip] // generated
mod icons;
#[path = "../../../src/life.rs"]
mod life;
#[path = "../../../src/math.rs"]
mod math;
#[path = "../../../src/pet.rs"]
mod pet;
#[path = "../../../src/save.rs"]
mod save;
mod sys;
#[path = "../../../src/tz.rs"]
mod tz;
#[path = "../../../src/ui/mod.rs"]
mod ui;
mod ui_run;

use gfx::{Datum, Font, Gfx, Pen, Strip};
use std::io::Write;

fn write_ppm(path: &str, pixels: &[u8], width: usize, height: usize) {
    let mut out = Vec::with_capacity(width * height * 3 + 20);
    write!(out, "P6\n{width} {height}\n255\n").unwrap();
    for pixel in pixels.as_chunks::<2>().0 {
        let (r, g, b) = gfx::rgb888(u16::from_be_bytes([pixel[0], pixel[1]]));
        out.extend_from_slice(&[r, g, b]);
    }
    std::fs::write(path, out).unwrap();
}

fn font(name: &str) -> Font {
    match name {
        "0" => Font::Font0,
        "2" => Font::Font2,
        "9" => Font::SansBold9,
        "12" => Font::SansBold12,
        "18" => Font::SansBold18,
        _ => panic!("font {name}"),
    }
}

fn datum(value: i32) -> Datum {
    [
        Datum::TopLeft,
        Datum::TopCenter,
        Datum::TopRight,
        Datum::MiddleLeft,
        Datum::MiddleCenter,
        Datum::MiddleRight,
        Datum::BottomLeft,
        Datum::BottomCenter,
        Datum::BottomRight,
        Datum::BaselineLeft,
        Datum::BaselineCenter,
        Datum::BaselineRight,
    ]
    .into_iter()
    .find(|d| *d as i32 == value)
    .unwrap()
}

fn gfx_script(script: &str, out: &str) {
    let mut pixels = vec![0u8; 240 * 320 * 2];
    let mut strip = Strip {
        pixels: &mut pixels,
        width: 240,
        top: 0,
    };
    let mut g = Gfx::new(Pen::new(240, 320), &mut strip);
    for line in std::fs::read_to_string(script).unwrap().lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let n = |i: usize| words[i].parse::<i32>().unwrap();
        let f = |i: usize| words[i].parse::<f32>().unwrap();
        let c = |i: usize| words[i].parse::<u16>().unwrap();
        match words[0] {
            "clip" => g.set_clip_rect(n(1), n(2), n(3), n(4)),
            "noclip" => g.set_clip_rect(0, 0, 240, 320),
            "screen" => g.fill_screen(c(1)),
            "rect" => g.fill_rect(n(1), n(2), n(3), n(4), c(5)),
            "frame" => g.draw_rect(n(1), n(2), n(3), n(4), c(5)),
            "hline" => g.draw_fast_hline(n(1), n(2), n(3), c(4)),
            "vline" => g.draw_fast_vline(n(1), n(2), n(3), c(4)),
            "pixel" => g.draw_pixel(n(1), n(2), c(3)),
            "circle" => g.fill_circle(n(1), n(2), n(3), c(4)),
            "ellipse" => g.fill_ellipse(n(1), n(2), n(3), n(4), c(5)),
            "oval" => g.draw_ellipse(n(1), n(2), n(3), n(4), c(5)),
            "round" => g.fill_round_rect(n(1), n(2), n(3), n(4), n(5), c(6)),
            "roundframe" => g.draw_round_rect(n(1), n(2), n(3), n(4), n(5), c(6)),
            "line" => g.draw_line(n(1), n(2), n(3), n(4), c(5)),
            "tri" => g.fill_triangle(n(1), n(2), n(3), n(4), n(5), n(6), c(7)),
            "alpha" => g.fill_rect_alpha(n(1), n(2), n(3), n(4), n(5) as u8, c(6)),
            "arc" => g.fill_arc(n(1), n(2), n(3), n(4), f(5), f(6), c(7)),
            "wide" => g.draw_wide_line(n(1), n(2), n(3), n(4), f(5), c(6)),
            "text" => {
                g.set_font(font(words[1]));
                g.set_text_datum(datum(n(2)));
                g.set_text_color(c(3));
                let text = line.splitn(7, ' ').nth(6).unwrap_or("");
                g.draw_string(text, n(4), n(5));
            }
            "cat" => {
                let pose = art::CatPose {
                    scale: f(10),
                    fur: c(11),
                    stripe: c(12),
                    iris: c(13),
                    belly: c(14),
                    belly_type: pet::BellyType::from(n(15) as u8),
                    ears: pet::EarType::from(n(16) as u8),
                    markings: [
                        art::Markings::Tabby,
                        art::Markings::Solid,
                        art::Markings::Tuxedo,
                        art::Markings::Calico,
                        art::Markings::Point,
                    ][n(17) as usize],
                    head_width: f(18),
                    torso_width: f(19),
                    torso_height: f(20),
                    eye_width: f(21),
                    eye_height: f(22),
                    fluffy: n(23) != 0,
                    eyes: [
                        art::Eyes::Open,
                        art::Eyes::Closed,
                        art::Eyes::Happy,
                        art::Eyes::Sad,
                    ][n(24) as usize],
                    eating: f(25),
                    mouth: [
                        art::Mouth::Smile,
                        art::Mouth::Neutral,
                        art::Mouth::Frown,
                        art::Mouth::Open,
                    ][n(26) as usize],
                    look: n(27) as i8,
                    tail: f(28),
                    breathe: n(29) as u8,
                    blush: n(30) != 0,
                    worn: if n(31) != 0 { 1 << n(31) } else { 0 },
                    cone: false,
                    scratch: f(32),
                    scratch_phase: f(33),
                    scratch_target: f(34),
                    dark: f(35),
                };
                art::draw_cat_pose(
                    &mut g,
                    n(1),
                    n(2),
                    &pose,
                    f(3),
                    f(4),
                    f(5),
                    n(6),
                    f(7),
                    f(8),
                    n(9) != 0,
                );
            }
            "mouse" => art::draw_maze_mouse(&mut g, n(1), n(2), n(3), n(4), f(5), n(6)),
            "heart" => art::draw_heart(&mut g, n(1), n(2), n(3), c(4)),
            "fish" => art::draw_fish(&mut g, n(1), n(2), n(3), c(4)),
            "ball" => art::draw_ball(&mut g, n(1), n(2), n(3), c(4)),
            "moon" => art::draw_moon(&mut g, n(1), n(2), n(3), c(4), c(5)),
            "bowl" => art::draw_bowl(&mut g, n(1), n(2), n(3)),
            "aaline" => art::wide_line(&mut g, n(1), n(2), n(3), n(4), f(5), c(6)),
            "width" => {
                g.set_font(font(words[1]));
                println!("{}", g.text_width(line.splitn(3, ' ').nth(2).unwrap_or("")));
            }
            other => panic!("bad line {other}"),
        }
    }
    write_ppm(out, &pixels, 240, 320);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("gfx") => gfx_script(&args[2], &args[3]),
        Some("ui") => ui_run::run(&args[2], &args[3]),
        _ => eprintln!("usage: cybercat-host gfx <script> <out.ppm> | ui <script> <outdir>"),
    }
}

#[cfg(test)]
#[path = "../../../src/update_manifest.rs"]
mod update_manifest;
