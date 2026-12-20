//! The screens, animations and touch handling of Arduino ui.cpp, ported call for call.
//! Drawing goes through [`Gfx`]: `lcd` writes straight to the screen, the stage area is
//! rendered a strip at a time into `strip` and pushed, exactly as the Arduino build does.

mod games;
mod menus;
mod room;
mod touch;

use crate::art::{self, CatPose, PI, lround, pal, rgb};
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
const CLOCK_X: i32 = 95;
const OPTIONS_X: i32 = 180;
const HEADER_CLOCK_SCALE: f32 = 0.48;
const NAME_TAG_H: i32 = 11;
const NAME_TAG_PADDING: i32 = 8;
const APP_ROW_Y: i32 = 36;
const WIFI_ROW_Y: i32 = 67;
const CALIBRATE_ROW_Y: i32 = 98;
const BACKLIGHT_ROW_Y: i32 = 129;
const CLOCK_FORMAT_ROW_Y: i32 = 160;
const CARE_ROW_Y: i32 = 191;
const TEST_ROW_Y: i32 = 222;
const RESET_ROW_Y: i32 = if TEST_BUILD { 253 } else { 222 };
const SETTINGS_BACK_Y: i32 = 284;
const SETTINGS_ROW_H: i32 = 28;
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
const STATS_Y: i32 = 38;
const STAGE_Y: i32 = 63;
const STAGE_H: i32 = 262 - STAGE_Y;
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
const FLOOR_Y: i32 = STAGE_H - 14;
const PERCH_HEIGHT: i32 = 48;
const POST_SCRATCH_MS: u32 = 3100;
const POST_STANDOFF: i32 = 20;
const ROOMS_W: i32 = 66;
const SHOP_X: i32 = 170;
const ITEMS_X: i32 = 109;
const HUD_H: i32 = 30;
const SHOP_ROW_Y: i32 = 70;
const SHOP_ROW_GAP: i32 = 53;
const GAME_ROW_Y: i32 = 42;
const GAME_ROW_GAP: i32 = 36;
const GAME_ROW_H: i32 = 33;
const GAME_COUNT: i32 = 6;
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
const PROFILE_Y: i32 = 82;
const PROFILE_GAP: i32 = 23;
const PROFILE_ROW_H: i32 = 21;
const KEY_TOP: i32 = 88;
const KEY_W: i32 = 38;
const KEY_H: i32 = 34;
const KEYS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ <";
const TOY_ITEMS: [&str; 3] = ["Laser pointer", "Feather wand", "Toy ball"];
const SERVICE_ITEMS: [&str; 3] = ["Rename cat", "Shelter", "Spare room"];
const SHOP_TABS: [i32; 5] = [4, 49, 125, 177, 238];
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
const CLOTHES_ITEMS: [&str; 7] = [
    "Remove outfit",
    "Blue bandana",
    "Pink bow",
    "Red scarf",
    "Bell collar",
    "Green vest",
    "Knit cap",
];
const CLOTHES_ROW_GAP: i32 = 22;
const CLOTHES_ROW_H: i32 = 21;
const STORE_ROW_Y: i32 = 90;
const STORE_ROW_GAP: i32 = 31;
const STORE_ROW_H: i32 = 27;
const FURNITURE_ROWS: i32 = 5;
const PAINT_ENTRY: i32 = Decor::COUNT as i32;
const FURNITURE_PAGES: i32 = (PAINT_ENTRY + FURNITURE_ROWS) / FURNITURE_ROWS;
const ROOM_PAINTS: [u16; 6] = [
    rgb(198, 228, 250),
    rgb(220, 204, 241),
    rgb(190, 222, 198),
    rgb(242, 212, 177),
    rgb(242, 198, 205),
    rgb(224, 222, 206),
];
const PAINT_NAMES: [&str; 6] = ["Sky", "Lilac", "Sage", "Peach", "Rose", "Oat"];
const TOOL_NAMES: [&str; 5] = ["Hands", "Brush", "Laser", "Feather", "Ball"];
const HUNT_MS: u32 = 15000;
const FISH_CATCH_MS: u32 = 25000;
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
const TILE: i32 = 22;
const BOARD_X: i32 = (W - BOARD_W * TILE) / 2;
const BOARD_Y: i32 = 34;
const BOARD_STEP_MS: u32 = 140;
const MAZES: [[&str; 11]; 8] = [
    [
        "###############",
        "#   #         #",
        "### # # ##### #",
        "# # # #     # #",
        "# # # ##### # #",
        "# # #     # # #",
        "# # # ##### # #",
        "#G  # #   # # #",
        "# ##### # # # #",
        "#       #   #@#",
        "###############",
    ],
    [
        "###############",
        "# #     #  G  #",
        "# # ### ### # #",
        "#   #@#     # #",
        "##### ####### #",
        "#     #     # #",
        "# ##### ### # #",
        "#     #   #   #",
        "# ### ### #####",
        "#   #         #",
        "###############",
    ],
    [
        "###############",
        "#   #     #  @#",
        "### # ### # ###",
        "#   #   # #   #",
        "# ##### # ### #",
        "# #   # # #   #",
        "# # # # # # ###",
        "#   # # # #   #",
        "##### # # ### #",
        "#    G  #     #",
        "###############",
    ],
    [
        "###############",
        "# #      G  # #",
        "# ####### # # #",
        "# #       #   #",
        "# # ######### #",
        "#   #       # #",
        "##### ##### # #",
        "#     #   #   #",
        "# ####### #####",
        "#            @#",
        "###############",
    ],
    [
        "###############",
        "#       #     #",
        "####### # ### #",
        "#   #   # #   #",
        "# ### ### # ###",
        "# #   #   # #@#",
        "# # ### ### # #",
        "#G  #   # # # #",
        "# ### ### # # #",
        "#     #       #",
        "###############",
    ],
    [
        "###############",
        "# #  G  #     #",
        "# ### # ##### #",
        "#     #       #",
        "############# #",
        "#         #   #",
        "# ### ### # ###",
        "# #   #@  # # #",
        "# # ####### # #",
        "# #           #",
        "###############",
    ],
    [
        "###############",
        "# #           #",
        "# ########### #",
        "#            G#",
        "############# #",
        "#@#         # #",
        "# # ##### ### #",
        "# # #     #   #",
        "# # # ##### ###",
        "#   #         #",
        "###############",
    ],
    [
        "###############",
        "#   #         #",
        "### # ####### #",
        "# # #     #@# #",
        "# # ##### # # #",
        "# #   # # # # #",
        "# ### # # # # #",
        "# #   #     # #",
        "# # ######### #",
        "#  G          #",
        "###############",
    ],
];
const TOY_PUZZLES: [[&str; 7]; 3] = [
    [
        "#########",
        "#       #",
        "# .   . #",
        "#  B B  #",
        "#       #",
        "#   @   #",
        "#########",
    ],
    [
        "#########",
        "#       #",
        "#  .    #",
        "# B # B #",
        "#    .  #",
        "#   @   #",
        "#########",
    ],
    [
        "#########",
        "#       #",
        "#   B . #",
        "#  # #  #",
        "# . B   #",
        "#   @   #",
        "#########",
    ],
];
const POUNCE_MS: u32 = 640;
const IDLE_CLOCK_MS: u32 = 120000;
const CLOCK_GLIDE_MS: u32 = 1600;
const CLOCK_WAKE_MS: u32 = 900;
const SOCIAL_APPROACH_MS: u32 = 1100;
const SOCIAL_SCENE_MS: u32 = 3600;
const SLEEP_POSE_MS: u32 = 13000;
const SLEEP_ROLL_MS: u32 = 1400;

const BG: u16 = pal::PAPER;
const HEADER_BG: u16 = rgb(62, 52, 84);
const BAR_BG: u16 = rgb(230, 222, 210);
const FLOOR_DAY: u16 = rgb(236, 214, 182);
const WALL_NIGHT: u16 = rgb(38, 42, 86);
const FLOOR_NIGHT: u16 = rgb(66, 58, 92);
const BTN_COLOR: [u16; 3] = [rgb(250, 190, 70), rgb(110, 200, 120), rgb(120, 140, 230)];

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
const BRIGHTNESS_ACTIVE: u8 = 200;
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
    pub const HEALTH_ALERT_BELOW: i32 = 30;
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
    } else if pose % 2 != 0 {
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

#[allow(clippy::too_many_arguments)]
fn draw_shop_preview(
    g: &mut Gfx,
    x: i32,
    y: i32,
    item: i32,
    furniture: bool,
    clothes: bool,
    coat: Coat,
    features: CatFeatures,
) {
    let wood = rgb(199, 153, 108);
    let leaf = rgb(115, 184, 140);
    let blue = rgb(105, 176, 227);
    if clothes {
        let mut pose = CatPose {
            scale: 0.19,
            outfit: item as u8,
            ..CatPose::default()
        };
        color_cat(&mut pose, coat, features);
        art::draw_cat_sitting(g, x, y + 9, &pose);
        return;
    }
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
                    g.fill_ellipse(x + dx, y - (dx - 3).abs(), 3, 6, rgb(104, 171, 144));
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

fn draw_lcd_clock(target: &mut Gfx, clock: &str, period: &str, x: i32, y: i32, scale: f32) {
    let on = rgb(245, 248, 225);
    let shadow = rgb(39, 43, 49);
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
pub fn render_cat_portrait(target: &mut Gfx, pet: &Pet, cat: u8, top: i32) {
    let mut pose = CatPose {
        scale: cat_scale(pet.stage_of(cat)),
        ..CatPose::default()
    };
    color_cat(&mut pose, pet.coat(cat), pet.features(cat));
    pose.outfit = pet.outfit(cat) as u8;
    pose.eyes = if pet.sleeping_cat(cat) {
        art::Eyes::Closed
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
    YarnRally,
    TreatTeam,
    Care,
    Paint,
    PlaceDecor,
    Profile,
    Clinic,
    InviteGuest,
    Shelter,
    Rehome,
    ConfirmRehome,
    Backlight,
    Test,
    AppDownload,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    None = -1,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Wish {
    #[default]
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
    Clothes,
    Feather,
    Laser,
    PlayWithCat,
    RemoveClothes,
    Bandana,
    Bow,
    Scarf,
    Bell,
    Vest,
    Cap,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ShopTab {
    Toys,
    Furniture,
    Clothes,
    Services,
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
struct IdleClockLayout {
    progress: f32,
    size: f32,
    x: i32,
    y: i32,
    text: Text<6>,
    period: &'static str,
}

#[derive(Clone, Copy, Default)]
struct FallingItem {
    born: u32,
    x: i32,
    boot: bool,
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
    swapped: bool,
    swapping: bool,
    drop_at: [u32; 2],
    swap_at: u32,
    resolved_at: [u32; 2],
}

const MAZE_W: usize = 15;
const MAZE_H: usize = 11;

#[derive(Clone, Copy, Default)]
struct ToyMove {
    cat: i8,
    pushed: bool,
}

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

#[derive(Clone, Copy)]
struct Bug {
    born: u32,
    x: i32,
    y: i32,
    scale: f32,
    bee: bool,
    live: bool,
}

impl Default for Bug {
    fn default() -> Self {
        Self {
            born: 0,
            x: 0,
            y: 0,
            scale: 1.0,
            bee: false,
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
    test_tab: u8,
    test_other: u8,
    seen_revision: u32,
    phone_since: u32,
    over_since: u32,
    grudge_until: u32,
    proud_until: u32,
    shown_sick: bool,
    shown_pct: [i8; 5],
    shown_header: Text<24>,
    pub clock_12_hour: bool,
    shown_minute: Option<Option<i32>>,
    last_clock_check: u32,
    idle_clock_at: u32,
    idle_clock_exit_at: u32,
    idle_clock_exit_from: f32,
    idle_clock_framed: bool,
    feedback_cat: u8,
    last_energy: i32,
    last_love: i32,
    energy_delta: i32,
    love_delta: i32,
    feedback_at: u32,
    shown_sleeping: bool,
    name_return: Mode,
    shop_tab: ShopTab,
    furniture_page: u8,
    placing_decor: Decor,
    decor_preview_x: i32,
    falling: [FallingItem; 4],
    next_drop: u32,
    fish_frame: u32,
    fish_stun_until: u32,
    fish_score: u8,
    fish_target: i32,
    rally: Rally,
    duo_difficulty: [DuoDifficulty; 2],
    treats: TreatTeam,
    board: [[u8; MAZE_W]; MAZE_H],
    maze_seen: [[bool; MAZE_W]; MAZE_H],
    mouse_tile: i16,
    mouse_run: [i16; 4],
    mouse_run_length: u8,
    mouse_bursts: u8,
    toy_hold_stopped: bool,
    toy_rolling_to: i8,
    toy_undo: [ToyMove; 64],
    toy_undo_count: u8,
    maze_layout: i8,
    toy_layout: i8,
    queued_tile: i16,
    board_mirror: bool,
    board_cat: i16,
    board_from: i16,
    board_move_at: u32,
    board_complete_at: u32,
    board_blocked_until: u32,
    board_opened_at: u32,
    shelter_day: u32,
    shelter_selection: i8,
    rehome_page: u8,
    rehome_cat: u8,
    percent_meter: i8,
    percent_until: u32,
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
    family_notice_at: u32,
    birth_notice: bool,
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
    visit_target: [u8; N],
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
    bugs: [Bug; 3],
    hunt_target: i32,
    next_bug_at: u32,
    hunt_cat_x: f32,
    catch_at: u32,
    catch_x: i32,
    catch_y: i32,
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
            test_tab: 0,
            test_other: 0,
            seen_revision: 0,
            phone_since: 0,
            over_since: 0,
            grudge_until: 0,
            proud_until: 0,
            shown_sick: false,
            shown_pct: [-1; 5],
            shown_header: Text::new(),
            clock_12_hour: false,
            shown_minute: None,
            last_clock_check: 0,
            idle_clock_at: 0,
            idle_clock_exit_at: 0,
            idle_clock_exit_from: 1.0,
            idle_clock_framed: false,
            feedback_cat: 255,
            last_energy: 0,
            last_love: 0,
            energy_delta: 0,
            love_delta: 0,
            feedback_at: 0,
            shown_sleeping: false,
            name_return: Mode::Options,
            shop_tab: ShopTab::Toys,
            furniture_page: 0,
            placing_decor: Decor::Perch,
            decor_preview_x: 104,
            falling: [FallingItem::default(); 4],
            next_drop: 0,
            fish_frame: 0,
            fish_stun_until: 0,
            fish_score: 0,
            fish_target: 120,
            rally: Rally::default(),
            duo_difficulty: [DuoDifficulty::Normal; 2],
            treats: TreatTeam::default(),
            board: [[0; MAZE_W]; MAZE_H],
            maze_seen: [[false; MAZE_W]; MAZE_H],
            mouse_tile: -1,
            mouse_run: [0; 4],
            mouse_run_length: 0,
            mouse_bursts: 0,
            toy_hold_stopped: false,
            toy_rolling_to: -1,
            toy_undo: [ToyMove::default(); 64],
            toy_undo_count: 0,
            maze_layout: -1,
            toy_layout: -1,
            queued_tile: -1,
            board_mirror: false,
            board_cat: 0,
            board_from: 0,
            board_move_at: 0,
            board_complete_at: 0,
            board_blocked_until: 0,
            board_opened_at: 0,
            shelter_day: 0,
            shelter_selection: -1,
            rehome_page: 0,
            rehome_cat: 0,
            percent_meter: -1,
            percent_until: 0,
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
            family_notice_at: 0,
            birth_notice: false,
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
            visit_target: [0; N],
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
            bugs: [Bug::default(); 3],
            hunt_target: -1,
            next_bug_at: 0,
            hunt_cat_x: 120.0,
            catch_at: 0,
            catch_x: 0,
            catch_y: 0,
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
                i32::from(self.board_cat),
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
        self.clock_12_hour = clock_12_hour;
    }

    pub fn begin(&mut self) {
        self.last_touch = millis();
        self.other_walk_at = self.last_touch;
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
        self.lcd.set_text_color(if result >= 3 { theme::CRITICAL } else { theme::INK });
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
        if self.idle_clock_exit_at != 0
            && now.wrapping_sub(self.idle_clock_exit_at) >= CLOCK_WAKE_MS
        {
            self.idle_clock_at = 0;
            self.idle_clock_exit_at = 0;
            self.redraw_all();
        }

        if self.mode == Mode::Play
            && !self.touching
            && self.idle_clock_at == 0
            && now.wrapping_sub(self.last_touch) >= IDLE_CLOCK_MS
            && time() >= CLOCK_SET
        {
            self.idle_clock_at = now;
            self.idle_clock_framed = false;
        }
        if self.idle_clock_at == 0
            && matches!(self.mode, Mode::Play | Mode::BugHunt | Mode::FishCatch)
            && now.wrapping_sub(self.last_clock_check) >= 1000
        {
            self.last_clock_check = now;
            self.draw_clock(false);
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
        let good = crate::companion::take_good_reports();
        if good != 0 {
            self.ease_grudge(good.saturating_mul(GOOD_APP_GRUDGE_MS), now);
        }
        if self.grudge_until != 0 && self.grudge_until.wrapping_sub(now) as i32 <= 0 {
            self.grudge_until = 0;
        }

        if self.mode == Mode::Play {
            if self.percent_meter >= 0 && now.wrapping_sub(self.percent_until) as i32 >= 0 {
                self.shown_pct[self.percent_meter as usize] = -1;
                self.percent_meter = -1;
                if self.idle_clock_at == 0 {
                    self.draw_stats(false);
                }
            }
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
                if self.idle_clock_at == 0 {
                    self.draw_header(false);
                    self.draw_stats(false);
                    if self.pet.sleeping() != self.shown_sleeping {
                        self.draw_buttons();
                    }
                }
            }
            if self.pressed_btn >= 0 && now > self.pressed_until {
                if self.idle_clock_at == 0 {
                    self.draw_button(self.pressed_btn as i32, false);
                }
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
            let gliding = self.idle_clock_exit_at != 0
                || (self.idle_clock_at != 0
                    && now.wrapping_sub(self.idle_clock_at) < CLOCK_GLIDE_MS);
            let room = self.room_cat as usize;
            let moving = self.shade_position != (self.room_shade[room] as u8) as f32
                || self.animation().kind != Reaction::None
                || settling
                || rolling
                || self.walk_blend > 0.0
                || companion_moving
                || gliding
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
        } else if matches!(self.mode, Mode::Rooms | Mode::Invite | Mode::InviteGuest)
            && self.pet.revision() != self.seen_revision
        {
            self.seen_revision = self.pet.revision();
            self.draw_rooms();
        } else if self.mode == Mode::BugHunt && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS {
            self.last_frame = now;
            self.draw_bug_hunt(now);
        } else if matches!(self.mode, Mode::Maze | Mode::ToyPuzzle)
            && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS
            && (now.wrapping_sub(self.board_move_at) <= self.board_step_ms() + ACTIVE_FRAME_MS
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
            self.draw_board_game(now);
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
        } else if self.mode == Mode::FishCatch && now.wrapping_sub(self.last_frame) >= ACTIVE_FRAME_MS {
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
        self.shown_header.clear();
        self.shown_pct = [-1; 5];
        self.draw_header(true);
        self.draw_stats(true);
        self.draw_buttons();
        self.render_stage();
    }

    fn draw_header(&mut self, force: bool) {
        let age = self.pet.age_minutes();
        let stage = stage_name(self.pet.stage());
        let info = if age < 60 {
            text!(24, "{} {}m", stage, age)
        } else if age < 48 * 60 {
            text!(24, "{} {}h", stage, age / 60)
        } else {
            text!(24, "{} {}d", stage, age / 1440)
        };
        if !force && info.as_str() == self.shown_header.as_str() {
            return;
        }
        self.shown_header = info;

        let draw_name = |name: &str, g: &mut Gfx| {
            g.fill_rect(0, 0, CLOCK_X, HEADER_H, HEADER_BG);
            g.set_text_color(pal::WHITE);
            g.set_font(Font::Font2);
            g.set_text_datum(Datum::MiddleLeft);
            g.draw_string(name, 8, 9);
            g.set_text_color(rgb(210, 200, 235));
            g.draw_string(info.as_str(), 8, 24);
        };
        if !force {
            draw_name(self.pet.name(self.pet.selected()), &mut self.lcd);
            return;
        }

        self.present(0, HEADER_H, |ui, g| {
            g.fill_screen(HEADER_BG);
            draw_name(ui.pet.name(ui.pet.selected()), g);
            let button = if ui.pet.test_mode() {
                rgb(151, 90, 58)
            } else {
                rgb(90, 75, 118)
            };
            let gear_x = (OPTIONS_X + W - 4) / 2;
            let gear_y = HEADER_H / 2;
            g.fill_round_rect(OPTIONS_X, 3, W - OPTIONS_X - 4, HEADER_H - 6, 6, button);
            if ui.pet.test_mode() {
                g.set_font(Font::Font2);
                g.set_text_datum(Datum::MiddleCenter);
                g.draw_string("TEST", gear_x, gear_y);
            } else {
                for i in 0..8 {
                    let angle = i as f32 * PI / 4.0;
                    let dx = cosf(angle);
                    let dy = sinf(angle);
                    g.draw_wide_line(
                        (gear_x as f32 + dx * 6.0) as i32,
                        (gear_y as f32 + dy * 6.0) as i32,
                        (gear_x as f32 + dx * 9.0) as i32,
                        (gear_y as f32 + dy * 9.0) as i32,
                        3.0,
                        pal::WHITE,
                    );
                }
            }
            if !ui.pet.test_mode() {
                g.fill_circle(gear_x, gear_y, 7, pal::WHITE);
                g.fill_circle(gear_x, gear_y, 3, button);
            }
        });
        self.draw_clock(true);
    }

    fn draw_clock(&mut self, force: bool) {
        let minute = local_minute();
        if !force && self.shown_minute == Some(minute) {
            return;
        }
        self.shown_minute = Some(minute);
        let (clock, period) = format_clock(minute, self.clock_12_hour);
        self.lcd
            .fill_rect(CLOCK_X, 0, OPTIONS_X - CLOCK_X, HEADER_H, HEADER_BG);
        draw_lcd_clock(
            &mut self.lcd,
            clock.as_str(),
            period,
            (CLOCK_X + OPTIONS_X) / 2,
            HEADER_H / 2,
            HEADER_CLOCK_SCALE,
        );
    }

    fn idle_clock_layout(&self, now: u32) -> IdleClockLayout {
        let elapsed = now.wrapping_sub(self.idle_clock_at);
        let glide = if self.idle_clock_exit_at != 0 {
            self.idle_clock_exit_from
                * (1.0
                    - 1.0f32.min(
                        now.wrapping_sub(self.idle_clock_exit_at) as f32 / CLOCK_WAKE_MS as f32,
                    ))
        } else {
            1.0f32.min(elapsed as f32 / CLOCK_GLIDE_MS as f32)
        };
        let progress = ease(glide);
        let (text, period) = format_clock(local_minute(), self.clock_12_hour);
        IdleClockLayout {
            progress,
            size: HEADER_CLOCK_SCALE + 0.80 * progress,
            x: lround(
                (CLOCK_X + OPTIONS_X) as f32 * (1.0 - progress) / 2.0 + W as f32 * progress / 2.0,
            ),
            y: lround(
                (HEADER_H / 2) as f32 + (STAGE_Y + STAGE_H / 2 - HEADER_H / 2) as f32 * progress,
            ),
            text,
            period,
        }
    }

    // The parts of the idle clock outside the stage: the darkening surround and the clock while it
    // is still in the header. Once per frame, before the stage is drawn.
    fn frame_idle_clock(&mut self, now: u32) {
        let clock = self.idle_clock_layout(now);
        let surround = rgb(57, 51, 78);
        if !self.idle_clock_framed || self.idle_clock_exit_at != 0 {
            self.lcd
                .fill_rect(0, 0, W, STAGE_Y, blend(HEADER_BG, surround, clock.progress));
            self.lcd.fill_rect(
                0,
                STAGE_Y + STAGE_H,
                W,
                320 - STAGE_Y - STAGE_H,
                blend(BG, surround, clock.progress),
            );
            if now.wrapping_sub(self.idle_clock_at) >= CLOCK_GLIDE_MS {
                self.idle_clock_framed = true;
            }
        }
        if clock.y < STAGE_Y + 29 {
            self.lcd.set_clip_rect(0, 0, W, STAGE_Y);
            draw_lcd_clock(
                &mut self.lcd,
                clock.text.as_str(),
                clock.period,
                clock.x,
                clock.y,
                clock.size,
            );
            self.lcd.clear_clip_rect();
        }
    }

    fn draw_idle_clock(&self, g: &mut Gfx, now: u32) {
        let clock = self.idle_clock_layout(now);
        if clock.progress < 0.5 {
            self.draw_room_hud(g, now);
        }
        if clock.progress > 0.55 {
            let half_width =
                lround(78.0 * clock.size) + if clock.period.is_empty() { 0 } else { 8 };
            let half_height = lround(27.0 * clock.size);
            g.fill_rect_alpha(
                clock.x - half_width,
                clock.y - STAGE_Y - half_height,
                2 * half_width,
                2 * half_height,
                lround(92.0 * ease((clock.progress - 0.55) / 0.45)) as u8,
                rgb(19, 21, 35),
            );
        }
        draw_lcd_clock(
            g,
            clock.text.as_str(),
            clock.period,
            clock.x,
            clock.y - STAGE_Y,
            clock.size,
        );
    }

    fn track_feedback(&mut self, now: u32) {
        let cat = self.pet.selected();
        let energy = self.pet.stats().energy as i32 / 10;
        let love = self.pet.affection() as i32;
        if cat != self.feedback_cat || now.wrapping_sub(self.feedback_at) >= 2200 {
            self.energy_delta = 0;
            self.love_delta = 0;
        }
        if cat == self.feedback_cat {
            let gain = 0.max(energy - self.last_energy);
            if gain != 0 || love != self.last_love {
                self.energy_delta += gain;
                self.love_delta += love - self.last_love;
                self.feedback_at = now;
            }
        }
        self.feedback_cat = cat;
        self.last_energy = energy;
        self.last_love = love;
    }
}
