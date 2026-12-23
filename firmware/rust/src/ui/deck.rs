//! The room screen's care deck, bottom tabs, chips and wish bubbles, and drawing shared by the pages.

use super::*;
use crate::life::{self, Party};
use crate::pet::Attention;

pub(super) const GOLD: u16 = rgb(250, 200, 60);
pub(super) const GOLD_DARK: u16 = rgb(176, 122, 30);
pub(super) const WINE: u16 = rgb(153, 63, 82);
pub(super) const MUTED: u16 = rgb(72, 60, 88);
pub(super) const TILE: u16 = rgb(226, 217, 226);
pub(super) const EMPTY: u16 = rgb(184, 170, 194);
pub(super) const QUIET: u16 = BUTTON;
pub(super) const NIGHT: u16 = rgb(38, 33, 58);
pub(super) const SKY_BLUE: u16 = rgb(120, 140, 230);
pub(super) const NAV: u16 = rgb(122, 106, 154);
const TINT: [u16; 3] = [rgb(218, 188, 152), rgb(172, 200, 174), rgb(180, 184, 218)];
pub(super) const CARE_Y: i32 = 211;
const CARE_W: i32 = 74;
const CARE_H: i32 = 48;
const STATUS_Y: i32 = 45;
const STATUS_H: i32 = 30;
const TOAST_MS: u32 = 2800;

pub(super) fn care_x(i: i32) -> i32 {
    5 + i * 78
}

fn text_at(g: &mut Gfx, font: Font, color: u16, datum: Datum, text: &str, x: i32, y: i32) {
    g.set_font(font);
    g.set_text_color(color);
    g.set_text_datum(datum);
    g.draw_string(text, x, y);
}

pub(super) fn center(g: &mut Gfx, font: Font, color: u16, text: &str, x: i32, y: i32) {
    text_at(g, font, color, Datum::MiddleCenter, text, x, y);
}

pub(super) fn left(g: &mut Gfx, font: Font, color: u16, text: &str, x: i32, y: i32) {
    text_at(g, font, color, Datum::MiddleLeft, text, x, y);
}

/// Left-aligned text in the first of these fonts that fits, or the last one.
pub(super) fn left_fit(
    g: &mut Gfx,
    fonts: &[Font],
    color: u16,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
) {
    for &font in fonts {
        g.set_font(font);
        if g.text_width(text) <= width {
            break;
        }
    }
    g.set_text_color(color);
    g.set_text_datum(Datum::MiddleLeft);
    g.draw_string(text, x, y);
}

pub(super) fn right(g: &mut Gfx, font: Font, color: u16, text: &str, x: i32, y: i32) {
    text_at(g, font, color, Datum::MiddleRight, text, x, y);
}

/// A room's wall or floor behind a cat on a page, toned down to sit with the page.
pub(super) fn wall(paint: u16) -> u16 {
    blend(paint, HEADER_BG, 0.15)
}

pub(super) fn coin(g: &mut Gfx, x: i32, y: i32) {
    g.fill_circle(x, y, 6, GOLD_DARK);
    g.fill_circle(x, y, 5, GOLD);
    g.fill_rect(x - 1, y - 3, 2, 6, GOLD_DARK);
}

pub(super) fn heading(g: &mut Gfx, text: &str) {
    g.fill_screen(BG);
    left(g, Font::SansBold12, pal::INK, text, 10, 18);
}

pub(super) fn purse(g: &mut Gfx, pet: &Pet) {
    let coins = if pet.test_mode() {
        text!(8, "Free")
    } else {
        text!(8, "{}", pet.coins())
    };
    right(g, Font::SansBold9, pal::INK, coins.as_str(), 230, 17);
    coin(g, 230 - g.text_width(coins.as_str()) - 11, 17);
}

pub(super) fn dots(g: &mut Gfx, count: i32, on: i32, y: i32) {
    for i in 0..count {
        let selected = i == on;
        g.fill_circle(
            W / 2 + (i * 2 - count + 1) * 6,
            y,
            if selected { 3 } else { 2 },
            if selected {
                HEADER_BG
            } else {
                rgb(158, 144, 174)
            },
        );
    }
}

pub(super) const PAGER_Y: i32 = 232;
pub(super) const PAGER_H: i32 = 32;

pub(super) fn pager(g: &mut Gfx, count: i32, on: i32) {
    if count < 2 {
        return;
    }
    for (x, label) in [(6, "<"), (174, ">")] {
        g.fill_round_rect(x, PAGER_Y, 60, PAGER_H - 3, 9, QUIET);
        center(g, Font::SansBold9, CREAM, label, x + 30, PAGER_Y + 13);
    }
    dots(g, count, on, PAGER_Y + 14);
}

/// The page after a tap on the pager, if that was one.
pub(super) fn pager_hit(x: i32, y: i32, count: i32, on: i32) -> Option<u8> {
    if count < 2 || !(PAGER_Y..PAGER_Y + PAGER_H).contains(&y) || (70..170).contains(&x) {
        return None;
    }
    Some((on + if x < 70 { count - 1 } else { 1 }).rem_euclid(count) as u8)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn button(
    g: &mut Gfx,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: u16,
    ink: u16,
    text: &str,
) {
    g.fill_round_rect(x, y + 4, w, h, 10, shade(color));
    g.fill_round_rect(x, y, w, h, 10, color);
    g.set_font(Font::SansBold9);
    let font = if g.text_width(text) > w - 10 {
        Font::Font2
    } else {
        Font::SansBold9
    };
    center(g, font, ink, text, x + w / 2, y + h / 2);
}

pub(super) fn chip(g: &mut Gfx, text: &str, x: i32, y: i32, color: u16, ink: u16) {
    g.set_font(Font::Font2);
    let w = g.text_width(text) + 18;
    g.fill_round_rect(x - w / 2, y, w, 22, 8, color);
    center(g, Font::Font2, ink, text, x, y + 11);
}

pub(super) fn sparkle(g: &mut Gfx, x: i32, y: i32, r: i32, color: u16) {
    g.fill_rect(x - r, y, 2 * r + 1, 1, color);
    g.fill_rect(x, y - r, 1, 2 * r + 1, color);
    g.fill_rect(x - 1, y - 1, 3, 3, color);
}

/// Five points, r from the middle to a tip.
pub(super) fn star(g: &mut Gfx, x: i32, y: i32, r: f32, color: u16) {
    for k in 0..5 {
        let point = |turn: f32, r: f32| {
            let angle = (k as f32 + turn) * 2.0 * PI / 5.0 - PI / 2.0;
            (x + lround(cosf(angle) * r), y + lround(sinf(angle) * r))
        };
        let (tip, a, b) = (point(0.0, r), point(-0.5, r * 0.46), point(0.5, r * 0.46));
        g.fill_triangle(tip.0, tip.1, a.0, a.1, b.0, b.1, color);
        g.fill_triangle(x, y, a.0, a.1, b.0, b.1, color);
    }
}

/// 0 before a, eased up to 1 at b.
pub(super) fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ease(((t - a) / (b - a)).clamp(0.0, 1.0))
}

pub(super) fn mix(a: f32, b: f32, t: f32) -> i32 {
    lround(a + (b - a) * t)
}

/// A household cat in its clothes; scale 1 is its size in the room.
#[derive(Clone, Copy)]
pub(super) struct Kitty {
    pub cat: u8,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub settle: f32,
    pub walk: f32,
    pub phase: f32,
    pub reach: f32,
    pub up: bool,
    pub shut: bool,
    pub joy: bool,
    pub sad: bool,
    pub worn: u16,
}

impl Kitty {
    pub fn new(pet: &Pet, cat: u8) -> Self {
        Self {
            cat,
            x: W / 2,
            y: 182,
            scale: 1.0,
            settle: 0.0,
            walk: 0.0,
            phase: 0.0,
            reach: 0.0,
            up: false,
            shut: false,
            joy: false,
            sad: false,
            worn: pet.worn(cat),
        }
    }

    pub fn draw(&self, g: &mut Gfx, pet: &Pet) {
        let mut pose = CatPose {
            scale: cat_scale(pet.stage_of(self.cat)) * self.scale,
            ..CatPose::default()
        };
        dress_cat(&mut pose, pet, self.cat);
        pose.worn = self.worn;
        pose.blush = self.joy;
        if self.sad {
            pose.mouth = art::Mouth::Frown;
        }
        if self.shut {
            pose.eyes = art::Eyes::Closed;
        }
        art::draw_cat_pose(
            g,
            self.x,
            self.y,
            &pose,
            self.settle,
            0.0,
            self.walk,
            1,
            self.phase,
            self.reach,
            self.up,
        );
    }
}

fn sun(g: &mut Gfx, x: i32, y: i32, color: u16) {
    for i in 0..8 {
        let angle = i as f32 * PI / 4.0;
        let (dx, dy) = (cosf(angle), sinf(angle));
        g.draw_line(
            x + lround(dx * 9.0),
            y + lround(dy * 9.0),
            x + lround(dx * 12.0),
            y + lround(dy * 12.0),
            color,
        );
    }
    g.fill_circle(x, y, 7, color);
    g.fill_circle(x, y, 5, GOLD);
}

pub(super) fn gamepad(g: &mut Gfx, x: i32, y: i32) {
    g.fill_round_rect(x - 16, y - 7, 33, 18, 7, pal::INK);
    g.fill_rect(x - 12, y, 9, 3, pal::WHITE);
    g.fill_rect(x - 9, y - 3, 3, 9, pal::WHITE);
    g.fill_circle(x + 4, y + 3, 2, GOLD);
    g.fill_circle(x + 10, y - 1, 2, rgb(255, 150, 177));
}

fn cat_face(g: &mut Gfx, pet: &Pet, cat: u8, x: i32, y: i32) {
    Kitty {
        x,
        y,
        scale: 0.45,
        ..Kitty::new(pet, cat)
    }
    .draw(g, pet);
}

/// Stars around the edges of the night panel, clear of its text.
pub(super) fn night_stars(g: &mut Gfx, ground: u16) {
    const STARS: [(i32, i32, i32, u16); 9] = [
        (12, 218, 2, rgb(250, 214, 120)),
        (30, 232, 0, rgb(180, 190, 250)),
        (228, 216, 1, rgb(180, 190, 250)),
        (214, 230, 0, rgb(250, 214, 120)),
        (8, 292, 1, rgb(214, 170, 226)),
        (120, 212, 0, rgb(214, 170, 226)),
        (232, 296, 2, rgb(250, 214, 120)),
        (62, 214, 0, rgb(250, 214, 120)),
        (180, 213, 0, rgb(180, 190, 250)),
    ];
    for (x, y, r, color) in STARS {
        let color = blend(ground, color, 0.8);
        if r == 0 {
            g.fill_rect(x, y, 2, 2, color);
        } else {
            sparkle(g, x, y, r + 1, color);
        }
    }
}

/// Outside mode Play the deck keeps its last look.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct DeckState {
    levels: [i8; 3],
    sleeping: bool,
    bed: bool,
    pressed: i8,
    free_meals: u8,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct NavState {
    /// The open page, or -1.
    on: i8,
    badge: u8,
    coins: Option<u16>,
    tool: Tool,
}

/// Arrow and "Room" on the button that leads back there.
pub(super) fn room_label(g: &mut Gfx, x: i32) {
    let y = NAV_Y + 17;
    g.fill_triangle(x - 12, y, x, y - 10, x, y + 10, CREAM);
    g.fill_rect(x, y - 3, 11, 7, CREAM);
    center(g, Font::Font2, CREAM, "Room", x, NAV_Y + 38);
}

fn draw_nav(g: &mut Gfx, state: NavState) {
    g.fill_rect(0, NAV_Y, W, 320 - NAV_Y, NAV);
    let ink = CREAM;
    for i in 0..4 {
        let center_x = i * 60 + 30;
        let icon_y = NAV_Y + 17;
        let on = i == state.on as i32;
        let holding = i == 1 && state.tool != Tool::Hands;
        if on || holding {
            g.fill_round_rect(
                i * 60 + 3,
                NAV_Y + 3,
                54,
                46,
                8,
                if on { BUTTON } else { rgb(78, 119, 106) },
            );
        }
        if on {
            // The open page's tab goes back to the room.
            room_label(g, center_x);
            continue;
        }
        match i {
            0 => {
                g.fill_triangle(
                    center_x - 10,
                    icon_y - 10,
                    center_x - 10,
                    icon_y,
                    center_x - 1,
                    icon_y - 4,
                    ink,
                );
                g.fill_triangle(
                    center_x + 10,
                    icon_y - 10,
                    center_x + 10,
                    icon_y,
                    center_x + 1,
                    icon_y - 4,
                    ink,
                );
                g.fill_ellipse(center_x, icon_y + 1, 10, 7, ink);
                g.fill_circle(center_x - 4, icon_y, 1, NAV);
                g.fill_circle(center_x + 4, icon_y, 1, NAV);
            }
            1 => match state.tool {
                Tool::Hands => {
                    art::draw_ball(g, center_x - 4, icon_y + 1, 7, theme::PLAY);
                    g.draw_wide_line(
                        center_x + 3,
                        icon_y + 7,
                        center_x + 10,
                        icon_y - 8,
                        1.2,
                        ink,
                    );
                    g.fill_ellipse(center_x + 10, icon_y - 7, 3, 4, rgb(108, 183, 212));
                }
                tool => draw_tool(g, tool, center_x, icon_y),
            },
            2 => match state.coins {
                Some(coins) => {
                    let label = text!(8, "{}", coins);
                    g.set_font(Font::SansBold9);
                    let start = center_x - (g.text_width(label.as_str()) + 17) / 2;
                    coin(g, start + 6, icon_y);
                    left(g, Font::SansBold9, ink, label.as_str(), start + 17, icon_y);
                }
                None => center(g, Font::SansBold9, ink, "TEST", center_x, icon_y),
            },
            _ => {
                for i in 0..8 {
                    let angle = i as f32 * PI / 4.0;
                    g.fill_circle(
                        center_x + lround(cosf(angle) * 8.0),
                        icon_y + lround(sinf(angle) * 8.0),
                        2,
                        ink,
                    );
                }
                g.fill_circle(center_x, icon_y, 7, ink);
                g.fill_circle(center_x, icon_y, 3, NAV);
            }
        }
        let label = if holding {
            TOOL_NAMES[state.tool as usize]
        } else {
            ["Cats", "Toys", "Shop", "Setup"][i as usize]
        };
        center(g, Font::Font2, ink, label, center_x, NAV_Y + 38);
        if i == 0 && state.badge != 0 {
            g.fill_circle(center_x + 15, NAV_Y + 12, 8, theme::PLAY);
            center(
                g,
                Font::Font2,
                pal::WHITE,
                text!(4, "{}", state.badge).as_str(),
                center_x + 16,
                NAV_Y + 12,
            );
        }
    }
}

pub(super) fn draw_tool(g: &mut Gfx, tool: Tool, x: i32, y: i32) {
    match tool {
        Tool::Hands => {
            g.fill_ellipse(x, y + 4, 7, 5, rgb(214, 120, 140));
            for (dx, dy) in [(-9, -2), (-3, -6), (4, -6), (9, -2)] {
                g.fill_circle(x + dx, y + dy, 3, rgb(214, 120, 140));
            }
        }
        Tool::Brush => {
            g.draw_wide_line(x + 2, y - 2, x + 11, y - 10, 3.0, rgb(121, 76, 51));
            g.fill_round_rect(x - 12, y - 2, 18, 9, 3, rgb(202, 136, 83));
            for i in 0..5 {
                g.draw_fast_vline(x - 10 + i * 3, y + 7, 4, rgb(168, 140, 112));
            }
        }
        Tool::Laser => {
            g.draw_wide_line(x - 9, y + 7, x + 3, y - 2, 4.0, rgb(105, 176, 227));
            g.fill_circle(x + 10, y - 8, 3, pal::RED);
        }
        Tool::Feather => {
            g.draw_wide_line(x + 14, y - 13, x, y + 2, 1.0, rgb(121, 76, 51));
            g.fill_ellipse(x - 4, y + 3, 8, 4, rgb(108, 163, 192));
            g.fill_ellipse(x + 2, y + 6, 7, 4, rgb(175, 99, 168));
        }
        Tool::Ball => art::draw_ball(g, x, y, 9, theme::PLAY),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    None,
    Checkup,
    Party,
    Teach,
}

/// The one line under the clock.
#[derive(Clone, Copy)]
pub(super) struct Status {
    pub text: Text<40>,
    /// Label of the button on the line, "" for none.
    pub button: &'static str,
    pub action: Action,
    color: u16,
    ink: u16,
}

#[derive(Clone, Copy)]
pub(super) struct Bubble {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub wish: Wish,
    pub gold: bool,
    tail_right: bool,
}

impl Ui<'_> {
    pub(super) fn toast(&mut self, text: Text<40>, gold: bool) {
        self.toast = text;
        self.toast_gold = gold;
        self.toast_at = millis().max(1);
    }

    /// Cats out of view that need something.
    pub(super) fn others_in_need(&self) -> u8 {
        let selected = self.pet.selected();
        (0..self.pet.count())
            .filter(|&cat| {
                cat != selected
                    && (!self.visiting || cat != self.other_cat)
                    && self.pet.attention(cat) != Attention::None
            })
            .count() as u8
    }

    fn deck_state(&self) -> DeckState {
        let stats = self.pet.stats();
        DeckState {
            levels: [stats.food, stats.fun, stats.energy].map(|value| (value / 10) as i8),
            sleeping: self.pet.sleeping(),
            bed: self.pet.bed_time(),
            pressed: self.pressed_btn,
            free_meals: self.pet.life().meals,
        }
    }

    pub(super) fn draw_deck(&mut self) {
        let state = self.deck_state();
        if self.shown_deck == Some(state) {
            return;
        }
        self.shown_deck = Some(state);
        self.present_band(STAGE_Y + STAGE_H, NAV_Y, |_, g| paint_deck(g, state));
    }

    fn nav_state(&self, on: i8) -> NavState {
        NavState {
            on,
            badge: self.others_in_need(),
            coins: (!self.pet.test_mode()).then(|| self.pet.coins()),
            tool: self.tool,
        }
    }

    pub(super) fn draw_room_nav(&mut self) {
        let state = self.nav_state(-1);
        if self.shown_nav == Some(state) {
            return;
        }
        self.shown_nav = Some(state);
        self.present_band(NAV_Y, 320, |_, g| draw_nav(g, state));
    }

    /// The tabs under a page; `on` is that page's tab.
    pub(super) fn page_nav(&self, g: &mut Gfx, on: i8) {
        draw_nav(g, self.nav_state(on));
    }

    /// Follows a tap on the tabs. Every page ends its touch handling here.
    pub(super) fn press_nav(&mut self, x: i32, y: i32, on: i8) -> bool {
        if y < NAV_Y {
            return false;
        }
        let tab = (x / 60).clamp(0, 3);
        if tab == on as i32 {
            self.mode = Mode::Play;
            self.redraw_all();
            return true;
        }
        self.rooms_page = 0;
        match tab {
            0 => {
                self.mode = Mode::Rooms;
                self.draw_rooms();
            }
            1 => {
                self.mode = Mode::Items;
                self.draw_items();
            }
            2 => {
                self.mode = Mode::Shop;
                self.draw_shop(None);
            }
            _ => {
                self.mode = Mode::Options;
                self.draw_options(None);
            }
        }
        true
    }

    pub(super) fn update_status(&mut self, now: u32) {
        let pet = &self.pet;
        let cat = pet.selected();
        let name = pet.name(cat);
        let asleep = pet.sleeping_cat(cat);
        let line = |text, button, action, color, ink| {
            Some(Status {
                text,
                button,
                action,
                color,
                ink,
            })
        };
        let chip = |text, color| line(text, "", Action::None, color, CREAM);
        let resting = self.needs_break(cat, now);
        let angry_until = self.interactions[cat as usize].angry_until;
        self.status = if self.resting_view() {
            None
        } else if self.toast_at != 0 && now.wrapping_sub(self.toast_at) < TOAST_MS {
            let (color, ink) = if self.toast_gold {
                (GOLD, pal::INK)
            } else {
                (HEADER_BG, CREAM)
            };
            line(self.toast, "", Action::None, color, ink)
        } else if self.sulking() && !asleep {
            if self.grudge_until == 0 {
                chip(text!(40, "Too much phone"), WINE)
            } else {
                let left = self.grudge_until.wrapping_sub(now).wrapping_add(999) / 1000;
                chip(text!(40, "Sulking {}:{:02}", left / 60, left % 60), WINE)
            }
        } else if pet.dose_due(cat) {
            line(
                text!(40, "Time for medicine"),
                "Give",
                Action::Checkup,
                WINE,
                CREAM,
            )
        } else if pet.in_treatment(cat) {
            line(
                text!(40, "{} is resting", name),
                "Look",
                Action::Checkup,
                HEADER_BG,
                CREAM,
            )
        } else if pet.sick(cat) {
            line(
                text!(40, "{} is sick", name),
                "Check",
                Action::Checkup,
                WINE,
                CREAM,
            )
        } else if resting {
            let angry = angry_until != 0 && angry_until.wrapping_sub(now) as i32 > 0;
            chip(
                text!(40, "{}", if angry { "Angry" } else { "Needs a break" }),
                WINE,
            )
        } else if asleep {
            None
        } else if let Some(party) = pet.party_due(cat) {
            let label = match party {
                Party::Birthday(_) => text!(40, "Birthday kept for you"),
                Party::MeetDay(_) => text!(40, "It is your day together"),
            };
            line(label, "Open", Action::Party, HEADER_BG, CREAM)
        } else if pet.can_learn(cat) {
            line(
                text!(40, "{} can learn a trick", name),
                "Teach",
                Action::Teach,
                HEADER_BG,
                CREAM,
            )
        } else if self.proud_until != 0 {
            chip(text!(40, "Proud of you"), rgb(48, 104, 76))
        } else {
            None
        };
    }

    pub(super) fn status_hit(&self, x: i32, y: i32) -> Action {
        match &self.status {
            Some(status) if (STATUS_Y - 4..STATUS_Y + STATUS_H + 4).contains(&y) && x >= 130 => {
                status.action
            }
            _ => Action::None,
        }
    }

    /// The room alone, without anything over it.
    fn resting_view(&self) -> bool {
        self.idle_clock_at != 0 || self.scene == scenes::Scene::Evening
    }

    /// Name and love, clock and status over the room.
    pub(super) fn draw_chips(&self, g: &mut Gfx, now: u32) {
        if g.clip_rect().1 >= STATUS_Y + STATUS_H {
            return;
        }
        let pet = &self.pet;
        if !self.resting_view() && !g.misses(5, 39) {
            let name = pet.name(pet.selected());
            g.set_font(Font::SansBold9);
            let width = g.text_width(name).max(50);
            g.fill_round_rect(5, 5, width + 18, 34, 9, HEADER_BG);
            left(g, Font::SansBold9, CREAM, name, 14, 16);
            art::draw_heart(g, 18, 29, 4, theme::PLAY);
            if self.love_delta != 0 && now.wrapping_sub(self.feedback_at) < 2200 {
                left(
                    g,
                    Font::Font2,
                    if self.love_delta < 0 {
                        rgb(255, 164, 176)
                    } else {
                        CREAM
                    },
                    text!(8, "{:+}", self.love_delta).as_str(),
                    27,
                    29,
                );
            } else {
                let bar = width - 14;
                g.fill_round_rect(27, 27, bar, 5, 2, BUTTON);
                g.fill_round_rect(
                    27,
                    27,
                    (bar * pet.affection() as i32 / 100).max(4),
                    5,
                    2,
                    theme::PLAY,
                );
            }
            g.fill_round_rect(153, 5, 82, 27, 9, HEADER_BG);
            let (clock, period) = format_clock(local_minute(), self.clock_12_hour);
            draw_lcd_clock(
                g,
                clock.as_str(),
                period,
                194,
                18,
                HEADER_CLOCK_SCALE,
                HEADER_BG,
                1.0,
            );
        }
        let Some(status) = &self.status else { return };
        if status.button.is_empty() {
            chip(
                g,
                status.text.as_str(),
                W / 2,
                STATUS_Y,
                status.color,
                status.ink,
            );
            return;
        }
        g.fill_round_rect(5, STATUS_Y, 230, STATUS_H, 9, status.color);
        left(
            g,
            Font::Font2,
            status.ink,
            status.text.as_str(),
            14,
            STATUS_Y + 15,
        );
        g.fill_round_rect(
            172,
            STATUS_Y + 4,
            58,
            22,
            7,
            if status.color == WINE { CREAM } else { GOLD },
        );
        center(g, Font::Font2, pal::INK, status.button, 201, STATUS_Y + 15);
    }

    /// Where the cat's wish floats this frame.
    pub(super) fn place_bubble(&mut self, now: u32, cat_x: i32, head_top: i32) {
        let cat = self.pet.selected();
        let whim = self.wishes[cat as usize];
        let gold = Wish::from(self.pet.cat_life(cat).wish);
        self.bubble = None;
        if self.pet.sleeping() || self.sulking() || self.needs_break(cat, now) || self.pet.sick(cat)
        {
            return;
        }
        let show_gold =
            gold != Wish::None && (whim == Wish::None || (now / 5000).is_multiple_of(2));
        let wish = if show_gold { gold } else { whim };
        if wish == Wish::None {
            return;
        }
        let (w, h) = if show_gold { (56, 42) } else { (40, 32) };
        let reach = lround(46.0 * cat_scale(self.pet.stage()));
        let tail_right = cat_x > 140;
        self.bubble = Some(Bubble {
            x: if tail_right {
                (cat_x - reach - w).max(4)
            } else {
                (cat_x + reach).min(W - 4 - w)
            },
            y: (head_top - 22).max(STATUS_Y + STATUS_H + 5),
            w,
            h,
            wish,
            gold: show_gold,
            tail_right,
        });
    }

    pub(super) fn draw_wish_bubble(&self, g: &mut Gfx) {
        let Some(b) = self.bubble else { return };
        let cat = self.pet.selected();
        let side = |distance: i32| {
            if b.tail_right {
                b.x + b.w + distance
            } else {
                b.x - distance
            }
        };
        for (distance, dy, r) in [(9, b.h + 5, 2), (1, b.h - 1, 4)] {
            if b.gold {
                g.fill_circle(side(distance), b.y + dy, r + 2, GOLD_DARK);
            }
            g.fill_circle(
                side(distance),
                b.y + dy,
                r,
                if b.gold { GOLD } else { CREAM },
            );
        }
        if b.gold {
            g.fill_round_rect(b.x - 3, b.y - 3, b.w + 6, b.h + 6, 16, GOLD_DARK);
            g.fill_round_rect(b.x - 2, b.y - 2, b.w + 4, b.h + 4, 15, GOLD);
        }
        g.fill_round_rect(b.x, b.y, b.w, b.h, 13, CREAM);
        let target = if b.gold {
            self.pet.cat_life(cat).wish_cat
        } else {
            0
        };
        self.draw_wish_icon(g, b.wish, target, b.x + b.w / 2, b.y + b.h / 2);
        if b.gold && !self.pet.cat_life(cat).dream {
            coin(g, b.x + b.w - 3, b.y + 2);
        }
    }

    pub(super) fn draw_wish_icon(&self, g: &mut Gfx, wish: Wish, target: u8, x: i32, y: i32) {
        match wish {
            Wish::None => {}
            Wish::Brush => draw_tool(g, Tool::Brush, x, y),
            Wish::Laser => draw_tool(g, Tool::Laser, x, y),
            Wish::Feather => draw_tool(g, Tool::Feather, x, y),
            Wish::Ball => draw_tool(g, Tool::Ball, x, y),
            Wish::Play => gamepad(g, x, y - 2),
            Wish::Perch => draw_shop_preview(g, x, y, 0, true),
            Wish::Nap => {
                for (i, font) in [Font::Font2, Font::SansBold9, Font::SansBold12]
                    .into_iter()
                    .enumerate()
                {
                    let i = i as i32;
                    center(g, font, SKY_BLUE, "z", x - 10 + i * 10, y + 7 - i * 6);
                }
            }
            Wish::Pet => art::draw_heart(g, x, y, 9, theme::PLAY),
            Wish::Visit => cat_face(g, &self.pet, target, x, y + 15),
            Wish::PlayWithCat => {
                art::draw_ball(g, x - 11, y + 6, 6, theme::PLAY);
                cat_face(g, &self.pet, self.pet.selected(), x + 7, y + 15);
            }
            Wish::Bright => sun(g, x, y, rgb(230, 150, 40)),
            Wish::Dark => art::draw_moon(g, x, y, 10, SKY_BLUE, pal::WHITE),
            Wish::Eat => art::draw_fish(g, x, y, 12, rgb(240, 140, 60)),
            Wish::Toy => finds::draw_find(g, self.pet.favourite(self.pet.selected()), x, y),
            _ => finds::garment(g, wish.outfit(), x, y),
        }
    }

    /// Where today's box, the shelf and a fallen find are; touch and drawing use the same places.
    pub(super) fn shows_box(&self) -> bool {
        self.pet.box_ready() && !self.pet.life().in_bed
    }

    pub(super) fn shelf_x(&self) -> i32 {
        let window = self.window_x();
        if window + WINDOW_W / 2 < W / 2 {
            (window + WINDOW_W + 11).min(W - finds::SHELF_W - 2)
        } else {
            (window - finds::SHELF_W - 11).max(2)
        }
    }

    pub(super) fn shelf_shows(&self, find: u8) -> bool {
        self.pet.shelf_shows(self.room_cat, find)
    }

    /// The bottom of the screen while the room rests: a big clock and one line.
    pub(super) fn draw_idle_clock(&mut self, now: u32) {
        let fade = ramp(
            now.wrapping_sub(self.idle_clock_at) as f32,
            0.0,
            CLOCK_FADE_MS as f32,
        );
        let minute = local_minute();
        if fade >= 1.0 && self.shown_minute == Some(minute) {
            return;
        }
        self.shown_minute = (fade >= 1.0).then_some(minute);
        self.shown_deck = None;
        self.shown_nav = None;
        self.present_band(STAGE_Y + STAGE_H, 320, |ui, g| {
            let ground = blend(ui.clock_ground, NIGHT, fade);
            g.fill_screen(ground);
            if ui.pet.life().in_bed {
                night_stars(g, ground);
            }
            let (clock, period) = format_clock(minute, ui.clock_12_hour);
            draw_lcd_clock(
                g,
                clock.as_str(),
                period,
                W / 2,
                252,
                1.0 + 0.3 * fade,
                ground,
                fade,
            );
            let pet = &ui.pet;
            let needy = (0..pet.count()).find(|&cat| pet.attention(cat) != Attention::None);
            let line = if pet.life().in_bed && ui.shelf_shows(life::STAR) {
                text!(40, "The star is glowing")
            } else if pet.life().in_bed && !pet.evening(60) {
                text!(40, "Tap to say good morning")
            } else if pet.life().in_bed {
                text!(40, "Hold to wake the cats")
            } else if let Some(cat) = needy {
                text!(40, "{} {}", pet.name(cat), need_label(pet.attention(cat)))
            } else if pet.sleeping() {
                text!(40, "{} is asleep", pet.name(pet.selected()))
            } else {
                return;
            };
            center(
                g,
                Font::Font2,
                blend(ground, rgb(205, 196, 226), fade),
                line.as_str(),
                W / 2,
                304,
            );
        });
    }
}

pub(super) fn need_label(need: Attention) -> &'static str {
    match need {
        Attention::Sick => "is sick",
        Attention::LowHealth => "is unwell",
        Attention::Hungry => "is hungry",
        Attention::Tired => "is tired",
        Attention::Bored => "is bored",
        Attention::None => "is happy",
    }
}

fn paint_deck(g: &mut Gfx, state: DeckState) {
    g.fill_rect(0, STAGE_Y + STAGE_H, W, NAV_Y - STAGE_Y - STAGE_H, BG);
    for i in 0..3 {
        let (x, w, h) = (care_x(i), CARE_W, CARE_H);
        let color = BTN_COLOR[i as usize];
        let level = state.levels[i as usize] as i32;
        let low = level <= 25;
        let y = CARE_Y + if state.pressed as i32 == i { 4 } else { 0 };
        if i == 2 && state.bed {
            g.fill_round_rect(x - 2, y - 2, w + 4, h + 6, 12, GOLD);
            g.fill_round_rect(x + 1, y + 1, w - 2, h, 9, NIGHT);
            art::draw_moon(g, x + 34, y + 15, 9, GOLD, NIGHT);
            sparkle(g, x + 54, y + 10, 3, pal::WHITE);
            sparkle(g, x + 16, y + 17, 2, pal::WHITE);
            center(g, Font::SansBold9, CREAM, "Bed", x + w / 2, y + 38);
            continue;
        }
        g.fill_round_rect(x, CARE_Y + 4, w, h, 10, shade(color));
        g.fill_round_rect(x, y, w, h, 10, TINT[i as usize]);
        // The button is its own meter.
        let filled = (w * level / 100).max(12);
        let (clip_x, clip_y, clip_w, clip_h) = g.clip_rect();
        g.set_clip_rect(x, clip_y, filled, clip_h);
        g.fill_round_rect(x, y, w, h, 10, if low { theme::CRITICAL } else { color });
        g.set_clip_rect(clip_x, clip_y, clip_w, clip_h);
        if low {
            g.draw_round_rect(x, y, w, h, 10, theme::CRITICAL);
            g.draw_round_rect(x + 1, y + 1, w - 2, h - 2, 9, theme::CRITICAL);
        }
        let middle = x + w / 2;
        let label = match i {
            0 => {
                let (fin, scales) = (rgb(43, 94, 143), rgb(99, 176, 218));
                let fish_y = y + 15;
                g.fill_triangle(
                    middle + 4,
                    fish_y,
                    middle + 16,
                    fish_y - 7,
                    middle + 16,
                    fish_y + 7,
                    fin,
                );
                g.fill_ellipse(middle - 4, fish_y, 13, 7, fin);
                g.fill_ellipse(middle - 4, fish_y, 11, 5, scales);
                g.fill_circle(middle - 11, fish_y - 1, 1, pal::INK);
                if state.free_meals != 0 {
                    "Free meal"
                } else {
                    "Feed"
                }
            }
            1 => {
                gamepad(g, middle, y + 13);
                "Play"
            }
            _ if state.sleeping => {
                sun(g, middle, y + 15, GOLD_DARK);
                "Wake"
            }
            _ => {
                art::draw_moon(
                    g,
                    middle - 2,
                    y + 15,
                    10,
                    pal::WHITE,
                    if level > 50 { color } else { TINT[2] },
                );
                g.draw_fast_hline(middle + 8, y + 9, 5, pal::INK);
                g.draw_fast_vline(middle + 10, y + 7, 5, pal::INK);
                "Sleep"
            }
        };
        center(
            g,
            if label.len() > 6 {
                Font::Font2
            } else {
                Font::SansBold9
            },
            pal::INK,
            label,
            middle,
            y + 37,
        );
    }
}
