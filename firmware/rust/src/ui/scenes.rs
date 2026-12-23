//! Moments that take over the screen: an animated room above a still panel.

use super::deck::{
    GOLD, GOLD_DARK, Kitty, MUTED, NIGHT, QUIET, SKY_BLUE, TILE, WINE, button, center, coin, left,
    mix, ramp, right, sparkle,
};
use super::finds::{FIND_NAMES, TOY_LOVES, draw_crate, draw_find};
use super::*;
use crate::life::{self, BoxPrize, Gift, Party};
use crate::math::fmodf;

const PANEL_Y: i32 = STAGE_Y + STAGE_H;
const STREAK_DAYS: i32 = 14;
const PARTY_COLORS: [u16; 4] = [theme::PLAY, GOLD, rgb(90, 200, 120), SKY_BLUE];
/// When the evening's recap lines appear, in seconds.
/// Seconds into the evening: title, three tiles and the last line appear, then all of it fades for the clock.
const RECAP: [f32; 5] = [0.6, 1.1, 1.5, 1.9, 2.6];
const RECAP_FADE: f32 = 0.5;
const RECAP_END: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Scene {
    None,
    Morning,
    Card,
    Evening,
    Wish,
    Box(BoxPrize),
    Gift(u8, Gift),
    Party(Party),
    Teach,
    Checkup,
    Treatment,
    Cone,
}

/// A jump that is not play: a trick, or reaching for the shelf.
#[derive(Clone, Copy, Default)]
pub(super) struct Leap {
    /// 0 none, 1 high five, 2 backflip, 3 the shelf.
    pub kind: u8,
    pub at: u32,
}

pub(super) const LEAP_MS: u32 = 900;

/// Draws a trick at p of 0..1.
fn draw_trick(g: &mut Gfx, pet: &Pet, cat: Kitty, trick: u8, p: f32) {
    let arc = sinf(p.clamp(0.0, 1.0) * PI);
    if trick == 1 {
        Kitty {
            reach: arc,
            up: true,
            joy: true,
            y: cat.y - lround(arc * 8.0),
            ..cat
        }
        .draw(g, pet);
        if arc > 0.8 {
            sparkle(g, cat.x + 30, cat.y - 74, 5, GOLD);
        }
        return;
    }
    let y = cat.y - lround(arc * 58.0);
    if (0.3..0.7).contains(&p) {
        g.upside_down(y - lround(28.0 * cat.scale), |g| {
            Kitty {
                y,
                joy: true,
                ..cat
            }
            .draw(g, pet)
        });
    } else {
        Kitty {
            y,
            joy: true,
            ..cat
        }
        .draw(g, pet);
    }
}

fn floating_hearts(g: &mut Gfx, x: i32, y: i32, age: f32) {
    for i in 0..3 {
        let p = age * 0.9 - i as f32 * 0.18;
        if (0.0..1.0).contains(&p) {
            art::draw_heart(g, x - 34 + i * 34, y - lround(p * 44.0), 5, theme::PLAY);
        }
    }
}

fn party_name(pet: &Pet, party: Party) -> Text<40> {
    let name = pet.name(pet.selected());
    match party {
        Party::Birthday(1) => text!(40, "{} is a month old!", name),
        Party::Birthday(2) => text!(40, "{} is six months old!", name),
        Party::Birthday(n) if n <= 3 => text!(40, "{} is one!", name),
        Party::Birthday(n) => text!(40, "{} is {}!", name, n - 2),
        Party::MeetDay(1) => text!(40, "One year together!"),
        Party::MeetDay(n) => text!(40, "{} years together!", n),
    }
}

impl Ui<'_> {
    pub(super) fn start_scene(&mut self, scene: Scene) {
        let now = millis();
        self.stop_social(now);
        self.mode = Mode::Scene;
        self.scene = scene;
        self.scene_at = now;
        self.scene_step = 0;
        self.scene_text = "";
        self.tests_done = 0;
        self.down_hit = Hit::None;
        self.pressed_btn = -1;
        self.draw_panel();
        self.draw_scene(now);
    }

    pub(super) fn finish_scene(&mut self) {
        self.scene = Scene::None;
        self.mode = Mode::Play;
        self.last_walk = millis();
        self.redraw_all();
    }

    fn end_evening(&mut self) {
        self.scene = Scene::None;
        self.mode = Mode::Play;
        self.start_clock(millis(), NIGHT);
        self.render_stage();
    }

    /// The first touch of the day.
    pub(super) fn greet(&mut self) -> bool {
        if !self.pet.greet() {
            return false;
        }
        self.idle_clock_at = 0;
        self.start_scene(Scene::Morning);
        true
    }

    pub(super) fn update_scene(&mut self, now: u32) {
        let t = now.wrapping_sub(self.scene_at) as f32 / 1000.0;
        let step = match self.scene {
            Scene::Morning if t >= 4.2 => {
                if self.pet.life().card != 0 {
                    self.start_scene(Scene::Card);
                } else {
                    self.finish_scene();
                }
                return;
            }
            Scene::Evening if t >= RECAP_END + RECAP_FADE => return self.end_evening(),
            Scene::Evening => {
                if t < RECAP[4] + 2.0 * RECAP_FADE || t >= RECAP_END {
                    self.draw_panel();
                }
                0
            }
            Scene::Box(_) => (t >= 2.3) as u8,
            Scene::Gift(..) => (t >= 2.6) as u8,
            _ => self.scene_step,
        };
        if step != self.scene_step {
            self.scene_step = step;
            self.draw_panel();
        }
        self.draw_scene(now);
    }

    fn draw_scene(&mut self, now: u32) {
        if matches!(self.scene, Scene::Wish | Scene::Evening) {
            self.render_stage();
            return;
        }
        self.room_frame = now;
        let t = now.wrapping_sub(self.scene_at) as f32 / 1000.0;
        self.present(STAGE_Y, STAGE_H, |ui, g| ui.paint_scene(g, t));
    }

    pub(super) fn draw_panel(&mut self) {
        self.shown_deck = None;
        self.shown_nav = None;
        self.present_band(PANEL_Y, 320, |ui, g| {
            g.fill_screen(BG);
            ui.paint_panel(g);
        });
    }

    fn paint_scene(&self, g: &mut Gfx, t: f32) {
        let pet = &self.pet;
        let me = Kitty::new(pet, pet.selected());
        match self.scene {
            Scene::None | Scene::Wish | Scene::Evening => {}
            Scene::Morning => {
                self.draw_room(g, (0.75 * (1.0 - ramp(t, 0.2, 1.3))).max(self.darkness));
                let come = ramp(t, 2.1, 3.1);
                let hop = if t > 3.2 {
                    fabsf(sinf((t - 3.2) * 7.0)) * 7.0 * (1.0 - ramp(t, 3.2, 4.2))
                } else {
                    0.0
                };
                Kitty {
                    x: mix(74.0, 120.0, come),
                    y: mix(182.0, 200.0, come) - lround(hop),
                    scale: 1.0 + 0.7 * come,
                    settle: 1.0 - ramp(t, 0.9, 1.5),
                    reach: if (1.5..2.1).contains(&t) {
                        -sinf((t - 1.5) / 0.6 * PI)
                    } else {
                        0.0
                    },
                    walk: if (2.1..3.1).contains(&t) { 1.0 } else { 0.0 },
                    phase: t * 14.0,
                    shut: t < 1.0 || (1.5..2.0).contains(&t),
                    joy: t > 3.1,
                    ..me
                }
                .draw(g, pet);
                if t < 0.9 {
                    center(
                        g,
                        Font::SansBold9,
                        pal::WHITE,
                        "z",
                        52 + lround(t * 8.0),
                        142 - lround(t * 16.0),
                    );
                }
                floating_hearts(g, 120, 112, (t - 3.1).max(-1.0));
            }
            Scene::Card => {
                self.draw_room(g, self.darkness);
                let good = pet.life().card != 2;
                let hop = if good && t < 1.2 {
                    fabsf(sinf(t * 7.0)) * 6.0 * (1.2 - t)
                } else {
                    0.0
                };
                Kitty {
                    y: 200 - lround(hop),
                    scale: 1.7,
                    joy: good,
                    sad: !good,
                    ..me
                }
                .draw(g, pet);
                if good {
                    floating_hearts(g, 120, 112, t);
                }
            }
            Scene::Box(prize) => self.paint_box(g, prize, me, t),
            Scene::Gift(toy, gift) => self.paint_gift(g, toy, gift, me, t),
            Scene::Party(_) => self.paint_party(g, me, t),
            Scene::Teach => {
                self.draw_room(g, self.darkness);
                let trick = if self.scene_step != 0 {
                    self.scene_step
                } else {
                    1 + (fmodf(t, 4.8) >= 2.4) as u8
                };
                draw_trick(
                    g,
                    pet,
                    Kitty {
                        y: 192,
                        scale: 1.45,
                        ..me
                    },
                    trick,
                    (fmodf(t, 2.4) - 0.6) / 1.0,
                );
            }
            Scene::Checkup => {
                self.draw_room(g, self.darkness);
                self.paint_patient(g, me);
                self.paint_test(g, t);
            }
            Scene::Treatment if pet.in_treatment(pet.selected()) => {
                self.draw_room(g, self.darkness.max(0.45));
                g.fill_ellipse(120, 192, 62, 7, rgb(96, 78, 104));
                g.fill_round_rect(62, 166, 116, 26, 12, rgb(214, 120, 150));
                g.fill_ellipse(120, 170, 52, 9, rgb(240, 192, 212));
                Kitty {
                    x: 116,
                    y: 180,
                    scale: 1.4,
                    settle: 1.0,
                    shut: true,
                    ..me
                }
                .draw(g, pet);
                let (cloth, stripe) = (rgb(96, 150, 214), rgb(188, 216, 246));
                let breath = lround(sinf(t * 2.2));
                g.fill_round_rect(114, 144 + breath, 58, 38, 14, cloth);
                g.fill_round_rect(112, 168, 62, 16, 7, cloth);
                for y in [152, 162, 172] {
                    g.fill_rect(118, y + breath, 50, 3, stripe);
                }
                g.fill_round_rect(62, 180, 116, 13, 6, rgb(236, 146, 174));
            }
            Scene::Treatment => {
                self.draw_room(g, self.darkness);
                self.paint_patient(g, me);
            }
            Scene::Cone => {
                g.fill_screen(rgb(214, 238, 234));
                g.fill_rect(0, 150, W, STAGE_H - 150, rgb(168, 208, 204));
                g.fill_rect(0, 150, W, 3, pal::WHITE);
                g.fill_round_rect(12, 40, 46, 58, 4, pal::WHITE);
                let pink = rgb(214, 120, 140);
                g.fill_ellipse(35, 76, 9, 7, pink);
                for (dx, dy) in [(-11, -9), (-4, -15), (4, -15), (11, -9)] {
                    g.fill_circle(35 + dx, 76 + dy, 4, pink);
                }
                g.fill_round_rect(186, 44, 44, 44, 6, pal::WHITE);
                g.fill_rect(203, 52, 10, 28, theme::PLAY);
                g.fill_rect(194, 61, 28, 10, theme::PLAY);
                for x in [56, 176] {
                    g.fill_rect(x, 188, 8, 22, rgb(108, 130, 142));
                }
                g.fill_round_rect(38, 178, 164, 12, 5, rgb(196, 210, 218));
                g.fill_rect(42, 178, 156, 3, pal::WHITE);
                Kitty {
                    y: 180,
                    scale: 1.6,
                    sad: true,
                    ..me
                }
                .draw(g, pet);
            }
        }
    }

    fn paint_box(&self, g: &mut Gfx, prize: BoxPrize, me: Kitty, t: f32) {
        let pet = &self.pet;
        self.draw_room(g, self.darkness);
        let wiggle = if t < 0.9 {
            lround(sinf(t * 26.0) * 2.0)
        } else {
            0
        };
        let out = ((t - 0.9) / 0.6).clamp(0.0, 1.0);
        let jumping = out > 0.0 && out < 1.0;
        g.fill_ellipse(128, 193, 48, 4, rgb(150, 118, 106));
        let cat = Kitty {
            x: mix(126.0, 60.0, out) + wiggle,
            y: mix(178.0, 186.0, out) - lround(sinf(out * PI) * 44.0),
            joy: true,
            up: true,
            reach: if jumping { 1.0 - out } else { 0.0 },
            ..me
        };
        let friend = if let BoxPrize::Cat(other) = prize {
            Some(Kitty::new(pet, other))
        } else {
            None
        };
        let peek = ramp(t, 1.6, 2.2);
        if let Some(friend) = friend
            && peek > 0.0
        {
            Kitty {
                x: 128,
                y: 214 - lround(peek * 36.0),
                joy: true,
                ..friend
            }
            .draw(g, pet);
        }
        if out <= 0.45 {
            cat.draw(g, pet);
            draw_crate(g, 128 + wiggle, 193);
        } else {
            draw_crate(g, 128, 193);
            cat.draw(g, pet);
        }
        if peek <= 0.0 {
            return;
        }
        if friend.is_some() {
            floating_hearts(g, 128, 110, t - 2.2);
            return;
        }
        let bob = if t > 2.2 {
            lround(sinf((t - 2.2) * 5.0) * 2.0)
        } else {
            0
        };
        let y = mix(172.0, 116.0, peek) + bob;
        if prize == BoxPrize::Butterfly {
            let x = 128 + lround(sinf(t * 1.7) * 46.0);
            let y = 104 + lround(sinf(t * 2.9) * 16.0);
            let wing = 3 + lround(fabsf(sinf(t * 16.0)) * 6.0);
            for side in [-1, 1] {
                g.fill_ellipse(x + side * wing, y - 4, wing, 8, rgb(150, 120, 230));
                g.fill_ellipse(x + side * wing, y + 6, wing - 1, 5, rgb(250, 170, 90));
            }
            g.draw_wide_line(x, y - 7, x, y + 8, 1.2, pal::INK);
            return;
        }
        if peek > 0.3 {
            for k in 0..8 {
                let angle = k as f32 * PI / 4.0 + t * 0.6;
                sparkle(
                    g,
                    128 + lround(cosf(angle) * 26.0 * peek),
                    y + lround(sinf(angle) * 26.0 * peek),
                    3,
                    GOLD,
                );
            }
            g.fill_circle(128, y, lround(19.0 * peek), pal::WHITE);
        }
        match prize {
            BoxPrize::Coins(_) => {
                for (dx, dy) in [(-8, 5), (8, 5), (0, -4)] {
                    coin(g, 128 + dx, y + dy);
                }
            }
            BoxPrize::Meal => art::draw_fish(g, 128, y, 13, rgb(99, 176, 218)),
            BoxPrize::Find(find) | BoxPrize::Duplicate(find) => draw_find(g, find, 128, y),
            _ => {}
        }
    }

    fn paint_gift(&self, g: &mut Gfx, toy: u8, gift: Gift, me: Kitty, t: f32) {
        let pet = &self.pet;
        self.draw_room(g, self.darkness);
        if gift == Gift::Ignored {
            let back = ((t - 1.6) / 0.6).clamp(0.0, 1.0);
            let look = if (0.4..1.2).contains(&t) {
                lround(sinf((t - 0.4) * 8.0) * 2.0)
            } else {
                0
            };
            g.fill_ellipse(150, 193, 48, 4, rgb(150, 118, 106));
            draw_find(g, toy, 96, 184);
            let cat = Kitty {
                x: mix(62.0, 148.0, back) + look,
                y: mix(186.0, 180.0, back) - lround(sinf(back * PI) * 50.0),
                up: true,
                reach: sinf(back * PI),
                joy: t > 2.2,
                shut: t > 2.8,
                ..me
            };
            if back < 0.55 {
                draw_crate(g, 150, 193);
                cat.draw(g, pet);
            } else {
                cat.draw(g, pet);
                draw_crate(g, 150, 193);
            }
            if (0.5..1.5).contains(&t) {
                g.fill_round_rect(88, 100, 38, 26, 12, pal::WHITE);
                center(g, Font::SansBold12, pal::INK, "...", 107, 109);
            }
            return;
        }
        // The toy scoots away; the cat crouches, pounces and hugs it.
        let run = ramp(t, 0.2, 1.0);
        let hop = ((t - 1.4) / 0.6).clamp(0.0, 1.0);
        let toy_x = mix(110.0, 170.0, run);
        let cat_x = mix(66.0, 164.0, ease(hop));
        let crouch = (0.9..1.4).contains(&t);
        if hop < 1.0 {
            draw_find(
                g,
                toy,
                toy_x,
                184 + if t < 1.0 { lround(sinf(t * 30.0)) } else { 0 },
            );
        }
        Kitty {
            x: cat_x + if crouch { lround(sinf(t * 28.0)) } else { 0 },
            y: 182 - lround(sinf(hop * PI) * 46.0),
            reach: if crouch {
                -0.8
            } else if hop > 0.0 && hop < 1.0 {
                1.0
            } else {
                0.0
            },
            up: hop > 0.0,
            joy: t > 2.0,
            ..me
        }
        .draw(g, pet);
        if hop >= 1.0 {
            draw_find(g, toy, cat_x - 4, 180);
        }
        floating_hearts(g, cat_x, 124, t - 2.0);
    }

    fn paint_party(&self, g: &mut Gfx, me: Kitty, t: f32) {
        let pet = &self.pet;
        self.draw_room(g, self.darkness);
        for i in 0..if g.misses(0, 40) { 0 } else { 10 } {
            let x = i * 25 + 7;
            let y = 8 + lround(sinf((i as f32 + 0.5) / 10.0 * PI) * 12.0);
            g.fill_rect(x - 12, y - 1, 25, 2, pal::INK);
            g.fill_triangle(x - 9, y, x + 9, y, x, y + 17, PARTY_COLORS[i as usize % 4]);
        }
        for (x, y, color) in [(22, 92, theme::PLAY), (222, 84, SKY_BLUE)] {
            let y = y + lround(sinf(t * 1.3 + x as f32) * 3.0);
            g.draw_line(x, y + 14, x + 3, y + 60, pal::INK);
            g.fill_ellipse(x, y, 13, 16, color);
            g.fill_ellipse(x - 5, y - 6, 3, 4, pal::WHITE);
        }
        let guests = (0..pet.count())
            .filter(|&cat| cat != pet.selected())
            .take(2);
        for (cat, x) in guests.zip([46, 198]) {
            Kitty {
                x,
                y: 186,
                joy: true,
                ..Kitty::new(pet, cat)
            }
            .draw(g, pet);
        }
        let done = self.scene_step != 0;
        let hop = if done {
            lround(fabsf(sinf(t * 6.0)) * 6.0)
        } else {
            0
        };
        let worn = me.worn & !life::HEAD | 1 << Outfit::PartyHat as u16;
        Kitty {
            x: 121,
            y: 184 - hop,
            scale: 1.3,
            joy: true,
            worn,
            ..me
        }
        .draw(g, pet);
        g.fill_ellipse(121, 201, 31, 4, rgb(150, 118, 106));
        g.fill_round_rect(94, 182, 54, 19, 4, rgb(255, 214, 224));
        g.fill_rect(94, 191, 54, 3, theme::PLAY);
        g.fill_round_rect(94, 180, 54, 6, 3, pal::WHITE);
        g.fill_rect(119, 168, 4, 13, SKY_BLUE);
        if !done {
            g.fill_ellipse(121, 164 + lround(sinf(t * 9.0)), 3, 5, GOLD);
            return;
        }
        for i in 0..26 {
            let x = (i * 67 + 13) % 236;
            let y = (40 + (i * 41) % 120 + lround(t * 30.0)) % STAGE_H;
            g.fill_rect(x, y, 3, 3, PARTY_COLORS[i as usize % 4]);
        }
    }

    fn paint_patient(&self, g: &mut Gfx, me: Kitty) {
        g.fill_ellipse(120, 196, 66, 8, rgb(150, 118, 106));
        Kitty {
            x: 116,
            y: 196,
            scale: 1.9,
            sad: true,
            ..me
        }
        .draw(g, &self.pet);
    }

    /// The instrument last used, held to the cat.
    fn paint_test(&self, g: &mut Gfx, t: f32) {
        let ill = self.pet.illness(self.pet.selected());
        let shake = lround(sinf(t * 12.0));
        match self.scene_step {
            1 => {
                g.draw_wide_line(150, 142, 182, 122, 4.0, pal::INK);
                g.draw_wide_line(150, 142, 182, 122, 3.0, pal::WHITE);
                g.draw_wide_line(150, 142, 172, 128, 1.2, theme::PLAY);
                g.fill_circle(150, 142, 5, theme::PLAY);
                let hot = ill == life::COLD;
                g.fill_round_rect(170, 84, 64, 30, 9, pal::WHITE);
                center(
                    g,
                    Font::SansBold9,
                    if hot { theme::PLAY } else { theme::HEALTH },
                    if hot { "39.8" } else { "38.2" },
                    202,
                    98,
                );
            }
            2 => {
                g.draw_wide_line(134, 164, 176, 150, 1.6, pal::INK);
                g.draw_wide_line(176, 150, 200, 120, 1.6, pal::INK);
                g.fill_circle(134, 165, 8, SKY_BLUE);
                g.fill_circle(134, 165, 5, pal::WHITE);
                if ill == life::TUMMY {
                    for (x, y) in [(158, 176), (168, 166), (82, 172)] {
                        g.draw_ellipse(x + shake, y, 5, 3, WINE);
                    }
                }
            }
            3 => {
                g.draw_ellipse(100, 190, 17, 12, SKY_BLUE);
                g.draw_ellipse(100, 190, 18, 13, SKY_BLUE);
                g.draw_wide_line(113, 198, 128, 204, 3.0, pal::INK);
                if ill == life::PAW {
                    for (x, y) in [(76, 184), (84, 172), (120, 172)] {
                        sparkle(g, x, y, 4 + shake, theme::PLAY);
                    }
                }
            }
            _ => {}
        }
    }

    // ---- panels --------------------------------------------------------

    fn paint_panel(&self, g: &mut Gfx) {
        let pet = &self.pet;
        let cat = pet.selected();
        let name = pet.name(cat);
        let life = pet.life();
        let title = |g: &mut Gfx, text: &str| {
            g.set_font(Font::SansBold12);
            let font = if g.text_width(text) > W - 12 {
                Font::SansBold9
            } else {
                Font::SansBold12
            };
            center(g, font, pal::INK, text, W / 2, 223);
        };
        let line = |g: &mut Gfx, text: &str| center(g, Font::Font2, MUTED, text, W / 2, 246);
        let main = |g: &mut Gfx, text: &str| button(g, 14, 264, 212, 44, GOLD, pal::INK, text);
        match self.scene {
            Scene::None => {}
            Scene::Morning => {
                let morning = local_minute().is_none_or(|minute| minute < 12 * 60);
                center(
                    g,
                    Font::SansBold12,
                    pal::INK,
                    if morning {
                        "Good morning!"
                    } else {
                        "Hello again!"
                    },
                    W / 2,
                    248,
                );
                center(
                    g,
                    Font::Font2,
                    MUTED,
                    text!(40, "{} is happy to see you", name).as_str(),
                    W / 2,
                    280,
                );
            }
            Scene::Card => {
                let fresh = life.card == 2;
                let streak = life.streak as i32;
                title(
                    g,
                    if fresh {
                        "Fresh start"
                    } else {
                        "Good phone day!"
                    },
                );
                for i in 0..STREAK_DAYS {
                    let x = 22 + i * 15;
                    let today = i == streak.min(STREAK_DAYS) - 1;
                    if today {
                        g.fill_circle(x, 243, 7, GOLD_DARK);
                    }
                    let color = if i < streak {
                        GOLD
                    } else if fresh && i < streak + 5 {
                        rgb(222, 140, 156)
                    } else {
                        rgb(158, 144, 174)
                    };
                    g.fill_circle(x, 243, 5, color);
                }
                let text = if fresh {
                    text!(40, "Over a limit, so no coins for it")
                } else {
                    text!(40, "Day {} of your streak", streak)
                };
                center(g, Font::Font2, pal::INK, text.as_str(), W / 2, 260);
                let collect = if life.pending != 0 {
                    text!(16, "Collect {}", life.pending)
                } else {
                    text!(16, "Let's go")
                };
                button(g, 14, 272, 212, 40, GOLD, pal::INK, collect.as_str());
            }
            Scene::Evening => self.paint_evening(g, name),
            Scene::Wish => {
                let life = pet.cat_life(cat);
                let wish = Wish::from(life.wish);
                let (heading, action, price) = self.wish_card();
                g.fill_round_rect(10, 212, 58, 48, 13, GOLD);
                g.fill_round_rect(12, 214, 54, 44, 11, CREAM);
                self.draw_wish_icon(g, wish, life.wish_cat, 39, 236);
                left(g, Font::SansBold12, pal::INK, heading.as_str(), 78, 224);
                if life.dream {
                    left(
                        g,
                        Font::Font2,
                        MUTED,
                        text!(40, "{} can only dream", name).as_str(),
                        78,
                        246,
                    );
                } else {
                    coin(g, 85, 246);
                    left(
                        g,
                        Font::Font2,
                        pal::INK,
                        text!(40, "3  {} loves this", name).as_str(),
                        97,
                        246,
                    );
                }
                button(g, 10, 268, 140, 42, GOLD, pal::INK, action.as_str());
                if price.is_none() && !life.swapped {
                    button(g, 158, 268, 72, 42, QUIET, CREAM, "Swap");
                } else {
                    button(g, 158, 268, 72, 42, QUIET, CREAM, "Later");
                }
            }
            Scene::Box(prize) => {
                if self.scene_step == 0 {
                    title(g, "What is in the box?");
                    return;
                }
                let (heading, text, action) = match prize {
                    BoxPrize::Coins(n) => (
                        text!(40, "{} coins!", n),
                        text!(40, "They were under the flap"),
                        text!(24, "Nice"),
                    ),
                    BoxPrize::Meal => (
                        text!(40, "A free meal!"),
                        text!(40, "The next one is on the box"),
                        text!(24, "Yum"),
                    ),
                    BoxPrize::Find(find) => (
                        text!(40, "{}: new!", FIND_NAMES[find as usize]),
                        text!(
                            40,
                            "Find {} of {}",
                            life.finds.count_ones(),
                            life::FIND_COUNT
                        ),
                        if find < life::TOY_COUNT {
                            text!(24, "Give it to {}", name)
                        } else {
                            text!(24, "Keep it")
                        },
                    ),
                    BoxPrize::Duplicate(find) => (
                        text!(40, "Another {}", FIND_NAMES[find as usize]),
                        text!(40, "Traded for 2 coins"),
                        text!(24, "Nice"),
                    ),
                    BoxPrize::Cat(other) => (
                        text!(40, "{} was in there!", pet.name(other)),
                        text!(40, "Best hiding place"),
                        text!(24, "Boo!"),
                    ),
                    BoxPrize::Butterfly => (
                        text!(40, "A butterfly!"),
                        text!(40, "{} loved chasing it", name),
                        text!(24, "Bye bye"),
                    ),
                };
                title(g, heading.as_str());
                line(g, text.as_str());
                main(g, action.as_str());
            }
            Scene::Gift(toy, gift) => {
                if self.scene_step == 0 {
                    title(g, text!(40, "{}, look!", name).as_str());
                    return;
                }
                let (heading, text) = match gift {
                    Gift::Ignored => (text!(40, "{} prefers the box", name), "Maybe another time"),
                    Gift::Played => (text!(40, "{} had fun", name), "Play went up"),
                    Gift::Favourite => (text!(40, "Still the best!"), "A favourite counts double"),
                    Gift::Revealed => (
                        text!(40, "{} loves {}", name, TOY_LOVES[toy as usize]),
                        "Favourite found!",
                    ),
                };
                title(g, heading.as_str());
                line(g, text);
                main(g, "Good cat");
            }
            Scene::Party(party) => {
                title(g, party_name(pet, party).as_str());
                if self.scene_step == 0 {
                    line(g, "Everyone came");
                    main(g, "Blow out the candle");
                } else {
                    line(g, self.scene_text);
                    main(g, "Thank you");
                }
            }
            Scene::Teach => {
                if self.scene_step != 0 {
                    let trick = if self.scene_step == 1 {
                        "High five"
                    } else {
                        "Backflip"
                    };
                    title(g, text!(40, "{} learned it!", name).as_str());
                    line(g, text!(40, "{} after every gold wish", trick).as_str());
                    main(g, "Good cat");
                    return;
                }
                title(g, text!(40, "Teach {} one trick", name).as_str());
                line(g, "It is for life");
                button(g, 8, 264, 108, 44, GOLD, pal::INK, "High five");
                button(g, 124, 264, 108, 44, SKY_BLUE, pal::INK, "Backflip");
            }
            Scene::Checkup => self.paint_checkup(g, name),
            Scene::Treatment => self.paint_treatment(g, cat, name),
            Scene::Cone => {
                title(g, "All patched up");
                line(g, "Cone stays on until tomorrow");
                main(g, text!(24, "Take {} home", name).as_str());
            }
        }
    }

    /// Good night and what today brought.
    fn paint_evening(&self, g: &mut Gfx, name: &str) {
        let life = self.pet.life();
        let t = millis().wrapping_sub(self.scene_at) as f32 / 1000.0;
        g.fill_screen(blend(BG, NIGHT, ramp(t, 0.0, RECAP_FADE)));
        // Whatever is under the veil shows through as its moment comes.
        let veil = |g: &mut Gfx, step: usize, y: i32, x: i32, w: i32, h: i32| {
            let show = ramp(t, RECAP[step], RECAP[step] + RECAP_FADE)
                * (1.0 - ramp(t, RECAP_END, RECAP_END + RECAP_FADE));
            if show < 1.0 {
                g.fill_rect_alpha(x, y, w, h, lround((1.0 - show) * 255.0) as u8, NIGHT);
            }
        };
        if t < RECAP[0] {
            return;
        }
        let title = if self.pet.count() > 1 {
            text!(40, "Good night, cats")
        } else {
            text!(40, "Good night, {}", name)
        };
        g.set_font(Font::SansBold9);
        let title = if g.text_width(title.as_str()) > 200 {
            text!(40, "Good night!")
        } else {
            title
        };
        g.set_font(Font::SansBold12);
        let font = if g.text_width(title.as_str()) > 176 {
            Font::SansBold9
        } else {
            Font::SansBold12
        };
        g.set_font(font);
        let x = (W - g.text_width(title.as_str()) - 26) / 2;
        art::draw_moon(g, x + 9, 225, 9, GOLD, NIGHT);
        left(g, font, rgb(255, 236, 200), title.as_str(), x + 26, 225);
        veil(g, 0, 212, 0, W, 27);
        let tiles = [
            (life.wishes_today as u16, "Wishes", rgb(146, 74, 112)),
            (life.wins_today as u16, "Games won", rgb(52, 112, 104)),
            (life.coins_today, "Coins", rgb(146, 98, 50)),
        ];
        for (i, (count, label, color)) in tiles.into_iter().enumerate() {
            if t < RECAP[1 + i] {
                break;
            }
            let x = deck::care_x(i as i32);
            g.fill_round_rect(x, 242, 74, 47, 10, color);
            let count = text!(8, "{}", count);
            g.set_font(Font::SansBold12);
            let start = x + (74 - g.text_width(count.as_str()) - 32) / 2;
            match i {
                0 => art::draw_heart(g, start + 13, 257, 8, theme::LOVE),
                1 => deck::gamepad(g, start + 13, 256),
                _ => coin(g, start + 15, 257),
            }
            left(g, Font::SansBold12, CREAM, count.as_str(), start + 34, 257);
            center(g, Font::Font2, CREAM, label, x + 37, 279);
            veil(g, 1 + i, 242, x, 74, 47);
        }
        if t >= RECAP[4] {
            if life.streak != 0 {
                center(
                    g,
                    Font::Font2,
                    GOLD,
                    text!(40, "Good phone streak: day {}", life.streak).as_str(),
                    W / 2,
                    304,
                );
            } else {
                let line = if self.pet.box_ready() {
                    "The box will wait for you"
                } else {
                    "A new box comes in the morning"
                };
                center(g, Font::Font2, rgb(180, 190, 250), line, W / 2, 304);
            }
            veil(g, 4, 294, 0, W, 22);
        }
        deck::night_stars(g, NIGHT);
    }

    fn paint_checkup(&self, g: &mut Gfx, name: &str) {
        let ill = self.pet.illness(self.pet.selected());
        for i in 0..3 {
            let x = deck::care_x(i);
            let on = self.scene_step as i32 == i + 1;
            g.fill_round_rect(
                x,
                215,
                74,
                50,
                10,
                if on { shade(GOLD) } else { shade(TILE) },
            );
            g.fill_round_rect(x, 211, 74, 50, 10, if on { GOLD } else { TILE });
            let cx = x + 37;
            match i {
                0 => {
                    g.draw_wide_line(cx - 9, 233, cx + 10, 221, 3.4, pal::INK);
                    g.draw_wide_line(cx - 9, 233, cx + 10, 221, 2.2, pal::WHITE);
                    g.fill_circle(cx - 9, 233, 4, theme::PLAY);
                }
                1 => {
                    for (x0, y0, x1, y1) in [
                        (-9, 217, -6, 228),
                        (5, 217, 2, 228),
                        (-6, 228, 2, 228),
                        (-2, 228, 2, 236),
                        (2, 236, 10, 233),
                    ] {
                        g.draw_wide_line(cx + x0, y0, cx + x1, y1, 1.4, pal::INK);
                    }
                    g.fill_circle(cx + 11, 230, 5, SKY_BLUE);
                }
                _ => deck::draw_tool(g, Tool::Hands, cx, 226),
            }
            center(
                g,
                Font::Font2,
                pal::INK,
                ["Heat", "Listen", "Paws"][i as usize],
                cx,
                251,
            );
        }
        if self.scene_step == ill && ill != 0 {
            let found = [
                "",
                "Hot forehead: a cold",
                "Rumbling: a tummy ache",
                "Ouch! A sore paw",
            ][ill as usize];
            button(g, 6, 274, 228, 38, GOLD, pal::INK, found);
            return;
        }
        let text = match self.scene_step {
            0 => text!(40, "What is wrong with {}?", name),
            1 => text!(40, "No fever. Keep looking."),
            2 => text!(40, "Sounds fine. Keep looking."),
            _ => text!(40, "Paws are fine. Keep looking."),
        };
        center(g, Font::Font2, pal::INK, text.as_str(), W / 2, 285);
        for i in 0..3 {
            let done = self.tests_done & (1 << i) != 0;
            g.fill_circle(
                108 + i * 12,
                304,
                3,
                if done {
                    theme::GOOD
                } else {
                    rgb(158, 144, 174)
                },
            );
        }
    }

    fn paint_treatment(&self, g: &mut Gfx, cat: u8, name: &str) {
        let pet = &self.pet;
        if pet.in_treatment(cat) {
            let (progress, left_minutes) = pet.recovery(cat);
            let doses = pet.cat_life(cat).doses;
            left(g, Font::SansBold9, pal::INK, "Getting well", 12, 219);
            let hours = text!(20, "{} h {:02} m", left_minutes / 60, left_minutes % 60);
            right(
                g,
                Font::Font2,
                MUTED,
                if pet.dose_due(cat) {
                    "dose is due"
                } else {
                    hours.as_str()
                },
                230,
                219,
            );
            g.fill_round_rect(12, 235, 216, 12, 6, BAR_BG);
            g.fill_round_rect(
                12,
                235,
                (216 * progress as i32 / 100).max(12),
                12,
                6,
                theme::GOOD,
            );
            if doses != 0 {
                for (x, on) in [(24, true), (120, doses >= 2), (216, false)] {
                    g.fill_circle(
                        x,
                        241,
                        9,
                        if on {
                            rgb(35, 105, 70)
                        } else {
                            rgb(128, 114, 146)
                        },
                    );
                    if on {
                        g.draw_wide_line(x - 4, 241, x - 1, 244, 1.2, pal::WHITE);
                        g.draw_wide_line(x - 1, 244, x + 4, 238, 1.2, pal::WHITE);
                    } else {
                        g.fill_circle(x, 241, 6, BG);
                    }
                }
            }
            button(
                g,
                14,
                268,
                212,
                42,
                GOLD,
                pal::INK,
                if pet.dose_due(cat) {
                    "Give the second dose"
                } else {
                    "Sleep well"
                },
            );
            return;
        }
        let (heading, price, action) = if pet.needs_vet(cat) {
            ("The paw got worse", crate::pet::VET_PRICE, "Go to the vet")
        } else {
            let name = ["", "It is a cold", "It is a tummy ache", "It is a sore paw"]
                [pet.illness(cat) as usize];
            (name, crate::pet::MEDICINE_PRICE, "Medicine")
        };
        center(g, Font::SansBold9, pal::INK, heading, W / 2, 219);
        button(g, 6, 232, 228, 38, GOLD, pal::INK, "");
        left(g, Font::SansBold9, pal::INK, action, 24, 251);
        coin(g, 192, 251);
        left(
            g,
            Font::SansBold9,
            pal::INK,
            text!(6, "{}", price).as_str(),
            203,
            251,
        );
        let note = if !self.scene_text.is_empty() {
            text!(40, "{}", self.scene_text)
        } else if pet.needs_vet(cat) {
            text!(40, "{} will wear a cone for a day", name)
        } else {
            text!(40, "2 doses, well the same day")
        };
        center(
            g,
            Font::Font2,
            if self.scene_text.is_empty() {
                MUTED
            } else {
                WINE
            },
            note.as_str(),
            W / 2,
            282,
        );
        g.fill_round_rect(6, 292, 228, 25, 9, QUIET);
        center(
            g,
            Font::Font2,
            CREAM,
            if pet.needs_vet(cat) {
                "Not now"
            } else {
                "Rest only: free, 4 days"
            },
            W / 2,
            304,
        );
    }

    // ---- taps ----------------------------------------------------------

    pub(super) fn open_checkup(&mut self) {
        let cat = self.pet.selected();
        self.start_scene(if self.pet.in_treatment(cat) || self.pet.needs_vet(cat) {
            Scene::Treatment
        } else {
            Scene::Checkup
        });
    }

    pub(super) fn open_box(&mut self) {
        let prize = self.pet.open_box(random(100));
        self.start_scene(Scene::Box(prize));
    }

    pub(super) fn press_scene(&mut self, x: i32, y: i32) {
        let now = millis();
        let age = now.wrapping_sub(self.scene_at);
        let panel = y >= PANEL_Y;
        let main = y >= 260;
        match self.scene {
            Scene::None => self.finish_scene(),
            // A tap skips ahead.
            Scene::Morning => {
                if age > 600 {
                    self.scene_at = now.wrapping_sub(4200);
                }
            }
            Scene::Evening => {
                let end = (RECAP_END * 1000.0) as u32;
                if (1500..end).contains(&age) {
                    self.scene_at = now.wrapping_sub(end);
                }
            }
            Scene::Card => {
                if main {
                    let coins = self.pet.life().pending;
                    self.pet.collect();
                    self.finish_scene();
                    if coins != 0 {
                        self.toast(text!(40, "Good phone day  +{}", coins), true);
                    }
                }
            }
            Scene::Wish => {
                let life = *self.pet.cat_life(self.pet.selected());
                if !panel {
                    self.finish_scene();
                } else if main && x < 154 {
                    self.start_wish();
                } else if main {
                    if !life.swapped && self.wish_card().2.is_none() {
                        self.pet.swap_wish(self.pet.selected());
                        // The next idea comes in a few seconds.
                        self.gold_at[self.pet.selected() as usize] =
                            now.wrapping_sub(15 * 60_000 - 8_000);
                    }
                    self.finish_scene();
                }
            }
            Scene::Box(prize) => {
                if self.scene_step == 0 || !main {
                    return;
                }
                match prize {
                    BoxPrize::Find(find) if find < life::TOY_COUNT => self.give_toy(find),
                    _ => self.finish_scene(),
                }
            }
            Scene::Gift(..) => {
                if self.scene_step != 0 && main {
                    self.finish_scene();
                }
            }
            Scene::Party(party) => {
                if !main {
                    return;
                }
                if self.scene_step != 0 {
                    self.finish_scene();
                    return;
                }
                self.scene_text = if self.pet.celebrate(party) {
                    "A present: the party hat"
                } else {
                    "A present: 10 coins"
                };
                self.scene_step = 1;
                self.draw_panel();
            }
            Scene::Teach => {
                if self.scene_step != 0 {
                    if main {
                        self.finish_scene();
                    }
                } else if !panel {
                    self.finish_scene();
                } else if main {
                    self.scene_step = 1 + (x >= W / 2) as u8;
                    self.scene_at = now;
                    self.pet.learn(self.pet.selected(), self.scene_step);
                    self.draw_panel();
                }
            }
            Scene::Checkup => {
                let found = self.scene_step != 0
                    && self.scene_step == self.pet.illness(self.pet.selected());
                if !panel {
                    self.finish_scene();
                } else if y >= 270 && found {
                    self.start_scene(Scene::Treatment);
                } else if y < 268 {
                    let test = (x / 80).clamp(0, 2) as u8;
                    self.scene_step = test + 1;
                    self.tests_done |= 1 << test;
                    self.draw_panel();
                }
            }
            Scene::Treatment => self.press_treatment(y),
            Scene::Cone => {
                if main {
                    self.finish_scene();
                }
            }
        }
    }

    fn press_treatment(&mut self, y: i32) {
        let cat = self.pet.selected();
        if y < PANEL_Y || (self.pet.in_treatment(cat) && !self.pet.dose_due(cat)) {
            self.finish_scene();
            return;
        }
        if self.pet.dose_due(cat) {
            if y >= 260 && self.pet.second_dose() {
                self.draw_panel();
            }
            return;
        }
        let vet = self.pet.needs_vet(cat);
        if y >= 288 {
            if vet || !self.pet.rest_only() {
                self.finish_scene();
                return;
            }
        } else if vet {
            if self.pet.visit_vet() {
                self.start_scene(Scene::Cone);
                return;
            }
            self.scene_text = "Not enough coins yet";
        } else if !self.pet.give_medicine() {
            self.scene_text = "Not enough coins yet";
        }
        self.draw_panel();
    }

    pub(super) fn paint_wish_burst(&self, g: &mut Gfx, x: i32, y: i32, now: u32) {
        let age = now.wrapping_sub(self.wish_done_at) as f32 / 1000.0;
        if self.wish_done_at == 0 || age >= 1.6 {
            return;
        }
        let burst = age / 0.6;
        if burst < 1.0 {
            for i in 0..10 {
                let angle = i as f32 * PI / 5.0;
                sparkle(
                    g,
                    x + lround(cosf(angle) * burst * 42.0),
                    y + lround(sinf(angle) * burst * 34.0),
                    4 - lround(burst * 3.0),
                    GOLD,
                );
            }
        }
        // Coins fly to the shop tab.
        for i in 0..self.wish_paid.min(4) {
            let p = (age - 0.1 - i as f32 * 0.15) / 0.65;
            if (0.0..1.0).contains(&p) {
                coin(
                    g,
                    mix(x as f32, 150.0, ease(p)) + lround(sinf(p * PI) * 26.0),
                    mix(y as f32, 230.0, p * p),
                );
            }
        }
        floating_hearts(g, x, y, age - 0.2);
    }
}
