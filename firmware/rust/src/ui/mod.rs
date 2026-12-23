//! The device's screens. Drawing goes through [`Gfx`]: `lcd` writes straight to the screen, everything
//! else is rendered a strip at a time into `strip` and pushed.
//!
//! The room is live from 0 to 206; the care deck and tabs below it are redrawn only when they change.

mod deck;
mod finds;
mod games;
mod maze;
mod menus;
mod pages;
mod room;
mod scenes;
#[rustfmt::skip] // generated
mod sprites;
mod touch;
mod toys;
mod wishes;
pub(crate) use wishes::wish_label;

use crate::art::{self, CatPose, PI, lround, pal, rgb};
use crate::byte_enum;
use crate::gfx::{Datum, Font, Gfx, Pen, Strip};
use crate::icons;
use crate::math::{cosf, fabsf, sinf};
use crate::pet::{
    BellyType, BodyType, CatFeatures, Coat, Decor, Gender, MAX_CATS, NAME_CAPACITY, Outfit, Pet,
    Purchase, Reaction, Social, Stage, TEST_BUILD,
};
use crate::sys::{millis, random, random_range, time};
use crate::tz::{self, CLOCK_SET};
use core::fmt::Write;

const N: usize = MAX_CATS as usize;

/// Fixed-capacity text, truncated like snprintf into a buffer of N bytes.
#[derive(Clone, Copy)]
pub struct Text<const C: usize> {
    buf: [u8; C],
    len: usize,
}

impl<const C: usize> Text<C> {
    pub const fn new() -> Self {
        Self {
            buf: [0; C],
            len: 0,
        }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<const C: usize> Default for Text<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const C: usize> Write for Text<C> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &b in s.as_bytes() {
            if self.len + 1 < C {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
        Ok(())
    }
}

macro_rules! text {
    ($cap:expr, $($arg:tt)*) => {{
        let mut t = $crate::ui::Text::<$cap>::new();
        let _ = core::write!(t, $($arg)*);
        t
    }};
}
pub(crate) use text;

// 240 x 320 portrait layout
pub(crate) const W: i32 = 240;
const HEADER_H: i32 = 34;
const HEADER_CLOCK_SCALE: f32 = 0.48;
const NAME_TAG_H: i32 = 11;
const NAME_TAG_PADDING: i32 = 8;
const APP_ROW_Y: i32 = 36;
const WIFI_ROW_Y: i32 = 65;
const CALIBRATE_ROW_Y: i32 = 94;
const BACKLIGHT_ROW_Y: i32 = 123;
const CLOCK_FORMAT_ROW_Y: i32 = 152;
const CARE_ROW_Y: i32 = 181;
const TEST_ROW_Y: i32 = 210;
const RESET_ROW_Y: i32 = if TEST_BUILD { 239 } else { 210 };
const SETTINGS_ROW_H: i32 = 26;
const LIGHT_CONTROL_H: i32 = 36;
const TEST_TAB_Y: i32 = 41;
const TEST_CAT_Y: i32 = 74;
const TEST_FIRST_Y: i32 = 112;
const TEST_ROW_GAP: i32 = 27;
const TEST_ROW_H: i32 = 24;
const LIGHT_CONTROL_Y: i32 = 45;
const LIGHT_CONTROL_GAP: i32 = 42;
const LIGHT_BUTTON_W: i32 = 44;
const BACK_ROW_Y: i32 = 268;
const OPTION_ROW_H: i32 = 48;
const STAGE_Y: i32 = 0;
const STAGE_H: i32 = 206;
const NAV_Y: i32 = 268;
// Games keep their own title band above and buttons below.
const PLAY_Y: i32 = 63;
const PLAY_H: i32 = 199;
const ROOM_FLOOR_Y: i32 = STAGE_H - 27;
const ROOM_GROUND_SHIFT: i32 = ROOM_FLOOR_Y - 144;
const WINDOW_Y: i32 = 35 + ROOM_GROUND_SHIFT * 3 / 4;
const WINDOW_W: i32 = 58;
const WINDOW_H: i32 = 48;
const WALL_LIGHT_Y: i32 = 75;
const BRIGHT_WISH_MAX: f32 = 0.35;
const DARK_WISH_MIN: f32 = 0.70;
const CAT_NIGHT_SHADE: f32 = 0.5;
const BTN_Y: i32 = 268;
const BTN_H: i32 = 46;
const BTN_W: i32 = 72;
const BTN_X: [i32; 3] = [6, 84, 162];

const CAT_X: i32 = 120;
const FLOOR_Y: i32 = PLAY_H - 14;
const PERCH_HEIGHT: i32 = 48;
const POST_SCRATCH_MS: u32 = 3100;
const POST_STANDOFF: i32 = 20;
/// Below the name and clock chips.
const CHIPS_H: i32 = 40;
const BOX_X: i32 = 196;
const SHOP_ROW_Y: i32 = 70;
const SHOP_ROW_GAP: i32 = 53;
const ITEM_ROW_Y: i32 = 64;
const ITEM_ROW_GAP: i32 = 37;
const ITEM_ROW_H: i32 = 33;
const ROOMS_PER_PAGE: i32 = 4;
const ROOM_NAV_Y: i32 = 222;
const ROOM_NAV_H: i32 = 32;
const SPARE_ENTRY: i8 = -1;
const INVITE_ENTRY: i8 = -2;
const NAME_Y: i32 = 44;
const NAME_H: i32 = 36;
const PROFILE_H: i32 = 199;
const PROFILE_Y: i32 = 82;
const PROFILE_GAP: i32 = 23;
const PROFILE_ROW_H: i32 = 21;
const KEY_TOP: i32 = 88;
const KEY_W: i32 = 38;
const KEY_H: i32 = 34;
const KEYS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ <";
const TOY_ITEMS: [&str; 3] = ["Laser pointer", "Feather wand", "Toy ball"];
const TOY_PURCHASES: [Purchase; 3] = [Purchase::Laser, Purchase::Feather, Purchase::Ball];
const DECOR_ITEMS: [&str; 12] = [
    "Window perch",
    "Woven rug",
    "Hanging plant",
    "Cat bed",
    "Scratching post",
    "Lamp",
    "Wall picture",
    "Potted plant",
    "Desk drawers",
    "Fern",
    "Succulent",
    "Flowering pot",
];
const CLOTHES_ITEMS: [&str; Outfit::COUNT as usize] = [
    "",
    "Blue bandana",
    "Pink bow",
    "Red scarf",
    "Bell collar",
    "Green vest",
    "Knit cap",
    "The crown",
    "Raincoat",
    "Striped sweater",
    "A flower",
    "Party hat",
];
const OUTFIT_SHORT: [&str; Outfit::COUNT as usize] = [
    "", "Bandana", "Bow", "Scarf", "Bell", "Vest", "Cap", "Crown", "Raincoat", "Sweater", "Flower",
    "Party",
];
const ROOM_PAINTS: [u16; 6] = [
    rgb(198, 228, 250),
    rgb(220, 204, 241),
    rgb(190, 222, 198),
    rgb(242, 212, 177),
    rgb(242, 198, 205),
    rgb(224, 222, 206),
];
const PAINT_NAMES: [&str; 6] = ["Sky", "Lilac", "Sage", "Peach", "Rose", "Oat"];
const TOOLS: [Tool; 5] = [
    Tool::Hands,
    Tool::Brush,
    Tool::Laser,
    Tool::Feather,
    Tool::Ball,
];
const TOOL_NAMES: [&str; 5] = ["Hands", "Brush", "Laser", "Feather", "Ball"];
const HUNT_MS: u32 = 15000;
const COUNTDOWN_MS: u32 = 1800;
/// A catch this soon after the last one keeps the combo going.
const COMBO_MS: u32 = 1400;
const FISH_CATCH_MS: u32 = 25000;
const FISH_WIND_MS: u32 = 9000;
const FISH_STORM_MS: u32 = 17000;
/// Catches in a row that start a rush.
const FISH_ROW: u8 = 6;
/// A gull crosses from here on and takes the first fish it meets.
const GULL_FROM_MS: u32 = 10000;
const GULL_MS: u32 = 2600;
const GULL_Y: i32 = 92;
const RALLY_GOAL: i32 = 8;
const RALLY_MISS_LIMIT: i32 = 3;
const RALLY_PAWS_Y: i32 = 127;
const RALLY_CONTACT_X: [i32; 2] = [76, W - 76];
const DUO_DIFFICULTY_Y: i32 = 46;
const DUO_DIFFICULTY_H: i32 = 26;
const TREAT_GOAL: i32 = 10;
const TREAT_MISS_LIMIT: i32 = 3;
const TREAT_SWAP_MS: u32 = 125;
const TREAT_LANES_X: [i32; 2] = [60, 180];
const TREAT_LINE_Y: i32 = 121;

const BOARD_W: i32 = 9;
const BOARD_H: i32 = 7;
const TILE: i32 = 26;
const BOARD_X: i32 = (W - BOARD_W * TILE) / 2;
const BOARD_Y: i32 = 34;
const BOARD_STEP_MS: u32 = 140;
const POUNCE_MS: u32 = 640;
const IDLE_CLOCK_MS: u32 = 120000;
const CLOCK_FADE_MS: u32 = 900;
const PEEK_MS: u32 = 5000;
const WAKE_HOLD_MS: u32 = 1000;
const MOMENT_MS: u32 = 60_000;
const VISITOR_MS: u32 = 14_000;
const SOCIAL_APPROACH_MS: u32 = 1100;
const SOCIAL_SCENE_MS: u32 = 3600;
const SLEEP_POSE_MS: u32 = 13000;
const SLEEP_ROLL_MS: u32 = 1400;

// Pages, panels and the deck are a middle tone: ink on BG and tiles, cream on buttons and bars.
const BG: u16 = rgb(200, 187, 208);
const HEADER_BG: u16 = rgb(78, 66, 106);
const BUTTON: u16 = rgb(106, 90, 142);
const CREAM: u16 = rgb(244, 235, 224);
const BAR_BG: u16 = rgb(164, 150, 178);
const FLOOR_DAY: u16 = rgb(236, 214, 182);
const WALL_NIGHT: u16 = rgb(38, 42, 86);
const FLOOR_NIGHT: u16 = rgb(66, 58, 92);
const BTN_COLOR: [u16; 3] = [rgb(232, 164, 76), rgb(112, 186, 124), rgb(132, 146, 222)];

// Render into one strip while the panel sends the previous strip using DMA.
#[cfg(target_os = "none")]
pub const STRIP_ROWS: i32 = crate::panel::STRIP_ROWS as i32;
#[cfg(not(target_os = "none"))]
pub const STRIP_ROWS: i32 = 40;
pub const STRIP_BYTES: usize = (W * STRIP_ROWS * 2) as usize;

const GOOD_APP_GRUDGE_MS: u32 = 10 * 1000;
const GOAL_GRUDGE_MS: u32 = 5 * 60 * 1000;
const GRUDGE_MAX_MS: u32 = 15 * 60 * 1000;
const PROUD_MS: u32 = 2 * 60 * 1000;
const GOAL_LOVE: u8 = 15;
const TOY_BOTHER_DISTANCE: i32 = 48;
const BRIGHTNESS_IDLE: u8 = 50;
const BRIGHTNESS_NIGHT: u8 = 12;
const ACTIVE_FRAME_MS: u32 = 16;
const IDLE_DIM_MS: u32 = 90 * 1000;

mod theme {
    use crate::art::rgb;
    pub const INK: u16 = rgb(40, 34, 48);
    pub const WHITE: u16 = rgb(255, 255, 255);
    pub const FOOD: u16 = rgb(240, 140, 60);
    pub const PLAY: u16 = rgb(235, 70, 80);
    pub const ENERGY: u16 = rgb(250, 200, 60);
    pub const LOVE: u16 = rgb(255, 150, 170);
    pub const HEALTH: u16 = rgb(53, 137, 95);
    pub const GOOD: u16 = rgb(90, 200, 120);
    pub const LOW: u16 = rgb(250, 200, 60);
    pub const CRITICAL: u16 = rgb(235, 70, 80);
    pub const fn level(pct: i32) -> u16 {
        if pct > 50 {
            GOOD
        } else if pct > 25 {
            LOW
        } else {
            CRITICAL
        }
    }
}

fn shade(c: u16) -> u16 {
    let r = (c >> 11) & 0x1F;
    let g = (c >> 5) & 0x3F;
    let b = c & 0x1F;
    ((r * 2 / 3) << 11) | ((g * 2 / 3) << 5) | (b * 2 / 3)
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn sleeping_roll(elapsed: u32) -> f32 {
    let pose = elapsed / SLEEP_POSE_MS;
    let shift = ease(1.0f32.min((elapsed % SLEEP_POSE_MS) as f32 / SLEEP_ROLL_MS as f32));
    if pose == 0 {
        0.0
    } else if !pose.is_multiple_of(2) {
        shift
    } else {
        1.0 - shift
    }
}

#[derive(Clone, Copy)]
struct PounceFrame {
    travel: f32,
    lift: f32,
    reach: f32,
}

fn pounce_frame(progress: f32) -> PounceFrame {
    if progress < 0.28 {
        return PounceFrame {
            travel: 0.0,
            lift: 0.0,
            reach: -ease(progress / 0.28),
        };
    }
    if progress < 0.77 {
        let air = (progress - 0.28) / 0.49;
        let arc = 4.0 * air * (1.0 - air);
        return PounceFrame {
            travel: air * (2.0 - air),
            lift: arc,
            reach: arc - 0.0f32.max(1.0 - air * 5.0),
        };
    }
    PounceFrame {
        travel: 1.0,
        lift: 0.0,
        reach: -0.55 * sinf((progress - 0.77) / 0.23 * PI),
    }
}

fn blend(day: u16, night: u16, darkness: f32) -> u16 {
    let r = lround((day >> 11) as f32 * (1.0 - darkness) + (night >> 11) as f32 * darkness);
    let g =
        lround(((day >> 5) & 63) as f32 * (1.0 - darkness) + ((night >> 5) & 63) as f32 * darkness);
    let b = lround((day & 31) as f32 * (1.0 - darkness) + (night & 31) as f32 * darkness);
    ((r << 11) | (g << 5) | b) as u16
}

// Stat icon from the shared artwork, blended over bg.
fn draw_stat_icon(g: &mut Gfx, cx: i32, cy: i32, icon: &[icons::Layer], stat: u16, bg: u16) {
    const S: usize = (icons::SIZE * icons::SIZE) as usize;
    let mut pixels = [bg; S];
    for layer in icon {
        let color = match layer.role {
            icons::Role::Stat => stat,
            icons::Role::Ink => theme::INK,
            icons::Role::White => theme::WHITE,
        };
        for (pixel, &alpha) in pixels.iter_mut().zip(layer.alpha.iter()) {
            if alpha != 0 {
                *pixel = blend(*pixel, color, alpha as f32 / 15.0);
            }
        }
    }
    let x0 = cx - icons::SIZE / 2;
    let y0 = cy - icons::SIZE / 2;
    for (i, &pixel) in pixels.iter().enumerate() {
        let i = i as i32;
        g.draw_pixel(x0 + i % icons::SIZE, y0 + i / icons::SIZE, pixel);
    }
}

/// Local minutes since midnight, or None while the clock is unset.
fn local_minute() -> Option<i32> {
    let now = time();
    if now < CLOCK_SET {
        return None;
    }
    let local = tz::local(now);
    Some((local.hour * 60 + local.minute) as i32)
}

fn daylight_darkness(asleep: bool) -> f32 {
    let now = time();
    if now < CLOCK_SET {
        return if asleep { 1.0 } else { 0.0 };
    }
    let local = tz::local(now);
    let minute = (local.hour * 60 + local.minute) as f32 + local.second as f32 / 60.0;
    let dawn = ((420.0 - minute) / 60.0).clamp(0.0, 1.0);
    let dusk = ((minute - 1080.0) / 60.0).clamp(0.0, 1.0);
    dawn.max(dusk)
}

fn anim_length(r: Reaction) -> u32 {
    match r {
        Reaction::Eat => 2200,
        Reaction::Play => 2000,
        Reaction::Purr => 1500,
        Reaction::None => 0,
        _ => 1600,
    }
}

fn cat_scale(s: Stage) -> f32 {
    match s {
        Stage::Kitten => 0.47,
        Stage::Young => 0.52,
        Stage::Adult => 0.56,
    }
}

const COAT_NAMES: [&str; 12] = [
    "Ginger",
    "Lilac",
    "Gray",
    "Cream",
    "Tuxedo",
    "Calico",
    "Seal point",
    "Black",
    "Snow",
    "Chocolate",
    "Silver",
    "Blue",
];
const BODY_NAMES: [&str; 4] = ["Classic", "Slim", "Stocky", "Fluffy"];
const EAR_NAMES: [&str; 4] = ["Pointed", "Tall", "Rounded", "Folded"];
const BELLY_NAMES: [&str; 5] = ["Natural", "Solid", "Bib", "Spotted", "Round"];
const GENDER_NAMES: [&str; 2] = ["Female", "Male"];

struct Appearance {
    fur: u16,
    stripe: u16,
    iris: u16,
    belly: u16,
    markings: art::Markings,
    natural_belly: BellyType,
}

const fn look(
    fur: u16,
    stripe: u16,
    iris: u16,
    belly: u16,
    markings: art::Markings,
    natural_belly: BellyType,
) -> Appearance {
    Appearance {
        fur,
        stripe,
        iris,
        belly,
        markings,
        natural_belly,
    }
}

// cat_looks.h, generated by design/generate.py on the Arduino side.
const LOOKS: [Appearance; 12] = {
    use BellyType::*;
    use art::Markings::*;
    [
        look(
            rgb(247, 160, 70),
            rgb(205, 110, 40),
            rgb(120, 200, 90),
            rgb(255, 220, 170),
            Tabby,
            Bib,
        ),
        look(
            rgb(158, 143, 190),
            rgb(103, 85, 139),
            rgb(246, 194, 79),
            rgb(187, 174, 214),
            art::Markings::Solid,
            BellyType::Solid,
        ),
        look(
            rgb(151, 174, 179),
            rgb(74, 96, 110),
            rgb(123, 217, 181),
            rgb(206, 223, 224),
            art::Markings::Solid,
            Bib,
        ),
        look(
            rgb(247, 221, 163),
            rgb(170, 132, 86),
            rgb(117, 183, 229),
            rgb(200, 159, 110),
            Tabby,
            Spotted,
        ),
        look(
            rgb(56, 54, 68),
            rgb(79, 73, 88),
            rgb(143, 213, 108),
            rgb(255, 248, 238),
            Tuxedo,
            Bib,
        ),
        look(
            rgb(246, 225, 200),
            rgb(215, 119, 55),
            rgb(209, 178, 84),
            rgb(204, 128, 86),
            Calico,
            Spotted,
        ),
        look(
            rgb(221, 190, 146),
            rgb(87, 62, 65),
            rgb(106, 191, 246),
            rgb(242, 216, 180),
            Point,
            Bib,
        ),
        look(
            rgb(54, 56, 70),
            rgb(84, 83, 101),
            rgb(238, 164, 82),
            rgb(115, 112, 128),
            art::Markings::Solid,
            BellyType::Solid,
        ),
        look(
            rgb(246, 246, 239),
            rgb(202, 208, 220),
            rgb(100, 181, 228),
            rgb(196, 211, 217),
            art::Markings::Solid,
            BellyType::Solid,
        ),
        look(
            rgb(142, 93, 72),
            rgb(77, 48, 48),
            rgb(172, 213, 98),
            rgb(209, 159, 123),
            art::Markings::Solid,
            Bib,
        ),
        look(
            rgb(196, 199, 205),
            rgb(79, 88, 102),
            rgb(130, 207, 155),
            rgb(128, 137, 157),
            Tabby,
            Spotted,
        ),
        look(
            rgb(95, 126, 162),
            rgb(58, 76, 116),
            rgb(234, 188, 95),
            rgb(156, 184, 204),
            art::Markings::Solid,
            Bib,
        ),
    ]
};
const HEADS: [f32; 4] = [33.0, 28.0, 36.0, 36.0];
const WIDTHS: [f32; 4] = [28.0, 23.0, 34.0, 37.0];
const HEIGHTS: [f32; 4] = [24.0, 25.0, 25.0, 28.0];

fn color_cat(pose: &mut CatPose, coat: Coat, features: CatFeatures) {
    let look = &LOOKS[coat as usize];
    pose.fur = look.fur;
    pose.stripe = look.stripe;
    pose.iris = look.iris;
    pose.markings = look.markings;
    pose.belly = look.belly;
    pose.belly_type = if features.belly == BellyType::Natural {
        look.natural_belly
    } else {
        features.belly
    };
    pose.ears = features.ears;
    let body = features.body as usize;
    pose.head_width = HEADS[body];
    pose.torso_width = WIDTHS[body];
    pose.torso_height = HEIGHTS[body];
    pose.fluffy = features.body == BodyType::Fluffy;
}

/// Coat, features, clothes and the vet's cone of a cat in the household.
fn dress_cat(pose: &mut CatPose, pet: &Pet, cat: u8) {
    color_cat(pose, pet.coat(cat), pet.features(cat));
    pose.worn = pet.worn(cat);
    pose.cone = pet.wears_cone(cat);
}

fn draw_shop_preview(g: &mut Gfx, x: i32, y: i32, item: i32, furniture: bool) {
    let wood = rgb(199, 153, 108);
    let leaf = rgb(115, 184, 140);
    let blue = rgb(105, 176, 227);
    if furniture {
        match Decor::from(item as u8) {
            Decor::Perch => {
                g.draw_rect(x - 8, y - 9, 17, 14, blue);
                g.draw_fast_vline(x, y - 9, 13, blue);
                g.fill_round_rect(x - 11, y + 6, 23, 4, 2, wood);
            }
            Decor::Rug => {
                g.fill_ellipse(x, y + 3, 11, 6, blue);
                g.draw_ellipse(x, y + 3, 8, 3, pal::WHITE);
            }
            Decor::Plant => {
                g.draw_fast_vline(x, y - 10, 10, wood);
                g.fill_ellipse(x - 4, y, 5, 3, leaf);
                g.fill_ellipse(x + 4, y - 2, 5, 3, leaf);
                g.fill_round_rect(x - 6, y + 2, 13, 7, 3, wood);
            }
            Decor::Bed => {
                g.fill_round_rect(x - 11, y - 4, 23, 13, 5, pal::PINK);
                g.fill_ellipse(x, y, 8, 3, rgb(237, 192, 213));
            }
            Decor::Post => {
                g.fill_rect(x - 3, y - 7, 7, 14, wood);
                let mut offset = -4;
                while offset <= 5 {
                    g.draw_fast_hline(x - 3, y + offset, 7, pal::PAPER);
                    offset += 3;
                }
                g.fill_round_rect(x - 9, y + 7, 19, 3, 1, wood);
                g.fill_round_rect(x - 7, y - 9, 15, 3, 1, wood);
            }
            Decor::Lamp => {
                g.draw_fast_vline(x, y, 9, wood);
                g.fill_triangle(x - 8, y + 1, x + 8, y + 1, x, y - 9, pal::YELLOW);
                g.draw_fast_hline(x - 5, y + 9, 11, wood);
            }
            Decor::Picture => {
                g.fill_round_rect(x - 9, y - 8, 18, 16, 2, wood);
                g.fill_rect(x - 7, y - 6, 14, 12, blue);
                g.fill_triangle(x - 6, y + 5, x + 6, y + 5, x + 1, y - 3, leaf);
            }
            Decor::PottedPlant => {
                g.draw_fast_vline(x, y - 8, 14, leaf);
                g.fill_ellipse(x - 4, y - 5, 5, 3, leaf);
                g.fill_ellipse(x + 4, y - 7, 5, 3, leaf);
                g.fill_round_rect(x - 6, y + 2, 13, 8, 3, wood);
            }
            Decor::Drawers => {
                g.fill_round_rect(x - 10, y - 8, 21, 17, 3, wood);
                for dy in [-4, 4] {
                    g.draw_fast_hline(x - 4, y + dy, 9, pal::PAPER);
                }
            }
            Decor::Fern => {
                for dx in [-5i32, 0, 5] {
                    g.fill_ellipse(x + dx, y - dx.abs(), 4, 4, leaf);
                }
                g.fill_round_rect(x - 6, y + 2, 13, 8, 3, wood);
            }
            Decor::Succulent => {
                for dx in [-4i32, 0, 4] {
                    g.fill_ellipse(x + dx, y - 3 + dx.abs() / 2, 3, 6, rgb(104, 171, 144));
                }
                g.fill_round_rect(x - 6, y + 3, 13, 7, 2, blue);
            }
            Decor::Flowers => {
                for dx in [-5, 0, 5] {
                    g.draw_line(x, y + 4, x + dx, y - 5, leaf);
                    g.fill_circle(x + dx, y - 5 - if dx == 0 { 3 } else { 0 }, 3, pal::PINK);
                }
                g.fill_round_rect(x - 6, y + 3, 13, 7, 2, wood);
            }
        }
        return;
    }
    match item {
        0 => {
            art::wide_line(g, x - 8, y + 6, x + 4, y - 3, 5.0, blue);
            g.fill_circle(x + 9, y - 7, 2, pal::RED);
        }
        1 => {
            g.draw_line(x - 8, y + 9, x + 8, y - 8, wood);
            g.fill_ellipse(x + 5, y - 4, 5, 4, pal::PINK);
        }
        2 => art::draw_ball(g, x, y, 8, pal::RED),
        3 => {
            let pose = CatPose {
                scale: 0.23,
                ..CatPose::default()
            };
            art::draw_cat_sitting(g, x, y + 11, &pose);
        }
        4 => {
            g.fill_rect(x - 8, y - 1, 17, 10, wood);
            g.fill_triangle(x - 11, y, x, y - 10, x + 11, y, pal::PINK);
            g.fill_rect(x - 2, y + 3, 5, 6, rgb(90, 66, 85));
        }
        _ => {}
    }
}

const CLOCK_DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];

/// formatClock: the digits and the AM/PM period ("" for 24-hour or no clock).
fn format_clock(minute: Option<i32>, twelve_hour: bool) -> (Text<6>, &'static str) {
    let Some(minute) = minute else {
        return (text!(6, "--:--"), "");
    };
    let hour = minute / 60;
    if !twelve_hour {
        return (text!(6, "{:02}:{:02}", hour, minute % 60), "");
    }
    (
        text!(6, "{}:{:02}", (hour + 11) % 12 + 1, minute % 60),
        if hour < 12 { "AM" } else { "PM" },
    )
}

/// `show` fades the digits in from `ground`.
#[allow(clippy::too_many_arguments)]
fn draw_lcd_clock(
    target: &mut Gfx,
    clock: &str,
    period: &str,
    x: i32,
    y: i32,
    scale: f32,
    ground: u16,
    show: f32,
) {
    let on = blend(ground, rgb(245, 248, 225), show);
    let shadow = blend(ground, rgb(39, 43, 49), show);
    const SEGMENTS: [[i32; 4]; 7] = [
        [4, -20, 19, -20],
        [23, -16, 23, -4],
        [23, 4, 23, 16],
        [4, 20, 19, 20],
        [0, 4, 0, 16],
        [0, -16, 0, -4],
        [4, 0, 19, 0],
    ];
    let thickness = 1.max(lround(2.0 * scale));
    let beveled = 1.max(lround(2.3 * scale));
    let draw_segment = |target: &mut Gfx, x0: i32, y0: i32, x1: i32, y1: i32, color: u16| {
        if y0 == y1 {
            target.fill_rect(
                x0 + beveled,
                y0 - thickness,
                x1 - x0 - 2 * beveled + 1,
                2 * thickness + 1,
                color,
            );
            target.fill_triangle(
                x0,
                y0,
                x0 + beveled,
                y0 - thickness,
                x0 + beveled,
                y0 + thickness,
                color,
            );
            target.fill_triangle(
                x1,
                y1,
                x1 - beveled,
                y1 - thickness,
                x1 - beveled,
                y1 + thickness,
                color,
            );
        } else {
            target.fill_rect(
                x0 - thickness,
                y0 + beveled,
                2 * thickness + 1,
                y1 - y0 - 2 * beveled + 1,
                color,
            );
            target.fill_triangle(
                x0,
                y0,
                x0 - thickness,
                y0 + beveled,
                x0 + thickness,
                y0 + beveled,
                color,
            );
            target.fill_triangle(
                x1,
                y1,
                x1 - thickness,
                y1 - beveled,
                x1 + thickness,
                y1 - beveled,
                color,
            );
        }
    };
    let offset = if scale >= 1.0 { 2 } else { 1 };
    const DIGIT_STEP: i32 = 34;
    const COLON_STEP: i32 = 16;
    let digits = clock.len() as i32 - 1;
    let period_width = if period.is_empty() { 0 } else { 12 };
    let width = ((digits - 1) * DIGIT_STEP + COLON_STEP + 23) as f32 * scale
        + period_width as f32
        + if period.is_empty() { 0.0 } else { 4.0 };
    let mut left = x as f32 - width / 2.0;
    for &digit in clock.as_bytes() {
        if digit == b':' {
            for dot in [-6.0f32, 6.0] {
                let cx = lround(left + 3.0 * scale);
                let cy = lround(y as f32 + dot * scale);
                target.fill_rect(
                    cx - thickness + offset,
                    cy - thickness + offset,
                    2 * thickness + 1,
                    2 * thickness + 1,
                    shadow,
                );
                target.fill_rect(
                    cx - thickness,
                    cy - thickness,
                    2 * thickness + 1,
                    2 * thickness + 1,
                    on,
                );
            }
            left += COLON_STEP as f32 * scale;
            continue;
        }
        let mask = if digit == b'-' {
            0x40
        } else {
            CLOCK_DIGITS[(digit - b'0') as usize]
        };
        for (i, spec) in SEGMENTS.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let x0 = lround(left + spec[0] as f32 * scale);
            let x1 = lround(left + spec[2] as f32 * scale);
            let y0 = lround(y as f32 + spec[1] as f32 * scale);
            let y1 = lround(y as f32 + spec[3] as f32 * scale);
            draw_segment(
                target,
                x0 + offset,
                y0 + offset,
                x1 + offset,
                y1 + offset,
                shadow,
            );
            draw_segment(target, x0, y0, x1, y1, on);
        }
        left += DIGIT_STEP as f32 * scale;
    }
    if !period.is_empty() {
        target.set_font(Font::Font0);
        target.set_text_datum(Datum::MiddleLeft);
        target.set_text_color(on);
        target.draw_string(period, lround(x as f32 + width / 2.0) - period_width, y);
    }
}

fn stage_name(s: Stage) -> &'static str {
    match s {
        Stage::Kitten => "Kitten",
        Stage::Young => "Young cat",
        Stage::Adult => "Adult cat",
    }
}

/// Draws the 96x96 portrait; top skips that many rows, for rendering in strips.
pub fn render_cat_portrait(target: &mut Gfx, pet: &Pet, cat: u8, top: i32, sulking: bool) {
    let mut pose = CatPose {
        scale: cat_scale(pet.stage_of(cat)),
        ..CatPose::default()
    };
    dress_cat(&mut pose, pet, cat);
    pose.eyes = if pet.sleeping_cat(cat) {
        art::Eyes::Closed
    } else if sulking {
        pose.mouth = art::Mouth::Frown;
        pose.blush = false;
        art::Eyes::Grumpy
    } else {
        art::Eyes::Open
    };
    art::draw_cat_pose(
        target,
        45,
        86 - top,
        &pose,
        if pet.sleeping_cat(cat) { 1.0 } else { 0.0 },
        0.0,
        0.0,
        1,
        0.0,
        0.0,
        false,
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Play,
    BugHunt,
    Options,
    Shop,
    Name,
    Rooms,
    Items,
    Stats,
    ConfirmReset,
    Invite,
    Games,
    FishCatch,
    Maze,
    ToyPuzzle,
    Levels,
    YarnRally,
    TreatTeam,
    Care,
    Paint,
    PlaceDecor,
    Profile,
    InviteGuest,
    Shelter,
    Rehome,
    ConfirmRehome,
    Backlight,
    Test,
    AppDownload,
    Scene,
    Dress,
    Finds,
    Shelf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    None,
    Feed,
    PlayBtn,
    Sleep,
    Cat,
    OtherCat,
    Header,
    Yes,
    No,
    Options,
    WiFi,
    Calibrate,
    Reset,
    Shop,
    Rooms,
    Items,
    Perch,
    Back,
    Stats,
    Post,
    Care,
    Light,
    Shade,
    Backlight,
    ClockFormat,
    Test,
    AppDownload,
    Status,
    Bubble,
    Box,
    Shelf,
    Fallen,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LaserMood {
    Watch,
    Stalk,
    Ignore,
    Annoyed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Hands,
    Brush,
    Laser,
    Feather,
    Ball,
}

// Saved as a number in CatLife, so new wishes go last. Clothes follow Outfit's order.
byte_enum!(Wish {
    None,
    Brush,
    Play,
    Perch,
    Nap,
    Pet,
    Visit,
    Bright,
    Dark,
    Ball,
    Feather,
    Laser,
    PlayWithCat,
    Eat,
    Toy,
    Bandana,
    Bow,
    Scarf,
    Bell,
    Vest,
    Cap,
    Crown,
    Raincoat,
    Sweater,
    Flower,
    PartyHat
});

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ShopTab {
    Toys,
    Furniture,
    Clothes,
    Services,
    Finds,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum DuoPhase {
    #[default]
    Ready,
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DuoDifficulty {
    Easy,
    Normal,
    Hard,
}

/// What the device must do after an update: things the UI cannot do itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    None,
    ConfigureWiFi,
    CancelWiFiSetup,
    RecalibrateTouch,
    ClearDeviceSettings,
    Restart,
}

/// Settings the Arduino build kept in its own Preferences namespaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BacklightSettings {
    pub day: u8,
    pub night: u8,
    pub start: u8, // half hours since midnight
    pub end: u8,
    pub enabled: u8,
}

impl Default for BacklightSettings {
    fn default() -> Self {
        Self {
            day: 80,
            night: 25,
            start: 44,
            end: 14,
            enabled: 0,
        }
    }
}

impl BacklightSettings {
    pub fn valid(&self) -> bool {
        (5..=100).contains(&self.day)
            && (5..=100).contains(&self.night)
            && self.start < 48
            && self.end < 48
            && self.enabled <= 1
    }
}

#[derive(Clone, Copy, Default)]
struct FallingItem {
    born: u32,
    x: f32,
    y: f32,
    speed: f32,
    sway: f32,
    kind: Drop,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Drop {
    #[default]
    Fish,
    /// Quick and swinging, worth two.
    Minnow,
    Gold,
    Boot,
    /// Stings.
    Jelly,
    /// Slows time.
    Bubble,
}

#[derive(Clone, Copy)]
struct RallyBall {
    right: bool,
    flight_at: u32,
    duration: u16,
    from_x: i32,
    from_y: i32,
}

impl Default for RallyBall {
    fn default() -> Self {
        Self {
            right: true,
            flight_at: 0,
            duration: 0,
            from_x: 0,
            from_y: 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Rally {
    phase: DuoPhase,
    other: u8,
    hits: u8,
    misses: u8,
    endless: bool,
    balls: [RallyBall; 2],
    hit_at: [u32; 2],
}

#[derive(Clone, Copy, Default)]
struct TreatTeam {
    phase: DuoPhase,
    other: u8,
    caught: u8,
    missed: u8,
    wave: u8,
    lanes: u8,
    chicken: u8,
    first_lane: u8,
    caught_lanes: u8,
    /// Lanes with a quick gold treat, worth three and free to miss.
    gold: u8,
    endless: bool,
    swapped: bool,
    swapping: bool,
    drop_at: [u32; 2],
    swap_at: u32,
    resolved_at: [u32; 2],
}

const MAZE_W: usize = 13;
const MAZE_H: usize = 9;

#[derive(Clone, Copy, Default)]
struct NameTag {
    x: i32,
    y: i32,
    width: i32,
}

#[derive(Clone, Copy)]
struct Animation {
    kind: Reaction,
    at: u32,
    duration: u32,
    approach: u32,
    meal_from: f32,
    bowl_x: i32,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            kind: Reaction::None,
            at: 0,
            duration: 0,
            approach: 0,
            meal_from: 0.0,
            bowl_x: 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Interaction {
    last_at: u32,
    break_until: u32,
    angry_until: u32,
    load: u8,
}

#[derive(Clone, Copy)]
struct RoomBall {
    x: f32,
    speed: f32,
    play_at: u32,
    last_play: u32,
    invitation_at: u32,
    invited_cat: u8,
    player: u8,
    placed: bool,
}

impl Default for RoomBall {
    fn default() -> Self {
        Self {
            x: 135.0,
            speed: 0.0,
            play_at: 0,
            last_play: 0,
            invitation_at: 0,
            invited_cat: 0,
            player: 0,
            placed: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Pounce {
    from: f32,
    to: f32,
    start: u32,
    duration: u32,
    lift: f32,
    reaches_up: bool,
}

impl Default for Pounce {
    fn default() -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            start: 0,
            duration: 0,
            lift: 18.0,
            reaches_up: false,
        }
    }
}

impl Pounce {
    fn new(from: f32, to: f32, start: u32, duration: u32) -> Self {
        Self {
            from,
            to,
            start,
            duration,
            ..Self::default()
        }
    }
    fn active(&self) -> bool {
        self.duration != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BugKind {
    Ladybug,
    Bee,
    Butterfly,
}

/// What the card after a round shows.
#[derive(Clone, Copy, Default)]
struct RoundResult {
    title: &'static str,
    score: u8,
    coins: u8,
    record: bool,
}

#[derive(Clone, Copy)]
struct Bug {
    born: u32,
    x: i32,
    y: i32,
    kind: BugKind,
    live: bool,
}

impl Default for Bug {
    fn default() -> Self {
        Self {
            born: 0,
            x: 0,
            y: 0,
            kind: BugKind::Ladybug,
            live: false,
        }
    }
}

pub struct Ui<'a> {
    lcd: Gfx<'a>,
    pub pet: Pet,
    stage: Pen,
    strip: &'a mut [u8],
    pub request: Request,
    pub settings_changed: bool,

    mode: Mode,
    scene: scenes::Scene,
    scene_at: u32,
    scene_step: u8,
    scene_text: &'static str,
    tests_done: u8,
    toast: Text<40>,
    toast_gold: bool,
    toast_at: u32,
    status: Option<deck::Status>,
    bubble: Option<deck::Bubble>,
    shown_deck: Option<deck::DeckState>,
    shown_nav: Option<deck::NavState>,
    profile_page: u8,
    shop_page: u8,
    finds_page: u8,
    shelf_place: u8,
    dress_tab: u8,
    gold_at: [u32; N],
    wish_paid: u8,
    leap: scenes::Leap,
    peek_at: u32,
    down_at: u32,
    next_moment: u32,
    fall_at: u32,
    visitor_at: u32,
    visitor_find: u8,
    test_tab: u8,
    test_other: u8,
    seen_revision: u32,
    phone_since: u32,
    over_since: u32,
    grudge_until: u32,
    proud_until: u32,
    pub clock_12_hour: bool,
    shown_minute: Option<Option<i32>>,
    idle_clock_at: u32,
    clock_ground: u16,
    feedback_cat: u8,
    last_love: i32,
    love_delta: i32,
    feedback_at: u32,
    name_return: Mode,
    shop_tab: ShopTab,
    placing_decor: Decor,
    decor_preview_x: i32,
    falling: [FallingItem; 10],
    gull_at: u32,
    /// The gull carries a fish, or is done.
    gull_fed: bool,
    fish_row: u8,
    fish_rush_until: u32,
    fish_slow_until: u32,
    next_drop: u32,
    fish_frame: u32,
    fish_score: u8,
    fish_target: i32,
    rally: Rally,
    duo_difficulty: [DuoDifficulty; 2],
    treats: TreatTeam,
    maze: maze::Maze,
    squeak_at: u32,
    squeak_tile: i16,
    toys: toys::ToyGame,
    toy_hold_stopped: bool,
    levels_page: u8,
    queued_tile: i16,
    board_move_at: u32,
    board_complete_at: u32,
    board_blocked_until: u32,
    board_opened_at: u32,
    shelter_day: u32,
    shelter_selection: i8,
    rehome_page: u8,
    rehome_cat: u8,
    name_draft: Text<NAME_CAPACITY>,
    room_cat: u8,
    room_light: [bool; N],
    room_shade: [bool; N],
    rooms_page: u8,
    family_room: bool,
    other_cat: u8,
    draft_coat: Coat,
    draft_features: CatFeatures,
    draft_gender: Gender,
    creating_cat: bool,
    host_draft: u8,
    visiting: bool,
    name_tags: [NameTag; N],
    social: Social,
    social_at: u32,
    next_social_at: u32,
    social_from: f32,
    social_other_from: f32,
    social_direction: i32,

    // touch
    touching: bool,
    swallow: bool,
    down_hit: Hit,
    last_touch: u32,
    pressed_btn: i8,
    pressed_until: u32,

    // animation
    reactions: [Animation; N],
    last_frame: u32,
    next_blink: u32,
    blink_until: u32,
    next_look: u32,
    look: i8,
    cat_x: f32,
    other_x: f32,
    other_walk_from: f32,
    other_walk_to: f32,
    other_walk_at: u32,
    other_perch_height: f32,
    other_perch_goal: bool,
    other_settle: f32,
    other_sleep_started: u32,
    other_was_asleep: bool,
    walk_start: f32,
    walk_target: i32,
    walk_direction: i32,
    walk_phase: f32,
    walk_blend: f32,
    room_frame: u32,
    last_walk: u32,
    sleep_started: u32,
    was_asleep: bool,
    settle: f32,
    sleep_roll: f32,
    darkness: f32,
    shade_position: f32,
    perch_height: f32,
    perch_goal: bool,
    next_scratch_at: [u32; N],
    post_requested: [bool; N],
    interactions: [Interaction; N],
    tool: Tool,
    brush_held: bool,
    brush_x: i32,
    brush_y: i32,
    brush_stroke_x: i32,
    brush_stroke_y: i32,
    wishes: [Wish; N],
    wish_at: [u32; N],
    wish_done_at: u32,
    balls: [RoomBall; N],
    laser_held: bool,
    laser_x: i32,
    laser_y: i32,
    laser_play_credited: bool,
    laser_held_at: u32,
    laser_near_at: u32,
    laser_landed_at: u32,
    laser_sample_at: u32,
    laser_sample_x: i32,
    laser_sample_y: i32,
    laser_motion_direction: i32,
    laser_speed: f32,
    laser_agitation: f32,
    laser_mood: LaserMood,
    laser_pounces: [Pounce; N],
    hunt_pounce: Pounce,

    hunt_start: u32,
    /// Three to catch, then three bees.
    bugs: [Bug; 6],
    hunt_target: i32,
    next_bug_at: u32,
    next_bee_at: u32,
    hunt_cat_x: f32,
    catch_at: u32,
    catch_x: i32,
    catch_y: i32,
    catch_points: i8,
    combo: u8,
    stun_until: u32,
    butterfly_at: u32,
    result: RoundResult,
    hunt_paid: bool,
    caught: u8,

    pub backlight: BacklightSettings,
    pub saved_backlight: BacklightSettings,
    backlight_clock_minute: i64,
    backlight_local_minute: i16,
    backlight_preview: i8,
    active_brightness: u8,
    pub brightness: u8,
    last_fade: u32,
    pub led: bool,
    wifi_setup: bool,
    wifi_setup_result: u8,
}

impl<'a> Ui<'a> {
    pub fn new(sink: &'a mut dyn crate::gfx::Sink, strip: &'a mut [u8], pet: Pet) -> Self {
        Self {
            lcd: Gfx::new(Pen::new(W, 320), sink),
            pet,
            stage: Pen::new(W, STAGE_H),
            strip,
            request: Request::None,
            settings_changed: false,
            mode: Mode::Play,
            scene: scenes::Scene::None,
            scene_at: 0,
            scene_step: 0,
            scene_text: "",
            tests_done: 0,
            toast: Text::new(),
            toast_gold: false,
            toast_at: 0,
            status: None,
            bubble: None,
            shown_deck: None,
            shown_nav: None,
            profile_page: 0,
            shop_page: 0,
            finds_page: 0,
            shelf_place: 0,
            dress_tab: 0,
            gold_at: [0; N],
            wish_paid: 0,
            leap: scenes::Leap { kind: 0, at: 0 },
            peek_at: 0,
            down_at: 0,
            next_moment: 0,
            fall_at: 0,
            visitor_at: 0,
            visitor_find: 0,
            test_tab: 0,
            test_other: 0,
            seen_revision: 0,
            phone_since: 0,
            over_since: 0,
            grudge_until: 0,
            proud_until: 0,
            clock_12_hour: false,
            shown_minute: None,
            idle_clock_at: 0,
            clock_ground: BG,
            feedback_cat: 255,
            last_love: 0,
            love_delta: 0,
            feedback_at: 0,
            name_return: Mode::Options,
            shop_tab: ShopTab::Toys,
            placing_decor: Decor::Perch,
            decor_preview_x: 104,
            falling: [FallingItem::default(); 10],
            gull_at: 0,
            gull_fed: false,
            fish_row: 0,
            fish_rush_until: 0,
            fish_slow_until: 0,
            next_drop: 0,
            fish_frame: 0,
            fish_score: 0,
            fish_target: 120,
            rally: Rally::default(),
            duo_difficulty: [DuoDifficulty::Normal; 2],
            treats: TreatTeam::default(),
            maze: maze::Maze::EMPTY,
            squeak_at: 0,
            squeak_tile: 0,
            toys: toys::ToyGame::new(0),
            toy_hold_stopped: false,
            levels_page: 0,
            queued_tile: -1,
            board_move_at: 0,
            board_complete_at: 0,
            board_blocked_until: 0,
            board_opened_at: 0,
            shelter_day: 0,
            shelter_selection: -1,
            rehome_page: 0,
            rehome_cat: 0,
            name_draft: Text::new(),
            room_cat: 0,
            room_light: [false; N],
            room_shade: [false; N],
            rooms_page: 0,
            family_room: true,
            other_cat: 0,
            draft_coat: Coat::Ginger,
            draft_features: CatFeatures::default(),
            draft_gender: Gender::Female,
            creating_cat: false,
            host_draft: 0,
            visiting: false,
            name_tags: [NameTag::default(); N],
            social: Social::None,
            social_at: 0,
            next_social_at: 0,
            social_from: 0.0,
            social_other_from: 0.0,
            social_direction: 1,
            touching: false,
            swallow: false,
            down_hit: Hit::None,
            last_touch: 0,
            pressed_btn: -1,
            pressed_until: 0,
            reactions: [Animation::default(); N],
            last_frame: 0,
            next_blink: 0,
            blink_until: 0,
            next_look: 0,
            look: 0,
            cat_x: 120.0,
            other_x: 175.0,
            other_walk_from: 175.0,
            other_walk_to: 175.0,
            other_walk_at: 0,
            other_perch_height: 0.0,
            other_perch_goal: false,
            other_settle: 0.0,
            other_sleep_started: 0,
            other_was_asleep: false,
            walk_start: 120.0,
            walk_target: 120,
            walk_direction: 1,
            walk_phase: 0.0,
            walk_blend: 0.0,
            room_frame: 0,
            last_walk: 0,
            sleep_started: 0,
            was_asleep: false,
            settle: 0.0,
            sleep_roll: 0.0,
            darkness: 0.0,
            shade_position: 0.0,
            perch_height: 0.0,
            perch_goal: false,
            next_scratch_at: [0; N],
            post_requested: [false; N],
            interactions: [Interaction::default(); N],
            tool: Tool::Hands,
            brush_held: false,
            brush_x: 0,
            brush_y: 0,
            brush_stroke_x: 0,
            brush_stroke_y: 0,
            wishes: [Wish::None; N],
            wish_at: [0; N],
            wish_done_at: 0,
            balls: [RoomBall::default(); N],
            laser_held: false,
            laser_x: 0,
            laser_y: 0,
            laser_play_credited: false,
            laser_held_at: 0,
            laser_near_at: 0,
            laser_landed_at: 0,
            laser_sample_at: 0,
            laser_sample_x: 0,
            laser_sample_y: 0,
            laser_motion_direction: 0,
            laser_speed: 0.0,
            laser_agitation: 0.0,
            laser_mood: LaserMood::Watch,
            laser_pounces: [Pounce::default(); N],
            hunt_pounce: Pounce::default(),
            hunt_start: 0,
            bugs: [Bug::default(); 6],
            hunt_target: -1,
            next_bug_at: 0,
            next_bee_at: 0,
            hunt_cat_x: 120.0,
            catch_at: 0,
            catch_x: 0,
            catch_y: 0,
            catch_points: 0,
            combo: 0,
            stun_until: 0,
            butterfly_at: 0,
            result: RoundResult::default(),
            hunt_paid: false,
            caught: 0,
            backlight: BacklightSettings::default(),
            saved_backlight: BacklightSettings::default(),
            backlight_clock_minute: -1,
            backlight_local_minute: -1,
            backlight_preview: -1,
            active_brightness: 0,
            brightness: 0,
            last_fade: 0,
            led: false,
            wifi_setup: false,
            wifi_setup_result: 0,
        }
    }

    fn animation(&self) -> &Animation {
        &self.reactions[self.pet.selected() as usize]
    }

    fn animation_mut(&mut self) -> &mut Animation {
        let selected = self.pet.selected() as usize;
        &mut self.reactions[selected]
    }

    fn laser_pounce(&self) -> &Pounce {
        &self.laser_pounces[self.pet.selected() as usize]
    }

    fn laser_pounce_mut(&mut self) -> &mut Pounce {
        let selected = self.pet.selected() as usize;
        &mut self.laser_pounces[selected]
    }

    #[cfg(not(target_os = "none"))]
    pub fn game_checkpoint(&self) -> Option<[i32; 3]> {
        Some(match self.mode {
            Mode::BugHunt => [i32::from(self.caught), 0, 0],
            Mode::FishCatch => [i32::from(self.fish_score), 0, 0],
            Mode::Maze | Mode::ToyPuzzle => [
                if self.mode == Mode::Maze {
                    i32::from(self.maze.cat)
                } else {
                    i32::from(self.toys.board.now.cat)
                },
                i32::from(self.board_complete_at != 0),
                0,
            ],
            Mode::YarnRally => [
                self.rally.phase as i32,
                i32::from(self.rally.hits),
                i32::from(self.rally.misses),
            ],
            Mode::TreatTeam => [
                self.treats.phase as i32,
                i32::from(self.treats.caught),
                i32::from(self.treats.missed),
            ],
            _ => return None,
        })
    }

    pub fn frame_poll_delay(&self, now: u32) -> u64 {
        let elapsed = now.wrapping_sub(self.last_frame);
        if elapsed < ACTIVE_FRAME_MS {
            u64::from((ACTIVE_FRAME_MS - elapsed).min(4))
        } else {
            4
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    #[cfg(target_os = "none")]
    pub fn update_scratch(&mut self) -> &mut [u8; crate::ota::CHUNK] {
        self.strip.first_chunk_mut().unwrap()
    }

    /// Draws a local scene at a screen offset.
    fn present(&mut self, screen_y: i32, height: i32, draw: impl Fn(&Self, &mut Gfx)) {
        self.present_strips(screen_y, 0, height, draw);
    }

    /// Composites a band drawn with absolute screen coordinates.
    fn present_band(&mut self, top: i32, bottom: i32, draw: impl Fn(&Self, &mut Gfx)) {
        self.present_strips(0, top, bottom, draw);
    }

    fn present_strips(
        &mut self,
        screen_offset: i32,
        mut top: i32,
        bottom: i32,
        draw: impl Fn(&Self, &mut Gfx),
    ) {
        let strip = core::mem::take(&mut self.strip);
        while top < bottom {
            let rows = STRIP_ROWS.min(bottom - top);
            let pixels = &mut strip[..(W * rows * 2) as usize];
            let mut sink = Strip {
                pixels,
                width: W,
                top,
            };
            let mut pen = self.stage;
            pen.width = W;
            pen.height = bottom;
            let mut g = Gfx::new(pen, &mut sink);
            g.set_clip_rect(0, top, W, rows);
            draw(self, &mut g);
            self.stage = g.pen;
            self.lcd.push_image(0, screen_offset + top, W, rows, pixels);
            top += rows;
        }
        self.strip = strip;
    }

    /// Loads the device settings the Arduino build kept in Preferences, before begin().
    pub fn load_settings(&mut self, backlight: BacklightSettings, clock_12_hour: bool) {
        if backlight.valid() {
            self.backlight = backlight;
            self.saved_backlight = backlight;
        }
        self.pet.night = [self.saved_backlight.start, self.saved_backlight.end];
        self.clock_12_hour = clock_12_hour;
    }

    pub fn begin(&mut self) {
        self.last_touch = millis();
        self.other_walk_at = self.last_touch;
        self.begin_wishes(self.last_touch);
        self.enter_room(self.pet.selected(), -1);
        self.last_walk = self.last_touch;
        self.room_frame = self.last_touch;
        self.darkness = daylight_darkness(self.pet.sleeping());
        if self.pet.needs_profile() {
            self.creating_cat = true;
            self.open_name(Mode::Play);
        } else {
            self.redraw_all();
        }
        self.update_backlight();
        self.lcd.sink.flush();
    }

    #[cfg(target_os = "none")]
    pub fn redraw_after_calibration(&mut self) {
        self.draw_options(None);
    }

    #[cfg(target_os = "none")]
    pub fn update_wifi_setup(&mut self, active: bool, result: u8) {
        if !self.wifi_setup {
            return;
        }
        if !active {
            self.wifi_setup = false;
            self.redraw_all();
            return;
        }
        if self.wifi_setup_result == result {
            return;
        }
        self.wifi_setup_result = result;
        self.lcd.fill_rect(0, 195, W, 55, BG);
        self.lcd.set_font(Font::Font2);
        self.lcd.set_text_datum(Datum::MiddleCenter);
        self.lcd
            .set_text_color(if result >= 3 { deck::WINE } else { theme::INK });
        let message = match result {
            1 => "Connecting...",
            2 => "Wi-Fi connected",
            3 => "Incorrect Wi-Fi password",
            4 => "Could not join Wi-Fi",
            _ => "",
        };
        self.lcd.draw_string(message, W / 2, 220);
        self.lcd.sink.flush();
    }

    /// The clock fades in from `ground`, the color already on screen.
    fn start_clock(&mut self, now: u32, ground: u16) {
        self.clock_ground = ground;
        self.idle_clock_at = now.max(1);
        self.shown_minute = None;
    }

    pub fn update(&mut self, touch: Option<(i32, i32)>) {
        if self.wifi_setup {
            if touch.is_some_and(|(x, y)| (16..224).contains(&x) && (255..=310).contains(&y)) {
                self.wifi_setup = false;
                self.request = Request::CancelWiFiSetup;
                self.redraw_all();
            }
            return;
        }
        self.handle_touch(touch);
        if self.request == Request::ConfigureWiFi {
            self.wifi_setup = true;
            self.wifi_setup_result = 0;
            self.lcd.fill_screen(BG);
            self.lcd.set_font(Font::Font2);
            self.lcd.set_text_datum(Datum::MiddleCenter);
            self.lcd.set_text_color(theme::INK);
            self.lcd.draw_string("CyberCat Wi-Fi setup", W / 2, 52);
            self.lcd.draw_string("Join CyberCat Setup", W / 2, 105);
            self.lcd.draw_string("Password: cybercat1", W / 2, 137);
            self.lcd.draw_string("Open 192.168.4.1", W / 2, 169);
            self.lcd
                .fill_round_rect(16, 258, W - 32, 44, 8, theme::CRITICAL);
            self.lcd.set_text_color(theme::WHITE);
            self.lcd.draw_string("Cancel", W / 2, 280);
            self.lcd.sink.flush();
            return;
        }
        if matches!(
            self.request,
            Request::Restart | Request::ClearDeviceSettings
        ) {
            return; // the Arduino build restarts on the spot
        }
        let now = millis();
        if self.mode == Mode::Play && !self.touching {
            let idle = now.wrapping_sub(self.last_touch) >= IDLE_CLOCK_MS;
            if idle && self.pet.evening(0) && !self.pet.life().bedded {
                self.pet.go_to_bed(); // forgotten cats turn in by themselves
            }
            if self.idle_clock_at == 0 && (self.pet.life().in_bed || (idle && time() >= CLOCK_SET))
            {
                self.start_clock(now, BG);
            }
        }

        let over_limit = crate::companion::phone_over_limit(now);
        if over_limit {
            if self.phone_since == 0 {
                self.phone_since = now;
                self.over_since = now;
            } else if now.wrapping_sub(self.phone_since) >= 60_000 {
                self.phone_since = self.phone_since.wrapping_add(60_000);
                self.pet.phone_sulk(1);
            }
        } else if self.phone_since != 0 {
            self.hold_grudge(now.wrapping_sub(self.over_since) / 2, now);
            self.phone_since = 0;
        }
        let owed = crate::companion::take_owed_minutes();
        if owed != 0 {
            self.pet.phone_sulk(owed);
            self.hold_grudge(owed.saturating_mul(30_000), now);
        }
        if let Some(minutes) = crate::companion::take_utc_offset() {
            self.pet.set_offset_minutes(minutes);
        }
        while let Some((day, kept)) = crate::companion::take_phone_day() {
            self.pet.report_day(day, kept);
        }
        let good = crate::companion::take_good_reports();
        if good != 0 {
            self.ease_grudge(good.saturating_mul(GOOD_APP_GRUDGE_MS), now);
        }
        if self.grudge_until != 0 && self.grudge_until.wrapping_sub(now) as i32 <= 0 {
            self.grudge_until = 0;
        }

        if self.mode == Mode::Play {
            self.track_feedback(now);
            if crate::companion::take_phone_goal() {
                self.pet.cheer(GOAL_LOVE);
                self.proud_until = now.wrapping_add(PROUD_MS);
                self.ease_grudge(GOAL_GRUDGE_MS, now);
            }
            if self.proud_until != 0 && self.proud_until.wrapping_sub(now) as i32 <= 0 {
                self.proud_until = 0;
            }
            if self.pet.revision() != self.seen_revision {
                if self.family_room {
                    let cat = self.pet.selected();
                    let home = self.pet.home_room(cat);
                    let guest = if cat == home {
                        self.resident_kitten(home)
                    } else {
                        home as i32
                    };
                    if home != self.room_cat
                        || self.visiting != (guest >= 0)
                        || (guest >= 0 && self.other_cat as i32 != guest)
                    {
                        self.enter_room(cat, -1);
                    }
                }
                self.seen_revision = self.pet.revision();
            }
            if self.pressed_btn >= 0 && now > self.pressed_until {
                self.pressed_btn = -1;
            }
            let settling = if self.pet.sleeping() {
                self.settle < 1.0
            } else {
                self.settle > 0.0
            };
            let sleep_time = now.wrapping_sub(self.sleep_started);
            let rolling = self.pet.sleeping()
                && sleep_time >= SLEEP_POSE_MS
                && sleep_time % SLEEP_POSE_MS < SLEEP_ROLL_MS;
            let other = self.other_cat as usize;
            let companion_moving = self.visiting
                && (now.wrapping_sub(self.other_walk_at) < 1450
                    || self.laser_pounces[other].active()
                    || self.reactions[other].kind != Reaction::None);
            let fading =
                self.idle_clock_at != 0 && now.wrapping_sub(self.idle_clock_at) < CLOCK_FADE_MS;
            let celebrating = (self.wish_done_at != 0
                && now.wrapping_sub(self.wish_done_at) < 1600)
                || (self.leap.kind != 0 && now.wrapping_sub(self.leap.at) < scenes::LEAP_MS);
            let room = self.room_cat as usize;
            let moving = self.shade_position != (self.room_shade[room] as u8) as f32
                || self.animation().kind != Reaction::None
                || settling
                || rolling
                || self.walk_blend > 0.0
                || companion_moving
                || fading
                || celebrating
                || self.social != Social::None
                || self.laser_held
                || self.laser_pounce().active()
                || self.brush_held
                || self.balls[room].play_at != 0
                || fabsf(self.balls[room].speed) >= 1.0;
            let frame_ms = if self.brightness >= self.active_brightness || moving {
                ACTIVE_FRAME_MS
            } else {
                100
            };
            if now.wrapping_sub(self.last_frame) >= frame_ms {
                self.last_frame = now;
                self.render_stage();
            }
        } else if self.mode == Mode::Scene {
            if now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS {
                self.last_frame = now;
                self.update_scene(now);
            }
        } else if matches!(self.mode, Mode::Rooms | Mode::Invite | Mode::InviteGuest)
            && self.pet.revision() != self.seen_revision
        {
            self.seen_revision = self.pet.revision();
            self.draw_rooms();
        } else if self.mode == Mode::BugHunt && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
        {
            self.last_frame = now;
            self.draw_bug_hunt(now);
        } else if matches!(self.mode, Mode::Maze | Mode::ToyPuzzle)
            && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
            && (self.mode == Mode::Maze
                || now.wrapping_sub(self.board_move_at) <= self.board_step_ms() + ACTIVE_FRAME_MS
                || self.board_complete_at != 0
                || self.queued_tile >= 0
                || self.board_blocked_until != 0)
        {
            self.last_frame = now;
            if self.board_blocked_until != 0
                && now.wrapping_sub(self.board_blocked_until) as i32 >= 0
            {
                self.board_blocked_until = 0;
            }
            if self.queued_tile >= 0 && now.wrapping_sub(self.board_move_at) >= self.board_step_ms()
            {
                let tile = self.queued_tile as i32;
                self.queued_tile = -1;
                let grid = self.board_geometry();
                self.move_board_cat(
                    grid.left + tile % grid.width * grid.tile + grid.tile / 2,
                    BOARD_Y + tile / grid.width * grid.tile + grid.tile / 2,
                    now,
                );
            }
            if self.mode == Mode::Maze {
                self.draw_maze(now);
            } else {
                self.draw_toys(now);
            }
        } else if self.mode == Mode::YarnRally
            && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
            && (self.rally.phase == DuoPhase::Playing
                || (self.rally.hit_at[0] != 0 && now.wrapping_sub(self.rally.hit_at[0]) <= 300)
                || (self.rally.hit_at[1] != 0 && now.wrapping_sub(self.rally.hit_at[1]) <= 300))
        {
            self.last_frame = now;
            self.draw_yarn_rally(now);
        } else if self.mode == Mode::TreatTeam
            && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
            && (self.treats.phase == DuoPhase::Playing
                || now.wrapping_sub(self.treats.resolved_at[0]) <= 350
                || now.wrapping_sub(self.treats.resolved_at[1]) <= 350)
        {
            self.last_frame = now;
            self.draw_treat_team(now);
        } else if self.mode == Mode::FishCatch
            && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
        {
            self.last_frame = now;
            self.draw_fish_catch(now);
        }

        self.update_backlight();
        self.update_led();
        self.lcd.sink.flush();
    }

    // ----------------------------------------------------------------------
    // Static parts
    // ----------------------------------------------------------------------

    fn redraw_all(&mut self) {
        self.shown_deck = None;
        self.shown_nav = None;
        self.shown_minute = None;
        self.render_stage();
    }

    fn track_feedback(&mut self, now: u32) {
        let cat = self.pet.selected();
        let love = self.pet.affection() as i32;
        if cat != self.feedback_cat || now.wrapping_sub(self.feedback_at) >= 2200 {
            self.love_delta = 0;
        }
        if cat == self.feedback_cat && love != self.last_love {
            self.love_delta += love - self.last_love;
            self.feedback_at = now;
        }
        self.feedback_cat = cat;
        self.last_love = love;
    }
}
