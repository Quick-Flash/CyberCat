//! Small art: box finds, clothes, the box itself and the show-off shelf.

use super::deck::{GOLD, GOLD_DARK, center};
use super::*;
use crate::life;

pub(super) const FIND_NAMES: [&str; life::FIND_COUNT as usize] = [
    "Mouse",
    "Yarn",
    "Sock",
    "Bell",
    "Spring",
    "Cork",
    "Paper",
    "Ribbon",
    "Leaf",
    "Shell",
    "Acorn",
    "Flower",
    "Pebble",
    "Pine cone",
    "Button",
    "Key",
    "Marble",
    "Spool",
    "Stamp",
    "Spoon",
    "Crown",
    "Globe",
    "Star",
    "Goldie",
];
/// "Miso loves ..."
pub(super) const TOY_LOVES: [&str; life::TOY_COUNT as usize] = [
    "toy mice!",
    "yarn!",
    "odd socks!",
    "bells!",
    "springs!",
    "corks!",
    "paper balls!",
    "ribbons!",
];
pub(super) const SHELF_W: i32 = 81;
pub(super) const SHELF_Y: i32 = 92;

pub(super) fn place_x(shelf_x: i32, place: usize) -> i32 {
    shelf_x + 14 + place as i32 * 26
}

/// About 26 px across, centered on x, y.
pub(super) fn draw_find(g: &mut Gfx, find: u8, x: i32, y: i32) {
    if g.misses(y - 18, y + 18) {
        return;
    }
    let brown = rgb(150, 100, 62);
    let steel = rgb(150, 164, 184);
    let steel_dark = rgb(108, 120, 144);
    let red = rgb(206, 88, 104);
    match find {
        0 => {
            let (grey, pink) = (rgb(140, 146, 166), rgb(214, 120, 140));
            g.draw_wide_line(x + 9, y + 4, x + 16, y - 6, 1.2, pink);
            g.fill_ellipse(x, y + 2, 12, 8, grey);
            g.fill_circle(x - 5, y - 6, 4, pink);
            g.fill_circle(x + 1, y - 6, 4, grey);
            g.fill_circle(x - 8, y, 1, pal::INK);
            g.fill_circle(x - 12, y + 3, 1, theme::PLAY);
        }
        1 => {
            let yarn = rgb(175, 99, 168);
            g.fill_circle(x, y, 11, yarn);
            for k in [-5, 0, 5] {
                g.draw_wide_line(x - 8, y + k + 3, x + 8, y + k - 3, 0.8, rgb(226, 166, 220));
            }
            g.draw_wide_line(x + 6, y + 9, x + 16, y + 11, 1.0, yarn);
        }
        2 => {
            let x = x - 3;
            g.fill_rect(x - 6, y - 12, 11, 15, red);
            g.fill_round_rect(x - 6, y - 2, 21, 12, 5, red);
            g.fill_rect(x - 6, y - 12, 11, 4, GOLD);
            g.fill_rect(x - 6, y - 5, 11, 2, GOLD);
        }
        3 => {
            g.fill_circle(x, y - 1, 10, GOLD_DARK);
            g.fill_circle(x, y - 1, 9, GOLD);
            g.fill_rect(x - 9, y + 1, 19, 2, GOLD_DARK);
            g.fill_circle(x, y + 7, 2, pal::INK);
            g.fill_circle(x, y - 11, 3, GOLD_DARK);
        }
        4 => {
            for k in 0..5 {
                let turn = y - 10 + k * 5;
                g.draw_wide_line(x - 8, turn + 2, x + 8, turn - 2, 1.4, steel);
                if k < 4 {
                    g.draw_wide_line(x + 8, turn - 2, x - 8, turn + 7, 0.8, steel_dark);
                }
            }
        }
        5 => {
            g.fill_round_rect(x - 7, y - 10, 15, 20, 3, rgb(222, 178, 124));
            g.fill_ellipse(x, y - 9, 7, 3, rgb(240, 206, 160));
            for (dx, dy) in [(-3, 0), (3, 3), (-1, 6), (4, -3)] {
                g.fill_rect(x + dx, y + dy, 2, 1, brown);
            }
        }
        6 => {
            g.fill_circle(x, y, 11, rgb(176, 170, 160));
            g.fill_circle(x, y, 10, rgb(236, 230, 214));
            for (x0, y0, x1, y1) in [(-7, -3, 1, -6), (1, -6, 3, 2), (3, 2, -4, 7), (3, 2, 9, 0)] {
                g.draw_line(x + x0, y + y0, x + x1, y + y1, steel);
            }
        }
        7 => {
            for side in [-1, 1] {
                g.fill_triangle(
                    x,
                    y - 2,
                    x + side * 13,
                    y - 10,
                    x + side * 13,
                    y + 5,
                    theme::PLAY,
                );
                g.draw_wide_line(x, y, x + side * 6, y + 11, 1.8, theme::PLAY);
            }
            g.fill_circle(x, y - 2, 4, rgb(170, 40, 56));
        }
        8 => {
            let vein = rgb(48, 108, 62);
            g.fill_ellipse(x, y, 7, 12, rgb(90, 170, 96));
            g.draw_wide_line(x, y - 9, x, y + 14, 0.9, vein);
            g.draw_wide_line(x, y, x + 4, y - 4, 0.7, vein);
            g.draw_wide_line(x, y + 4, x - 4, y, 0.7, vein);
        }
        9 => {
            let shell = rgb(244, 178, 160);
            g.fill_ellipse(x, y - 1, 13, 10, shell);
            g.fill_rect(x - 4, y + 7, 9, 5, shell);
            for k in [-9, -4, 0, 4, 9] {
                g.draw_wide_line(x, y + 9, x + k, y - 9, 0.6, rgb(206, 116, 104));
            }
        }
        10 => {
            g.fill_ellipse(x, y + 3, 7, 10, rgb(196, 134, 70));
            g.fill_ellipse(x, y - 5, 10, 5, brown);
            g.fill_rect(x - 1, y - 13, 3, 5, brown);
            g.fill_rect(x - 3, y, 2, 7, rgb(232, 180, 118));
        }
        11 => {
            for k in 0..5 {
                let angle = k as f32 * 2.0 * PI / 5.0 - PI / 2.0;
                g.fill_circle(
                    x + lround(cosf(angle) * 7.0),
                    y + lround(sinf(angle) * 7.0),
                    5,
                    rgb(250, 150, 176),
                );
            }
            g.fill_circle(x, y, 4, GOLD);
        }
        12 => {
            g.fill_ellipse(x, y + 2, 13, 9, rgb(128, 136, 150));
            g.fill_ellipse(x - 1, y, 11, 7, rgb(164, 172, 186));
            g.fill_ellipse(x - 4, y - 2, 4, 2, rgb(206, 212, 222));
        }
        13 => {
            for (k, width) in [4, 8, 10, 9, 5].into_iter().enumerate() {
                let row = y - 10 + k as i32 * 5;
                g.fill_ellipse(x, row, width, 4, brown);
                g.fill_ellipse(x, row - 1, width - 1, 2, rgb(190, 140, 94));
            }
        }
        14 => {
            g.fill_circle(x, y, 11, rgb(50, 104, 180));
            g.fill_circle(x, y, 9, rgb(80, 150, 240));
            for (dx, dy) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
                g.fill_circle(x + dx, y + dy, 1, pal::INK);
            }
        }
        15 => {
            let x = x - 3;
            g.fill_circle(x - 7, y, 7, GOLD_DARK);
            g.fill_circle(x - 7, y, 6, GOLD);
            g.fill_circle(x - 7, y, 3, GOLD_DARK);
            g.fill_rect(x - 1, y - 1, 15, 4, GOLD_DARK);
            g.fill_rect(x + 7, y + 2, 3, 5, GOLD_DARK);
            g.fill_rect(x + 11, y + 2, 3, 6, GOLD_DARK);
        }
        16 => {
            g.fill_circle(x, y, 11, rgb(44, 120, 110));
            g.fill_circle(x, y, 10, rgb(90, 190, 176));
            g.fill_ellipse(x + 1, y + 1, 3, 8, GOLD);
            g.fill_circle(x - 4, y - 5, 2, pal::WHITE);
        }
        17 => {
            g.fill_round_rect(x - 9, y - 11, 19, 5, 2, brown);
            g.fill_round_rect(x - 9, y + 7, 19, 5, 2, brown);
            g.fill_rect(x - 6, y - 6, 13, 13, rgb(96, 170, 120));
            for k in [-3, 1, 5] {
                g.draw_fast_hline(x - 6, y + k, 13, rgb(52, 116, 78));
            }
        }
        18 => {
            g.fill_rect(x - 10, y - 12, 21, 24, red);
            g.fill_rect(x - 8, y - 10, 17, 20, pal::PAPER);
            g.fill_ellipse(x, y + 2, 5, 4, red);
            for side in [-1, 1] {
                g.fill_triangle(x + side * 5, y, x + side * 5, y - 6, x, y - 1, red);
            }
        }
        19 => {
            g.draw_wide_line(x + 1, y, x + 11, y + 11, 1.6, steel_dark);
            g.fill_ellipse(x - 5, y - 6, 7, 6, steel_dark);
            g.fill_ellipse(x - 5, y - 6, 5, 4, rgb(206, 214, 226));
        }
        life::CROWN => draw_crown(g, x, y + 9),
        life::GLOBE => {
            g.fill_round_rect(x - 9, y + 7, 19, 6, 2, brown);
            g.fill_circle(x, y - 2, 11, rgb(120, 170, 206));
            g.fill_circle(x, y - 2, 10, rgb(212, 236, 250));
            g.fill_rect(x - 7, y + 3, 15, 3, pal::WHITE);
            g.fill_triangle(x - 5, y + 3, x + 5, y + 3, x, y - 8, rgb(54, 130, 96));
            for (dx, dy) in [(-6, -4), (5, -6), (7, 0)] {
                g.fill_rect(x + dx, y + dy, 2, 2, pal::WHITE);
            }
        }
        life::STAR => {
            deck::star(g, x, y, 13.0, GOLD);
            g.fill_circle(x - 3, y, 1, pal::INK);
            g.fill_circle(x + 3, y, 1, pal::INK);
        }
        _ => {
            g.fill_triangle(x + 5, y, x + 15, y - 7, x + 15, y + 7, GOLD_DARK);
            g.fill_ellipse(x - 3, y, 12, 8, GOLD_DARK);
            g.fill_ellipse(x - 3, y, 10, 6, GOLD);
            g.fill_circle(x - 9, y - 1, 1, pal::INK);
        }
    }
}

fn draw_crown(g: &mut Gfx, x: i32, y: i32) {
    g.fill_rect(x - 14, y - 4, 29, 6, GOLD_DARK);
    for d in [-9, 0, 9] {
        g.fill_triangle(x + d - 6, y - 2, x + d + 6, y - 2, x + d, y - 14, GOLD);
        g.fill_circle(x + d, y - 14, 2, theme::PLAY);
    }
    g.fill_rect(x - 14, y - 4, 29, 4, GOLD);
}

/// Clothes on their own, for tiles and wishes.
pub(super) fn garment(g: &mut Gfx, outfit: Outfit, x: i32, y: i32) {
    match outfit {
        Outfit::None => {}
        Outfit::Bandana => {
            g.draw_wide_line(x - 16, y - 7, x + 16, y - 7, 3.0, rgb(57, 144, 166));
            g.fill_triangle(
                x - 12,
                y - 5,
                x + 12,
                y - 5,
                x + 2,
                y + 11,
                rgb(74, 177, 192),
            );
            g.fill_circle(x + 1, y, 1, pal::PAPER);
        }
        Outfit::Bow => {
            for side in [-1, 1] {
                g.fill_triangle(
                    x,
                    y,
                    x + side * 15,
                    y - 9,
                    x + side * 15,
                    y + 9,
                    rgb(197, 65, 117),
                );
            }
            g.fill_circle(x, y, 4, rgb(246, 130, 169));
        }
        Outfit::Scarf => {
            let red = rgb(199, 58, 65);
            g.draw_wide_line(x - 14, y - 7, x + 14, y - 7, 5.0, red);
            g.draw_wide_line(x + 8, y - 5, x + 12, y + 11, 4.5, red);
            g.draw_wide_line(x + 8, y + 9, x + 17, y + 7, 1.0, pal::PAPER);
        }
        Outfit::Bell => {
            g.draw_wide_line(x - 15, y - 7, x + 15, y - 7, 2.5, rgb(107, 77, 151));
            g.fill_circle(x, y + 2, 8, rgb(222, 156, 44));
            g.fill_circle(x - 1, y, 5, GOLD);
            g.fill_rect(x - 3, y + 4, 7, 2, pal::INK);
        }
        Outfit::Vest => {
            g.fill_round_rect(x - 14, y - 12, 29, 25, 6, rgb(55, 136, 109));
            g.fill_triangle(x - 7, y - 12, x + 7, y - 12, x, y - 1, pal::WHITE);
            g.draw_wide_line(x, y, x, y + 11, 1.0, rgb(183, 219, 159));
        }
        Outfit::Cap => {
            g.fill_ellipse(x, y - 1, 13, 10, rgb(122, 84, 157));
            g.fill_round_rect(x - 16, y + 3, 33, 8, 4, rgb(189, 136, 202));
            g.fill_circle(x, y - 11, 4, rgb(224, 214, 230));
        }
        Outfit::Crown => draw_crown(g, x, y + 9),
        Outfit::Raincoat => {
            let (coat, seam) = (rgb(250, 202, 62), rgb(206, 148, 28));
            for side in [-1, 1] {
                g.draw_wide_line(x + side * 10, y - 8, x + side * 15, y + 6, 4.0, coat);
            }
            g.fill_triangle(x - 9, y - 12, x + 9, y - 12, x - 13, y + 13, coat);
            g.fill_triangle(x + 9, y - 12, x + 13, y + 13, x - 13, y + 13, coat);
            g.fill_round_rect(x - 7, y - 15, 15, 7, 3, seam);
            g.draw_fast_vline(x, y - 8, 21, seam);
            for dy in [-3, 5] {
                g.fill_circle(x + 4, y + dy, 1, rgb(70, 110, 170));
            }
        }
        Outfit::Sweater => {
            let (red, cream) = (rgb(206, 84, 92), rgb(250, 236, 214));
            for side in [-1, 1] {
                g.draw_wide_line(x + side * 11, y - 8, x + side * 15, y + 6, 4.0, red);
            }
            g.fill_round_rect(x - 11, y - 12, 23, 25, 5, red);
            for dy in [-6, 1, 8] {
                g.fill_rect(x - 11, y + dy, 23, 3, cream);
            }
            g.fill_round_rect(x - 6, y - 14, 13, 5, 2, cream);
        }
        Outfit::Flower => draw_find(g, 11, x, y),
        Outfit::PartyHat => {
            g.fill_triangle(
                x - 12,
                y + 11,
                x + 12,
                y + 11,
                x,
                y - 12,
                rgb(108, 128, 230),
            );
            g.fill_triangle(x - 9, y + 5, x + 6, y, x + 9, y + 5, GOLD);
            g.fill_rect(x - 12, y + 9, 25, 4, theme::PLAY);
            g.fill_circle(x, y - 12, 4, theme::PLAY);
        }
    }
}

/// The cardboard box; x is its middle and y the floor.
pub(super) fn draw_crate(g: &mut Gfx, x: i32, y: i32) {
    let (front, side, flap) = (rgb(206, 156, 98), rgb(174, 124, 72), rgb(228, 184, 128));
    g.fill_rect(x - 38, y - 35, 76, 35, front);
    g.fill_rect(x + 26, y - 35, 12, 35, side);
    g.fill_triangle(x - 38, y - 35, x - 52, y - 25, x - 38, y - 25, flap);
    g.fill_triangle(x + 38, y - 35, x + 52, y - 25, x + 38, y - 25, side);
    g.fill_rect(x - 38, y - 35, 76, 3, flap);
    art::draw_heart(g, x - 8, y - 17, 5, side);
}

/// The unopened box on the room floor, half that size.
pub(super) fn draw_small_box(g: &mut Gfx, x: i32, y: i32) {
    let (front, side, flap) = (rgb(206, 156, 98), rgb(174, 124, 72), rgb(228, 184, 128));
    g.fill_ellipse(x, y, 22, 3, rgb(130, 98, 92));
    g.fill_rect(x - 18, y - 22, 36, 22, front);
    g.fill_rect(x + 12, y - 22, 6, 22, side);
    g.fill_rect(x - 20, y - 26, 40, 6, flap);
    g.fill_rect(x - 3, y - 26, 6, 26, rgb(240, 214, 170));
    art::draw_heart(g, x - 11, y - 11, 3, side);
}

/// Goldie swims while the time in seconds passes.
fn draw_bowl(g: &mut Gfx, x: i32, y: i32, seconds: f32) {
    let (rim, water) = (rgb(120, 170, 206), rgb(196, 230, 248));
    g.fill_circle(x, y - 12, 13, rim);
    g.fill_circle(x, y - 12, 12, water);
    g.fill_rect(x - 9, y - 26, 19, 5, water);
    g.fill_ellipse(x, y - 21, 9, 2, pal::WHITE);
    let fish = x + lround(sinf(seconds * 1.4) * 4.0);
    let d = if cosf(seconds * 1.4) > 0.0 { 1 } else { -1 };
    g.fill_triangle(
        fish - 4 * d,
        y - 11,
        fish - 9 * d,
        y - 15,
        fish - 9 * d,
        y - 7,
        GOLD_DARK,
    );
    g.fill_ellipse(fish, y - 11, 5, 3, GOLD);
    g.draw_pixel(fish + 3 * d, y - 12, pal::INK);
    g.fill_ellipse(x, y - 3, 8, 2, rgb(214, 178, 124));
}

/// The shelf board and its finds, with a gap where one has fallen.
pub(super) fn draw_shelf(g: &mut Gfx, x: i32, y: i32, pet: &Pet, seconds: f32) {
    let (wood, edge) = (rgb(199, 153, 108), rgb(146, 100, 66));
    g.fill_triangle(x + 8, y + 5, x + 15, y + 5, x + 8, y + 14, edge);
    g.fill_triangle(x + 72, y + 5, x + 65, y + 5, x + 72, y + 14, edge);
    g.fill_round_rect(x, y, SHELF_W, 6, 2, edge);
    g.fill_round_rect(x, y, SHELF_W, 4, 2, wood);
    for place in 0..3 {
        let Some(find) = pet.shelf_find(place) else {
            continue;
        };
        if pet.life().fallen == place as u8 + 1 {
            continue;
        }
        if find == life::GOLDIE {
            draw_bowl(g, place_x(x, place), y - 1, seconds);
        } else {
            draw_find(g, find, place_x(x, place), y - 12);
        }
    }
}

pub(super) fn draw_find_tile(g: &mut Gfx, pet: &Pet, find: u8, x: i32, y: i32) {
    let owned = pet.life().has_find(find);
    let rare = find >= life::RARE_FIRST;
    let inset = rare as i32;
    if rare {
        g.fill_round_rect(x - 1, y - 1, 58, 72, 10, GOLD);
    }
    g.fill_round_rect(
        x + inset,
        y + inset,
        56 - 2 * inset,
        70 - 2 * inset,
        9,
        if owned { deck::TILE } else { deck::EMPTY },
    );
    let (middle, art_y) = (x + 28, y + 28);
    if owned {
        draw_find(g, find, middle, art_y);
        let name = FIND_NAMES[find as usize];
        g.set_font(Font::Font2);
        let font = if g.text_width(name) > 54 {
            Font::Font0
        } else {
            Font::Font2
        };
        center(g, font, pal::INK, name, middle, y + 57);
    } else if rare {
        g.silhouette(middle - 20, art_y - 18, 40, 36, rgb(150, 136, 166), |g| {
            draw_find(g, find, 20, 18)
        });
        center(g, Font::Font2, deck::MUTED, "Rare", middle, y + 57);
    } else {
        center(g, Font::SansBold18, rgb(134, 120, 152), "?", middle, y + 35);
    }
}
