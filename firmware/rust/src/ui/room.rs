//! The animated room: drawn a strip at a time, so drawing only reads state.

use super::*;
use crate::math::{cosf, fmodf, roundf, sinf, sqrtf};

/// One cat as drawCatPose wants it.
#[derive(Clone, Copy, Default)]
pub(super) struct CatDraw {
    x: i32,
    y: i32,
    pose: CatPose,
    settle: f32,
    roll: f32,
    walk: f32,
    direction: i32,
    phase: f32,
    reach: f32,
    reaches_up: bool,
}

impl CatDraw {
    fn draw(&self, g: &mut Gfx) {
        art::draw_cat_pose(
            g,
            self.x,
            self.y,
            &self.pose,
            self.settle,
            self.roll,
            self.walk,
            self.direction,
            self.phase,
            self.reach,
            self.reaches_up,
        );
    }
}

/// Everything the room needs to draw one frame, worked out once by render_stage.
#[derive(Clone, Copy)]
pub(super) struct RoomFrame {
    now: u32,
    t: f32,
    asleep: bool,
    bowl: bool,
    purr: bool,
    other_heart: bool,
    other_bowl: bool,
    social_mark: bool,
    bowl_level: i32,
    head_top: i32,
    cat_floor: i32,
    other_floor: i32,
    cat: CatDraw,
    other: CatDraw,
    bubble: Reaction,
}

/// Arduino constrain: no panic when the bounds cross.
pub(super) fn constrain<T: PartialOrd>(v: T, low: T, high: T) -> T {
    if v < low {
        low
    } else if v > high {
        high
    } else {
        v
    }
}

/// Finds from outside, as "The ... brought a visitor".
const NATURE: [&str; 6] = ["leaf", "shell", "acorn", "flower", "pebble", "pine cone"];

impl Ui<'_> {
    pub(super) fn perch_x(&self) -> i32 {
        self.decor_x(Decor::Perch)
    }

    pub(super) fn window_x(&self) -> i32 {
        if self.shows_decor(Decor::Perch) {
            self.perch_x() - WINDOW_W / 2
        } else {
            43
        }
    }

    pub(super) fn wall_light_x(&self) -> i32 {
        if self.window_x() + WINDOW_W / 2 < W / 2 {
            W - 32
        } else {
            32
        }
    }

    pub(super) fn room_darkness(&self, outdoors: f32, shade_position: f32) -> f32 {
        let open = outdoors
            * if self.shows_decor(Decor::Lamp) {
                0.78
            } else {
                1.0
            };
        let dark = open + (1.0 - open) * ease(shade_position);
        if self.room_light[self.room_cat as usize] {
            dark * 0.22
        } else {
            dark
        }
    }

    pub(super) fn draw_room(&self, g: &mut Gfx, outdoor_darkness: f32) {
        let lift = ROOM_GROUND_SHIFT;
        let lit = self.room_light[self.room_cat as usize];
        let light_x = self.wall_light_x();
        let darkness = self.room_darkness(outdoor_darkness, self.shade_position);
        let paint = ROOM_PAINTS[self.pet.room_color(self.room_cat) as usize];
        let wall = blend(paint, WALL_NIGHT, darkness);
        let floor = blend(
            if self.room_cat != 0 {
                rgb(225, 194, 181)
            } else {
                FLOOR_DAY
            },
            FLOOR_NIGHT,
            darkness,
        );
        g.fill_screen(wall);
        if lit {
            let mut radius = 48;
            while radius >= 12 {
                g.fill_circle(
                    light_x,
                    WALL_LIGHT_Y - 4,
                    radius,
                    blend(wall, rgb(255, 224, 155), (60 - radius) as f32 / 75.0),
                );
                radius -= 12;
            }
        }
        g.fill_rect(
            0,
            99 + lift,
            W,
            30,
            blend(
                blend(paint, rgb(113, 146, 177), 0.38),
                rgb(53, 49, 84),
                darkness,
            ),
        );
        let trim = blend(rgb(250, 239, 221), rgb(98, 85, 111), darkness);
        g.fill_rect(0, 99 + lift, W, 3, trim);
        g.fill_rect(0, 126 + lift, W, 3, trim);
        g.fill_rect(0, 129 + lift, W, STAGE_H - 129 - lift, floor);
        let joint = blend(rgb(192, 154, 119), rgb(77, 67, 103), darkness);
        for y in [135, 144, 155] {
            g.draw_fast_hline(0, y + lift, W, joint);
        }
        let mut x = 24;
        while x < W {
            g.draw_fast_vline(x, 129 + lift, 6, joint);
            g.draw_fast_vline(x + 19, 136 + lift, 8, joint);
            g.draw_fast_vline(x - 15, 145 + lift, 10, joint);
            x += 55;
        }

        // Window and sill sit behind the cat and furniture.
        let has_perch = self.shows_decor(Decor::Perch);
        let (wx, wy, ww, wh) = (self.window_x(), WINDOW_Y, WINDOW_W, WINDOW_H);
        let frame = blend(rgb(255, 245, 221), rgb(112, 99, 142), darkness);
        let sky = blend(rgb(105, 171, 225), rgb(20, 24, 56), outdoor_darkness);
        let horizon = blend(rgb(246, 221, 177), rgb(78, 73, 118), outdoor_darkness);
        g.fill_round_rect(wx - 5, wy - 5, ww + 10, wh + 10, 4, frame);
        // Clip to the window inside the current strip, then put the strip's clip back.
        let (clip_x, clip_y, clip_w, clip_h) = g.clip_rect();
        let window_top = wy.max(clip_y);
        let window_bottom = (wy + wh).min(clip_y + clip_h);
        if window_bottom > window_top {
            g.set_clip_rect(wx, window_top, ww, window_bottom - window_top);
            let mut y = 0;
            while y < 32 {
                g.fill_rect(wx, wy + y, ww, 3, blend(sky, horizon, y as f32 / 32.0));
                y += 3;
            }
            let stars = blend(sky, rgb(239, 227, 185), outdoor_darkness);
            for i in 0..10 {
                g.draw_pixel(wx + 2 + (7 + i * 19) % 54, wy + 3 + i * 11 % 22, stars);
            }
            if outdoor_darkness < 0.75 {
                let sun_y = wy + 11 + (outdoor_darkness * 24.0) as i32;
                g.fill_circle(
                    wx + 43,
                    sun_y,
                    8,
                    blend(rgb(251, 209, 128), horizon, outdoor_darkness),
                );
                g.fill_circle(
                    wx + 43,
                    sun_y,
                    5,
                    blend(rgb(255, 235, 167), horizon, outdoor_darkness),
                );
            }
            if outdoor_darkness > 0.15 {
                art::draw_moon(g, wx + 12, wy + 12, 6, stars, blend(sky, horizon, 0.36));
            }
            let clouds = blend(rgb(250, 235, 216), horizon, outdoor_darkness);
            g.fill_ellipse(wx + 18, wy + 19, 9, 2, clouds);
            g.fill_ellipse(wx + 14, wy + 17, 4, 2, clouds);
            g.fill_ellipse(wx + 43, wy + 24, 11, 2, clouds);
            let ridge = blend(rgb(108, 143, 158), rgb(51, 58, 95), outdoor_darkness);
            g.fill_triangle(wx - 11, wy + 35, wx + 19, wy + 22, wx + 37, wy + 35, ridge);
            g.fill_triangle(wx + 23, wy + 35, wx + 43, wy + 26, wx + 65, wy + 35, ridge);
            g.fill_rect(
                wx,
                wy + 33,
                ww,
                wh - 33,
                blend(rgb(107, 172, 177), rgb(44, 61, 85), outdoor_darkness),
            );
            for i in 0..5 {
                g.draw_fast_hline(
                    wx + 15 + (i * 11) % 27,
                    wy + 34 + i * 2,
                    4 + i,
                    blend(horizon, ridge, 0.55),
                );
            }
            let pines = blend(rgb(54, 114, 100), rgb(28, 50, 66), outdoor_darkness);
            g.fill_ellipse(wx + 28, wy + 51, 40, 9, pines);
            for x in [2, 8, 49, 56] {
                let base = wy + 44 + x % 3;
                let height = 10 + x % 5;
                g.fill_triangle(
                    wx + x - 4,
                    base,
                    wx + x + 4,
                    base,
                    wx + x,
                    base - height,
                    pines,
                );
                g.fill_triangle(
                    wx + x - 3,
                    base - 4,
                    wx + x + 3,
                    base - 4,
                    wx + x,
                    base - height - 2,
                    pines,
                );
            }
            self.draw_window_life(g, wx, wy);
            g.set_clip_rect(clip_x, clip_y, clip_w, clip_h);
        }
        g.fill_rect(wx + ww / 2 - 1, wy, 3, wh, frame);
        g.fill_rect(wx, wy + wh / 2, ww, 2, frame);
        g.fill_round_rect(wx - 8, wy + wh + 1, ww + 16, 5, 2, frame);

        let shade_drop = lround((wh - 1) as f32 * ease(self.shade_position));
        if shade_drop != 0 {
            let fabric = blend(rgb(199, 153, 123), rgb(91, 75, 112), darkness);
            let hem = wy + 2 + shade_drop;
            g.fill_rect(wx, wy + 2, ww, shade_drop, fabric);
            let mut y = wy + 9;
            while y < hem - 1 {
                g.draw_fast_hline(wx + 1, y, ww - 2, shade(fabric));
                y += 7;
            }
            g.draw_fast_hline(wx, hem - 1, ww, trim);
        }

        if self.shows_decor(Decor::Picture) {
            let x = self.decor_x(Decor::Picture);
            let picture = blend(rgb(248, 233, 201), rgb(102, 85, 114), darkness);
            g.fill_round_rect(x - 15, 53, 31, 36, 3, shade(picture));
            g.fill_rect(x - 12, 56, 25, 30, picture);
            g.fill_circle(x + 4, 64, 3, blend(pal::YELLOW, picture, darkness));
            g.fill_triangle(
                x - 10,
                83,
                x - 2,
                68,
                x + 7,
                83,
                blend(rgb(112, 160, 130), rgb(50, 68, 89), darkness),
            );
            g.fill_triangle(
                x - 1,
                83,
                x + 6,
                73,
                x + 11,
                83,
                blend(rgb(153, 182, 138), rgb(63, 81, 103), darkness),
            );
        }

        if self.pet.shelf_in(self.room_cat) && !g.misses(finds::SHELF_Y - 54, finds::SHELF_Y + 16) {
            let x = self.shelf_x();
            if darkness > 0.5 {
                for place in
                    (0..3).filter(|&place| self.pet.shelf_find(place) == Some(crate::life::STAR))
                {
                    let pulse = lround(sinf(self.room_frame as f32 * 0.002) * 1.5);
                    for (radius, glow) in [(38, 0.12), (30, 0.22), (21, 0.36)] {
                        g.fill_circle(
                            finds::place_x(x, place),
                            finds::SHELF_Y - 12,
                            radius + pulse,
                            blend(wall, rgb(255, 224, 155), glow),
                        );
                    }
                }
            }
            finds::draw_shelf(
                g,
                x,
                finds::SHELF_Y,
                &self.pet,
                self.room_frame as f32 / 1000.0,
            );
        }

        let leaf = blend(rgb(87, 150, 110), rgb(56, 101, 87), darkness);
        let light_leaf = blend(rgb(125, 176, 115), rgb(77, 116, 104), darkness);
        let pot = blend(rgb(201, 120, 83), rgb(115, 75, 81), darkness);
        if self.shows_decor(Decor::PottedPlant) && !g.misses(95 + lift, 143 + lift) {
            let x = self.decor_x(Decor::PottedPlant);
            g.draw_fast_vline(x, 101 + lift, 29, leaf);
            g.fill_ellipse(x - 6, 110 + lift, 6, 11, leaf);
            g.fill_ellipse(x + 6, 105 + lift, 6, 9, light_leaf);
            g.fill_ellipse(x + 7, 119 + lift, 8, 5, leaf);
            g.fill_round_rect(x - 10, 127 + lift, 20, 15, 4, pot);
            g.fill_round_rect(
                x - 12,
                125 + lift,
                24,
                5,
                2,
                blend(rgb(223, 143, 102), pot, darkness),
            );
        }
        if self.shows_decor(Decor::Plant) {
            let x = self.decor_x(Decor::Plant);
            g.draw_line(x, 53, x - 9, 75, trim);
            g.draw_line(x, 53, x + 9, 75, trim);
            g.fill_ellipse(x - 4, 73, 7, 5, leaf);
            g.fill_ellipse(x + 6, 71, 8, 5, light_leaf);
            g.fill_round_rect(x - 9, 75, 18, 9, 3, pot);
            g.draw_line(x + 8, 81, x + 11, 95, leaf);
            g.fill_ellipse(x + 13, 89, 5, 3, light_leaf);
            g.fill_ellipse(x + 10, 95, 4, 3, leaf);
        }

        let cabinet = blend(rgb(169, 111, 76), rgb(91, 69, 91), darkness);
        let has_drawers = self.shows_decor(Decor::Drawers);
        let drawer_x = self.decor_x(Decor::Drawers);
        if has_drawers && !g.misses(102 + lift, 143 + lift) {
            g.fill_round_rect(drawer_x - 21, 106 + lift, 43, 33, 4, cabinet);
            g.fill_round_rect(
                drawer_x - 24,
                103 + lift,
                49,
                6,
                2,
                blend(rgb(208, 153, 108), cabinet, darkness),
            );
            g.draw_fast_hline(drawer_x - 15, 122 + lift, 31, shade(cabinet));
            for y in [115, 130] {
                g.draw_fast_hline(drawer_x - 3, y + lift, 7, trim);
            }
            g.fill_rect(drawer_x - 18, 137 + lift, 5, 5, shade(cabinet));
            g.fill_rect(drawer_x + 14, 137 + lift, 5, 5, shade(cabinet));
        }
        if self.shows_decor(Decor::Lamp) {
            let x = self.decor_x(Decor::Lamp);
            let base = if has_drawers && (x - drawer_x).abs() <= 16 {
                103 + lift
            } else {
                ROOM_FLOOR_Y - 4
            };
            let lamp = blend(rgb(243, 211, 152), rgb(254, 198, 122), darkness);
            g.fill_rect(x - 1, base - 21, 3, 20, trim);
            g.fill_ellipse(x, base, 10, 2, trim);
            g.fill_triangle(x - 13, base - 17, x + 12, base - 17, x - 6, base - 35, lamp);
            g.fill_triangle(x - 6, base - 35, x + 5, base - 35, x + 12, base - 17, lamp);
            g.draw_fast_hline(x - 13, base - 17, 26, shade(lamp));
        }

        for plant in [Decor::Fern, Decor::Succulent, Decor::Flowers] {
            if !self.shows_decor(plant) || g.misses(ROOM_FLOOR_Y - 45, ROOM_FLOOR_Y) {
                continue;
            }
            let x = self.decor_x(plant);
            let base = ROOM_FLOOR_Y - 4;
            let bloom = blend(rgb(245, 138, 163), rgb(145, 79, 110), darkness);
            if plant == Decor::Fern {
                for dx in [-10i32, -6, 0, 6, 10] {
                    let top = base - 33 + dx.abs();
                    g.draw_line(x, base - 9, x + dx, top, leaf);
                    for n in 0..3 {
                        let twig_x = x + dx * (4 - n) / 4;
                        g.fill_ellipse(twig_x - 2, top + n * 5, 4, 2, leaf);
                        g.fill_ellipse(twig_x + 2, top + n * 5 - 2, 4, 2, light_leaf);
                    }
                }
            } else if plant == Decor::Succulent {
                for dx in [-7i32, -3, 0, 4, 8] {
                    g.fill_ellipse(
                        x + dx,
                        base - 14 - (8 - dx.abs()),
                        3,
                        5 + (8 - dx.abs()) / 2,
                        if dx % 2 != 0 { leaf } else { light_leaf },
                    );
                }
            } else {
                for dx in [-8i32, 0, 8] {
                    let top = base - 29 + dx.abs() / 2;
                    g.draw_line(x, base - 9, x + dx, top, leaf);
                    for side in [-1, 1] {
                        g.fill_circle(x + dx + side * 2, top + 1, 2, bloom);
                    }
                    g.fill_circle(x + dx, top - 2, 2, bloom);
                    g.fill_circle(x + dx, top, 1, pal::YELLOW);
                }
            }
            g.fill_round_rect(
                x - 8,
                base - 10,
                17,
                11,
                3,
                if plant == Decor::Succulent {
                    rgb(91, 145, 171)
                } else {
                    pot
                },
            );
        }

        if has_perch {
            let shelf = ROOM_FLOOR_Y - PERCH_HEIGHT;
            let wood = blend(rgb(143, 90, 58), rgb(86, 56, 76), darkness);
            let px = self.perch_x();
            g.fill_rect(px - 23, shelf + 4, 5, 11, wood);
            g.fill_rect(px + 18, shelf + 4, 5, 11, wood);
            g.fill_round_rect(px - 34, shelf, 68, 7, 3, wood);
            g.fill_round_rect(px - 30, shelf - 5, 60, 6, 3, rgb(112, 173, 154));
        }

        let blue_rug = self.shows_decor(Decor::Rug);
        let rug_x = if blue_rug {
            self.decor_x(Decor::Rug)
        } else {
            CAT_X
        };
        let rug = blend(
            if blue_rug {
                rgb(88, 153, 180)
            } else if self.room_cat != 0 {
                rgb(145, 120, 180)
            } else {
                rgb(213, 122, 131)
            },
            rgb(105, 75, 123),
            darkness,
        );
        g.fill_ellipse(rug_x, ROOM_FLOOR_Y + 4, 59, 9, shade(rug));
        g.fill_ellipse(rug_x, ROOM_FLOOR_Y + 3, 55, 7, rug);
        g.draw_ellipse(
            rug_x,
            ROOM_FLOOR_Y + 3,
            49,
            4,
            blend(rgb(243, 178, 169), shade(rug), darkness),
        );

        if self.shows_decor(Decor::Bed) {
            let x = self.decor_x(Decor::Bed);
            let fabric = blend(rgb(168, 100, 139), rgb(104, 66, 124), darkness);
            g.fill_ellipse(x, ROOM_FLOOR_Y + 2, 31, 7, shade(fabric));
            g.fill_round_rect(x - 30, ROOM_FLOOR_Y - 16, 60, 18, 8, fabric);
            g.fill_ellipse(
                x,
                ROOM_FLOOR_Y - 10,
                25,
                6,
                blend(rgb(233, 156, 175), fabric, darkness),
            );
            g.fill_ellipse(x + 12, ROOM_FLOOR_Y - 12, 9, 4, trim);
            g.draw_fast_hline(x - 17, ROOM_FLOOR_Y - 3, 30, shade(fabric));
        }
        if self.shows_decor(Decor::Post) && !g.misses(ROOM_FLOOR_Y - 42, ROOM_FLOOR_Y + 4) {
            let x = self.decor_x(Decor::Post);
            let rope = blend(rgb(219, 178, 112), rgb(116, 82, 91), darkness);
            g.fill_round_rect(x - 19, ROOM_FLOOR_Y - 4, 38, 7, 3, cabinet);
            g.fill_round_rect(x - 6, ROOM_FLOOR_Y - 37, 12, 36, 3, rope);
            let mut y = ROOM_FLOOR_Y - 32;
            while y < ROOM_FLOOR_Y - 6 {
                g.draw_line(x - 5, y, x + 5, y + 2, shade(rope));
                y += 4;
            }
            g.fill_round_rect(x - 15, ROOM_FLOOR_Y - 40, 30, 6, 3, cabinet);
            g.draw_fast_vline(x + 10, ROOM_FLOOR_Y - 34, 15, trim);
            g.fill_circle(x + 10, ROOM_FLOOR_Y - 17, 3, pal::PINK);
        }

        // Leave the shade pull and wall fixture visible over placed wall decor.
        let pull_x = wx + ww - 8;
        let shade_rail = blend(rgb(163, 110, 89), rgb(105, 88, 123), darkness);
        g.fill_round_rect(wx - 3, wy - 2, ww + 6, 7, 3, shade_rail);
        g.draw_fast_vline(pull_x, wy + 5, 17, trim);
        g.fill_circle(pull_x, wy + 23, 4, shade_rail);
        g.fill_circle(pull_x, wy + 23, 2, trim);

        g.fill_round_rect(light_x - 5, WALL_LIGHT_Y - 6, 10, 22, 3, shade(trim));
        g.fill_ellipse(
            light_x,
            WALL_LIGHT_Y + 2,
            9,
            5,
            if lit { rgb(255, 225, 136) } else { trim },
        );
        let glass = if lit {
            rgb(255, 216, 109)
        } else {
            rgb(132, 129, 152)
        };
        g.fill_triangle(
            light_x - 14,
            WALL_LIGHT_Y - 2,
            light_x + 14,
            WALL_LIGHT_Y - 2,
            light_x - 8,
            WALL_LIGHT_Y - 14,
            glass,
        );
        g.fill_triangle(
            light_x - 8,
            WALL_LIGHT_Y - 14,
            light_x + 8,
            WALL_LIGHT_Y - 14,
            light_x + 14,
            WALL_LIGHT_Y - 2,
            glass,
        );
        g.draw_fast_hline(light_x - 14, WALL_LIGHT_Y - 2, 29, shade(glass));
    }

    fn draw_leap(&self, g: &mut Gfx, cat: &CatDraw, now: u32) {
        let age = now.wrapping_sub(self.leap.at);
        if self.leap.kind == 0 || age >= scenes::LEAP_MS {
            cat.draw(g);
            return;
        }
        let p = age as f32 / scenes::LEAP_MS as f32;
        let arc = sinf(p * PI);
        let mut cat = *cat;
        if self.leap.kind == 2 {
            cat.y -= lround(arc * 58.0);
            if (0.3..0.7).contains(&p) {
                g.upside_down(cat.y - 28, |g| cat.draw(g));
                return;
            }
        } else {
            cat.y -= lround(arc * if self.leap.kind == 3 { 26.0 } else { 8.0 });
            cat.reach = arc;
            cat.reaches_up = true;
        }
        cat.draw(g);
    }

    pub(super) fn render_stage(&mut self) {
        let now = millis();
        {
            let a = self.animation_mut();
            if a.kind != Reaction::None && now.wrapping_sub(a.at) >= a.duration {
                a.kind = Reaction::None;
            }
        }
        let anim = *self.animation();
        let t = if anim.kind == Reaction::None {
            0.0
        } else {
            now.wrapping_sub(anim.at) as f32 / anim.duration as f32
        };

        let asleep = self.pet.sleeping();
        let meal = !asleep && anim.kind == Reaction::Eat;
        let meal_age = if meal { now.wrapping_sub(anim.at) } else { 0 };
        let meal_approach = meal && meal_age < anim.approach;
        let meal_direction = if anim.bowl_x as f32 > anim.meal_from {
            1
        } else {
            -1
        };
        let laser_visible = self.laser_held;
        let elapsed = now.wrapping_sub(self.room_frame).min(150);
        self.room_frame = now;
        self.update_wish(now);
        self.update_ball(now, elapsed);
        let room = self.room_cat as usize;
        let selected = self.pet.selected();
        let sel = selected as usize;
        let ball = self.balls[room];
        let ball_playing = ball.play_at != 0;
        let active_ball_play = ball_playing && ball.player == selected;
        let has_post = self.pet.decor_placed(self.room_cat, Decor::Post);
        let post_x = self.decor_x(Decor::Post);
        let post_side = if post_x < W / 2 { 1 } else { -1 };
        let post_stop = post_x + POST_STANDOFF * post_side;
        let post_occupied = has_post
            && ((self.walk_target == post_stop
                && (fabsf(self.cat_x - post_stop as f32) >= 0.5
                    || now.wrapping_sub(self.last_walk) < POST_SCRATCH_MS))
                || (self.visiting
                    && self.other_walk_to == post_stop as f32
                    && now.wrapping_sub(self.other_walk_at) < 1450 + POST_SCRATCH_MS));
        let busy = post_occupied
            || ball_playing
            || self.laser_held
            || self.laser_pounce().active()
            || self.brush_held
            || (self.touching && self.down_hit != Hit::OtherCat)
            || anim.kind != Reaction::None;
        self.update_social(now, busy);
        let visiting_action = self.social != Social::None;
        let social_time = if visiting_action {
            now.wrapping_sub(self.social_at)
        } else {
            0
        };
        let social_approach = if visiting_action && social_time < SOCIAL_APPROACH_MS {
            sinf(social_time as f32 * PI / SOCIAL_APPROACH_MS as f32)
        } else {
            0.0
        };
        let social_beat = if visiting_action && social_time >= SOCIAL_APPROACH_MS {
            sinf((social_time - SOCIAL_APPROACH_MS) as f32 * 0.012)
                * if selected != self.room_cat { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        if asleep != self.was_asleep {
            self.was_asleep = asleep;
            self.walk_target = lround(self.cat_x);
            self.last_walk = now;
            self.sleep_started = now;
        }
        if laser_visible {
            self.update_laser(now, asleep);
        }
        let annoyed = self.needs_break(selected, now) && !asleep;
        if asleep {
            self.laser_pounce_mut().duration = 0;
        }
        let mut room_pounce = PounceFrame {
            travel: 0.0,
            lift: 0.0,
            reach: 0.0,
        };
        let mut pounce_direction = self.walk_direction;
        if self.laser_pounce().active() {
            let lp = *self.laser_pounce();
            let progress = 1.0f32.min(now.wrapping_sub(lp.start) as f32 / lp.duration as f32);
            room_pounce = pounce_frame(progress);
            pounce_direction = if lp.to < lp.from { -1 } else { 1 };
            self.cat_x = lp.from + (lp.to - lp.from) * room_pounce.travel;
            if progress >= 1.0 {
                self.laser_pounce_mut().duration = 0;
                if !annoyed {
                    self.pet.toy_play(); // every pounce is play, with the laser or the feather
                    self.laser_play_credited = true;
                    self.fulfill_wish(Wish::Play);
                    self.fulfill_wish(if self.tool == Tool::Feather {
                        Wish::Feather
                    } else {
                        Wish::Laser
                    });
                }
                self.laser_landed_at = now;
                self.walk_start = self.cat_x;
                self.walk_target = lround(self.cat_x);
            }
        }
        let settle_step = elapsed as f32 / if asleep { 2600.0 } else { 2200.0 };
        self.settle = constrain(
            self.settle + if asleep { settle_step } else { -settle_step },
            0.0,
            1.0,
        );
        if asleep {
            self.sleep_roll = sleeping_roll(now.wrapping_sub(self.sleep_started));
        }
        let anim_kind = self.animation().kind;
        if asleep
            || self.settle > 0.0
            || anim_kind != Reaction::None
            || self.touching
            || laser_visible
            || self.laser_pounce().active()
            || active_ball_play
            || visiting_action
        {
            self.last_walk = now;
        } else if fabsf(self.cat_x - self.walk_target as f32) < 0.5
            && now.wrapping_sub(self.last_walk) >= 7000
        {
            let stops = [
                if self.visiting && selected != self.room_cat {
                    138
                } else {
                    64
                },
                if self.visiting {
                    if selected != self.room_cat { 158 } else { 80 }
                } else {
                    CAT_X
                },
                if self.visiting && selected == self.room_cat {
                    96
                } else {
                    174
                },
                self.perch_x(),
            ];
            let count = if self.pet.decor_placed(self.room_cat, Decor::Perch)
                && !self.other_perch_goal
                && self.other_perch_height < 5.0
            {
                4
            } else {
                3
            };
            self.walk_start = self.cat_x;
            let wish = self.wishes[sel];
            let wants_ball = wish == Wish::Play || wish == Wish::Ball;
            self.perch_goal = false;
            if has_post
                && !annoyed
                && now.wrapping_sub(self.next_scratch_at[sel]) as i32 >= 0
                && (!self.visiting || fabsf(self.other_x - post_stop as f32) > 20.0)
            {
                self.walk_target = post_stop;
                self.last_walk = now;
                self.next_scratch_at[sel] = now.wrapping_add(random_range(25000, 42000) as u32);
            } else if !annoyed
                && ball.placed
                && fabsf(ball.speed) < 12.0
                && fabsf(ball.x - self.cat_x) > 22.0
                && (wants_ball || random(3) == 0)
            {
                self.walk_target = constrain(
                    lround(ball.x + if ball.x > self.cat_x { -12.0 } else { 12.0 }),
                    38,
                    W - 38,
                );
            } else {
                let mut stop;
                loop {
                    stop = random(count);
                    if fabsf(self.cat_x - stops[stop as usize] as f32) >= 1.0 {
                        break;
                    }
                }
                self.walk_target = stops[stop as usize];
                self.perch_goal = stop == 3;
            }
        }
        let walking = !asleep
            && !annoyed
            && !visiting_action
            && !active_ball_play
            && !self.laser_pounce().active()
            && self.settle == 0.0
            && anim_kind == Reaction::None
            && (!self.touching || laser_visible)
            && fabsf(self.cat_x - self.walk_target as f32) >= 0.5;
        let walk_step = elapsed as f32 / 450.0;
        self.walk_blend = constrain(
            self.walk_blend + if walking { walk_step } else { -walk_step },
            0.0,
            1.0,
        );
        if meal {
            let stop = anim.bowl_x - meal_direction * lround(32.0 * cat_scale(self.pet.stage()));
            let progress = if meal_approach {
                meal_age as f32 / anim.approach as f32
            } else {
                1.0
            };
            self.cat_x = anim.meal_from + (stop as f32 - anim.meal_from) * ease(progress);
            self.walk_target = lround(self.cat_x);
            self.walk_direction = meal_direction;
            self.walk_phase = fabsf(self.cat_x - anim.meal_from) * 0.31;
            self.walk_blend = if meal_approach {
                1.0f32.min(progress.min(1.0 - progress) * 6.0)
            } else {
                0.0
            };
        } else if walking {
            self.walk_direction = if self.walk_target as f32 > self.cat_x {
                1
            } else {
                -1
            };
            let remaining = fabsf(self.cat_x - self.walk_target as f32);
            let distance = fabsf((self.walk_target as f32) - self.walk_start);
            let traveled = fabsf(self.cat_x - self.walk_start);
            let chasing = laser_visible && self.laser_mood == LaserMood::Stalk;
            let speed = constrain(
                sqrtf(
                    (if chasing {
                        remaining
                    } else {
                        traveled.min(remaining)
                    }) / 12.0,
                ),
                0.16,
                1.0,
            );
            let stride_step = elapsed as f32 * if chasing { 0.031 } else { 0.036 } * speed;
            let step = if remaining - stride_step < 0.5 {
                remaining
            } else {
                stride_step
            };
            self.cat_x += self.walk_direction as f32 * step;
            if chasing {
                self.walk_phase = fmodf(self.walk_phase + step * 0.30, 2.0 * PI);
            } else {
                self.walk_phase =
                    2.0 * PI * 1.0f32.max(roundf(distance / 21.0)) * (traveled + step)
                        / 1.0f32.max(distance);
            }
            self.last_walk = now;
        }
        let cat_x = lround(self.cat_x);
        let perch_target = if self.perch_goal {
            PERCH_HEIGHT as f32
                * ease(constrain(
                    1.0 - fabsf(self.cat_x - self.perch_x() as f32) / 32.0,
                    0.0,
                    1.0,
                ))
        } else {
            0.0
        };
        let height_step = elapsed as f32 * 0.075;
        self.perch_height += constrain(perch_target - self.perch_height, -height_step, height_step);
        let cat_floor = ROOM_FLOOR_Y - lround(self.perch_height);
        let scratching = has_post
            && !walking
            && !asleep
            && self.settle == 0.0
            && !visiting_action
            && !active_ball_play
            && !self.touching
            && !self.laser_pounce().active()
            && anim_kind == Reaction::None
            && self.perch_height < 2.0
            && self.walk_target == post_stop
            && cat_x == post_stop
            && now.wrapping_sub(self.last_walk) < POST_SCRATCH_MS;
        let scratch_pose = |cat: &mut CatPose, age: u32| {
            cat.look = (-3 * post_side) as i8;
            cat.scratch =
                ease(1.0f32.min(age.min(POST_SCRATCH_MS.wrapping_sub(age)) as f32 / 450.0));
            cat.scratch_phase = age as f32 * 0.013;
            cat.scratch_target = (-post_side * (POST_STANDOFF - 5)) as f32 / cat.scale;
        };
        if self.perch_height >= (PERCH_HEIGHT - 2) as f32 {
            self.fulfill_wish(Wish::Perch);
        }
        let shade_step = elapsed as f32 / 630.0;
        self.shade_position += constrain(
            (self.room_shade[room] as u8) as f32 - self.shade_position,
            -shade_step,
            shade_step,
        );
        let light_delta = elapsed as f32 / 4500.0;
        self.darkness += constrain(
            daylight_darkness(asleep) - self.darkness,
            -light_delta,
            light_delta,
        );
        let cat_dark = self.room_darkness(self.darkness, self.shade_position) * CAT_NIGHT_SHADE;

        let mut frame = RoomFrame {
            now,
            t: 0.0,
            asleep: false,
            bowl: false,
            purr: false,
            other_heart: false,
            other_bowl: false,
            social_mark: false,
            bowl_level: 0,
            head_top: 0,
            cat_floor: 0,
            other_floor: 0,
            cat: CatDraw::default(),
            other: CatDraw::default(),
            bubble: Reaction::None,
        };
        let mut pose = CatPose {
            dark: cat_dark,
            scale: cat_scale(self.pet.stage())
                * (1.0 - 0.23 * self.perch_height / PERCH_HEIGHT as f32),
            ..CatPose::default()
        };
        dress_cat(&mut pose, &self.pet, selected);
        let mood = self.pet.mood();
        pose.breathe = ((sinf(now as f32 * 0.004) + 1.0) * if asleep { 1.5 } else { 1.0 }) as u8;
        pose.tail = sinf(now as f32 * 0.0025);

        // Idle life: blinking and looking around
        if now >= self.next_blink {
            self.blink_until = now + 140;
            self.next_blink = now + random_range(2500, 6500) as u32;
        }
        if now >= self.next_look {
            self.look = random_range(-3, 4) as i8;
            self.next_look = now + random_range(3000, 9000) as u32;
        }
        pose.look = self.look;
        if laser_visible && self.laser_mood != LaserMood::Ignore {
            pose.look = if self.laser_x < cat_x { -3 } else { 3 };
        }

        match mood {
            crate::pet::Mood::Happy => {
                pose.mouth = art::Mouth::Smile;
                pose.blush = true;
            }
            crate::pet::Mood::Ok => pose.mouth = art::Mouth::Smile,
            crate::pet::Mood::Sad => {
                pose.eyes = art::Eyes::Sad;
                pose.mouth = art::Mouth::Frown;
            }
            crate::pet::Mood::Sick => {
                pose.eyes = art::Eyes::Sad;
                pose.mouth = art::Mouth::Neutral;
            }
            crate::pet::Mood::Sleeping => {}
        }
        if !asleep && self.sulking() {
            pose.eyes = art::Eyes::Sad;
            pose.mouth = art::Mouth::Frown;
            pose.blush = false;
        } else if !asleep && self.proud_until != 0 {
            pose.eyes = art::Eyes::Happy;
            pose.mouth = art::Mouth::Smile;
            pose.blush = true;
        }
        if now < self.blink_until && pose.eyes != art::Eyes::Happy {
            pose.eyes = art::Eyes::Closed;
        }
        if (asleep && self.settle > 0.18 && self.settle < 0.48)
            || (!asleep && self.settle > 0.34 && self.settle < 0.58)
        {
            pose.mouth = art::Mouth::Open;
        }
        if annoyed {
            pose.eyes = art::Eyes::Sad;
            pose.mouth = art::Mouth::Frown;
            pose.tail = sinf(now as f32 * 0.027);
            pose.look = 0;
        }
        if active_ball_play {
            pose.look = if ball.x < cat_x as f32 { -3 } else { 3 };
            pose.mouth = art::Mouth::Smile;
        }
        if visiting_action {
            pose.look = (3 * self.social_direction) as i8;
            let play = self.social == Social::Play;
            pose.eyes = if play {
                art::Eyes::Happy
            } else {
                art::Eyes::Sad
            };
            pose.mouth = if play {
                art::Mouth::Smile
            } else {
                art::Mouth::Open
            };
            pose.tail = sinf(now as f32 * if play { 0.008 } else { 0.029 });
        }

        let head_top = cat_floor - (100.0 * pose.scale) as i32;

        match anim_kind {
            Reaction::Eat => {
                if !asleep {
                    let chew_age = if meal_approach {
                        0
                    } else {
                        meal_age.wrapping_sub(anim.approach)
                    };
                    let chew = chew_age as f32 / anim_length(Reaction::Eat) as f32;
                    frame.bowl = true;
                    frame.bowl_level = 0.max(3 - (chew * 4.0) as i32);
                    pose.look = (3 * meal_direction) as i8;
                    if !meal_approach {
                        let lean = 1.0f32.min(chew.min(1.0 - chew) * 9.0);
                        let nibble = (1.0 + cosf(chew_age as f32 * 0.024)) * 0.5;
                        pose.eating = meal_direction as f32 * lean * (0.86 + 0.14 * nibble);
                        pose.eyes = art::Eyes::Happy;
                        pose.mouth = if nibble > 0.55 {
                            art::Mouth::Open
                        } else {
                            art::Mouth::Neutral
                        };
                    }
                }
            }
            Reaction::Purr => {
                if !asleep {
                    pose.eyes = art::Eyes::Happy;
                    pose.blush = true;
                }
                frame.purr = true;
            }
            Reaction::NotHungry => {
                pose.look = if !(now / 150).is_multiple_of(2) {
                    -3
                } else {
                    3
                }; // shakes head
                pose.mouth = art::Mouth::Neutral;
            }
            _ => {}
        }

        if self.visiting {
            let other = self.other_cat;
            let oi = other as usize;
            let other_asleep = self.pet.sleeping_cat(other);
            if other_asleep != self.other_was_asleep {
                self.other_was_asleep = other_asleep;
                if other_asleep {
                    self.other_sleep_started = now;
                }
            }
            let sleep_step = elapsed as f32 / if other_asleep { 2600.0 } else { 2200.0 };
            self.other_settle = constrain(
                self.other_settle
                    + if other_asleep {
                        sleep_step
                    } else {
                        -sleep_step
                    },
                0.0,
                1.0,
            );
            if !visiting_action && (other_asleep || (ball_playing && ball.player == other)) {
                self.other_walk_at = now;
                self.other_walk_from = self.other_x;
                self.other_walk_to = self.other_x;
            } else if !visiting_action && now.wrapping_sub(self.other_walk_at) >= 10500 {
                self.other_walk_at = now;
                self.other_walk_from = self.other_x;
                let perch_free = self.pet.decor_placed(self.room_cat, Decor::Perch)
                    && !self.perch_goal
                    && self.perch_height < 5.0;
                self.other_perch_goal = perch_free && !self.other_perch_goal && random(3) == 0;
                self.other_walk_to = if self.other_perch_goal {
                    self.perch_x() as f32
                } else if other == self.room_cat {
                    if self.other_x < 78.0 { 90.0 } else { 60.0 }
                } else if self.other_x < 163.0 {
                    183.0
                } else {
                    143.0
                };
                if has_post
                    && !self.needs_break(other, now)
                    && now.wrapping_sub(self.next_scratch_at[oi]) as i32 >= 0
                    && fabsf(self.cat_x - post_stop as f32) > 20.0
                    && self.walk_target != post_stop
                {
                    self.other_perch_goal = false;
                    self.other_walk_to = post_stop as f32;
                    self.next_scratch_at[oi] = now.wrapping_add(random_range(25000, 42000) as u32);
                }
            }
            let progress = 1.0f32.min(now.wrapping_sub(self.other_walk_at) as f32 / 1450.0);
            if !visiting_action {
                self.other_x = self.other_walk_from
                    + (self.other_walk_to - self.other_walk_from) * ease(progress);
            }
            let visitor_pounce = self.laser_pounces[oi];
            let mut visitor_leap = PounceFrame {
                travel: 0.0,
                lift: 0.0,
                reach: 0.0,
            };
            if visitor_pounce.active() {
                let age = 1.0f32.min(
                    now.wrapping_sub(visitor_pounce.start) as f32 / visitor_pounce.duration as f32,
                );
                visitor_leap = pounce_frame(age);
                self.other_x = visitor_pounce.from
                    + (visitor_pounce.to - visitor_pounce.from) * visitor_leap.travel;
                if age >= 1.0 {
                    self.laser_pounces[oi].duration = 0;
                    self.other_walk_from = self.other_x;
                    self.other_walk_to = self.other_x;
                    self.other_walk_at = now;
                }
            }
            let visitor_active = self.laser_pounces[oi].active();
            let other_walk = if visiting_action {
                social_approach
            } else if self.other_walk_from == self.other_walk_to {
                0.0
            } else {
                sinf(progress * PI)
            };
            let other_height = if self.other_perch_goal {
                PERCH_HEIGHT as f32
                    * ease(constrain(
                        1.0 - fabsf(self.other_x - self.perch_x() as f32) / 32.0,
                        0.0,
                        1.0,
                    ))
            } else {
                0.0
            };
            self.other_perch_height += constrain(
                other_height - self.other_perch_height,
                -height_step,
                height_step,
            );
            let mut companion = CatPose {
                dark: cat_dark,
                scale: cat_scale(self.pet.stage_of(other))
                    * (1.0 - 0.25 * self.other_perch_height / PERCH_HEIGHT as f32),
                ..CatPose::default()
            };
            dress_cat(&mut companion, &self.pet, other);
            companion.tail = sinf(now as f32 * 0.002 + 2.0);
            companion.breathe = (sinf(now as f32 * 0.003 + 2.0) + 1.0) as u8;
            companion.look = if (cat_x as f32) < self.other_x { -2 } else { 2 };
            if now % 5100 < 150 {
                companion.eyes = art::Eyes::Closed;
            }
            if visiting_action {
                companion.eyes = pose.eyes;
                companion.mouth = pose.mouth;
                companion.look = -pose.look;
            }
            if !other_asleep && self.sulking() {
                companion.eyes = art::Eyes::Sad;
                companion.mouth = art::Mouth::Frown;
            }
            {
                let other_anim = &mut self.reactions[oi];
                if other_anim.kind != Reaction::None
                    && now.wrapping_sub(other_anim.at) >= other_anim.duration
                {
                    other_anim.kind = Reaction::None;
                }
            }
            let other_anim = self.reactions[oi];
            let other_age = now.wrapping_sub(self.other_walk_at);
            let other_scratching = has_post
                && !other_asleep
                && self.other_settle == 0.0
                && !visiting_action
                && !ball_playing
                && !visitor_active
                && other_anim.kind == Reaction::None
                && self.other_perch_height < 2.0
                && self.other_walk_to == post_stop as f32
                && progress >= 1.0
                && other_age < 1450 + POST_SCRATCH_MS;
            if !has_post || self.other_walk_to != post_stop as f32 || other_asleep {
                self.post_requested[oi] = false;
            }
            if other_scratching {
                scratch_pose(&mut companion, other_age.wrapping_sub(1450));
                let requested = self.post_requested[oi];
                self.post_requested[oi] = false;
                if requested {
                    self.grant(other, Wish::Play);
                }
            }
            if other_anim.kind == Reaction::Purr && !other_asleep {
                companion.eyes = art::Eyes::Happy;
                companion.blush = true;
                frame.other_heart = true;
            } else if other_anim.kind == Reaction::Eat {
                companion.mouth = if !(now / 170).is_multiple_of(2) {
                    art::Mouth::Open
                } else {
                    art::Mouth::Smile
                };
                frame.other_bowl = true;
            }
            let other_jump = lround(visitor_leap.lift * visitor_pounce.lift)
                + if visiting_action {
                    lround(
                        0.0f32.max(-social_beat)
                            * if self.social == Social::Play {
                                11.0
                            } else {
                                5.0
                            },
                    )
                } else {
                    0
                };
            frame.other = CatDraw {
                x: lround(self.other_x),
                y: ROOM_FLOOR_Y - lround(self.other_perch_height) - other_jump,
                pose: companion,
                settle: ease(self.other_settle),
                roll: sleeping_roll(now.wrapping_sub(self.other_sleep_started)),
                walk: other_walk,
                direction: if other_scratching {
                    -post_side
                } else if visiting_action {
                    -self.social_direction
                } else if visitor_active {
                    if visitor_pounce.to < visitor_pounce.from {
                        -1
                    } else {
                        1
                    }
                } else if self.other_walk_to < self.other_walk_from {
                    -1
                } else {
                    1
                },
                phase: if visiting_action {
                    social_time as f32 * 0.009
                } else {
                    progress * 4.0 * PI
                },
                reach: if visiting_action {
                    0.0f32.max(-social_beat) * 0.55
                } else {
                    visitor_leap.reach
                },
                reaches_up: !visiting_action && visitor_pounce.reaches_up,
            };
            frame.other_floor = ROOM_FLOOR_Y - lround(self.other_perch_height);
        }

        let social_jump = if visiting_action {
            lround(
                0.0f32.max(social_beat)
                    * if self.social == Social::Play {
                        11.0
                    } else {
                        5.0
                    },
            )
        } else {
            0
        };
        if !has_post || self.walk_target != post_stop || asleep {
            self.post_requested[sel] = false;
        }
        if scratching {
            scratch_pose(&mut pose, now.wrapping_sub(self.last_walk));
            if self.post_requested[sel] {
                self.post_requested[sel] = false;
                self.fulfill_wish(Wish::Play);
            }
        }
        let lp = *self.laser_pounce();
        frame.cat = CatDraw {
            x: cat_x,
            y: cat_floor - social_jump - lround(room_pounce.lift * lp.lift),
            pose,
            settle: ease(self.settle),
            roll: self.sleep_roll,
            walk: if meal {
                1.0
            } else if visiting_action {
                social_approach
            } else {
                ease(self.walk_blend) * (1.0 - self.settle)
            },
            direction: if scratching {
                -post_side
            } else if visiting_action {
                self.social_direction
            } else if lp.active() {
                pounce_direction
            } else {
                self.walk_direction
            },
            phase: if visiting_action {
                social_time as f32 * 0.009
            } else {
                self.walk_phase
            },
            reach: if visiting_action {
                0.0f32.max(social_beat) * 0.55
            } else {
                room_pounce.reach
            },
            reaches_up: !visiting_action && lp.reaches_up,
        };
        frame.cat_floor = cat_floor;
        frame.head_top = head_top;
        frame.t = t;
        frame.asleep = asleep;
        frame.social_mark =
            visiting_action && social_time >= SOCIAL_APPROACH_MS && fabsf(social_beat) > 0.75;

        // Speech bubble for reactions and for needs while idle
        let kind = self.animation().kind;
        if matches!(kind, Reaction::NotHungry | Reaction::WokeUp) {
            frame.bubble = kind;
        } else if kind == Reaction::None
            && !asleep
            && !visiting_action
            && !(now / 4000).is_multiple_of(2)
        {
            let st = self.pet.stats();
            if st.food < 250 {
                frame.bubble = Reaction::Eat;
            } else if st.energy < 200 {
                frame.bubble = Reaction::FellAsleep;
            } else if st.fun < 250 {
                frame.bubble = Reaction::Play;
            }
        }

        self.layout_room_names(cat_x);
        self.update_moments(
            now,
            asleep || busy || visiting_action || walking || self.settle > 0.0,
        );
        self.update_status(now);
        self.place_bubble(now, cat_x, head_top);
        self.present(STAGE_Y, STAGE_H, |ui, g| ui.draw_room_frame(g, &frame));
        if self.mode != Mode::Play {
            return;
        }
        if self.idle_clock_at != 0 {
            self.draw_idle_clock(now);
        } else {
            self.draw_deck();
            self.draw_room_nav();
        }
    }

    /// Small surprises around the shelf, a few times a day at most.
    fn update_moments(&mut self, now: u32, busy: bool) {
        if busy || now.wrapping_sub(self.next_moment) < MOMENT_MS {
            return;
        }
        self.next_moment = now;
        if self.idle_clock_at != 0 || !self.pet.shelf_in(self.room_cat) {
            return;
        }
        match random(16) {
            0 if self.pet.knock() => {
                self.leap = scenes::Leap { kind: 3, at: now };
                self.fall_at = now;
                self.toast(text!(40, "Oops. Tap to put it back"), false);
            }
            1 | 2 if self.darkness < 0.5 && self.shade_position < 0.5 => {
                if let Some(find) = self.pet.visitor() {
                    self.visitor_at = now.max(1);
                    self.visitor_find = find;
                    self.toast(
                        text!(
                            40,
                            "The {} brought a visitor",
                            NATURE[(find - crate::life::OUTSIDE.start) as usize]
                        ),
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    /// Where the find that fell off the shelf lies.
    pub(super) fn fallen_find(&self) -> Option<(u8, i32, i32)> {
        let place = self.pet.life().fallen.checked_sub(1)? as usize;
        if !self.pet.shelf_in(self.room_cat) {
            return None;
        }
        Some((
            self.pet.shelf_find(place)?,
            finds::place_x(self.shelf_x(), place) - 12,
            ROOM_FLOOR_Y + 9,
        ))
    }

    fn draw_window_life(&self, g: &mut Gfx, wx: i32, wy: i32) {
        let now = self.room_frame;
        if self.shelf_shows(crate::life::GLOBE) {
            g.fill_ellipse(wx + 29, wy + 50, 40, 10, pal::WHITE);
            for i in 0..22 {
                let fall = (now as i32 / (70 - i % 3 * 14) + i * 19) % 52;
                if g.misses(wy + fall, wy + fall + 1) {
                    continue;
                }
                let drift = lround(sinf(now as f32 * 0.002 + i as f32) * 2.0);
                g.fill_rect(wx + (i * 23) % 58 + drift, wy + fall, 2, 2, pal::WHITE);
            }
        }
        let age = now.wrapping_sub(self.visitor_at);
        if self.visitor_at == 0 || age >= VISITOR_MS {
            return;
        }
        // Peeks up from the sill and leaves again.
        let up = ease((age.min(VISITOR_MS - age) as f32 / 700.0).min(1.0));
        let x = wx + 40;
        let y = wy + 40 + lround((1.0 - up) * 30.0);
        if self.visitor_find.is_multiple_of(2) {
            let (red, dark) = (rgb(190, 104, 58), rgb(140, 70, 40));
            g.fill_ellipse(x + 10, y - 5, 6, 13, dark);
            g.fill_circle(x + 9, y - 17, 5, dark);
            g.fill_ellipse(x, y + 4, 8, 11, red);
            g.fill_circle(x - 2, y - 9, 6, red);
            g.fill_triangle(x - 5, y - 13, x - 1, y - 14, x - 4, y - 19, red);
            g.fill_circle(x - 4, y - 10, 1, pal::INK);
            g.fill_ellipse(x - 1, y + 5, 4, 7, rgb(248, 214, 176));
        } else {
            let bob = if (now / 600).is_multiple_of(3) { 2 } else { 0 };
            g.fill_triangle(x + 5, y, x + 16, y - 4, x + 14, y + 4, rgb(52, 92, 158));
            g.fill_ellipse(x, y, 9, 8, rgb(84, 142, 214));
            g.fill_ellipse(x - 2, y + 3, 6, 5, rgb(248, 196, 140));
            g.fill_circle(x - 6, y - 8 + bob, 6, rgb(84, 142, 214));
            g.fill_triangle(
                x - 11,
                y - 9 + bob,
                x - 11,
                y - 5 + bob,
                x - 16,
                y - 7 + bob,
                rgb(240, 160, 60),
            );
            g.fill_circle(x - 8, y - 9 + bob, 1, pal::INK);
        }
    }

    /// Draws one room frame from what render_stage worked out; runs once per strip, so reads only.
    fn draw_room_frame(&self, g: &mut Gfx, f: &RoomFrame) {
        let now = f.now;
        let cat_x = f.cat.x;
        self.draw_room(g, self.darkness);
        if let Some((find, x, y)) = self.fallen_find() {
            let drop = (now.wrapping_sub(self.fall_at) as f32 / 1000.0 - 0.4).clamp(0.0, 0.5) * 2.0;
            let from = finds::SHELF_Y - 12;
            finds::draw_find(
                g,
                find,
                x + 12 - lround(drop * 12.0),
                from + lround((y - from) as f32 * drop * drop),
            );
        }
        if self.shows_box() && !g.misses(ROOM_FLOOR_Y - 26, ROOM_FLOOR_Y + 18) {
            finds::draw_small_box(g, BOX_X, ROOM_FLOOR_Y + 14);
            if (now / 700).is_multiple_of(2) {
                deck::sparkle(g, BOX_X - 22, ROOM_FLOOR_Y - 16, 3, deck::GOLD);
            } else {
                deck::sparkle(g, BOX_X + 20, ROOM_FLOOR_Y - 20, 3, deck::GOLD);
            }
        }
        if f.bowl {
            art::draw_bowl(g, self.animation().bowl_x, ROOM_FLOOR_Y + 2, f.bowl_level);
        }
        if f.purr {
            for i in 0..3 {
                let p = f.t * 1.4 - i as f32 * 0.2;
                if !(0.0..=1.0).contains(&p) {
                    continue;
                }
                let hx = cat_x - 20 + i * 20 + (sinf(p * 6.0 + i as f32) * 6.0) as i32;
                art::draw_heart(
                    g,
                    hx,
                    f.head_top + 10 - (p * 40.0) as i32,
                    5 + i % 2,
                    pal::RED,
                );
            }
        }
        if self.visiting {
            if f.other_heart {
                art::draw_heart(g, f.other.x + 14, f.other_floor - 57, 4, pal::PINK);
            }
            if f.other_bowl {
                art::draw_bowl(
                    g,
                    f.other.x + if f.other.x < W / 2 { -28 } else { 28 },
                    f.other_floor,
                    2,
                );
            }
            f.other.draw(g);
        }
        self.draw_leap(g, &f.cat, now);
        self.draw_room_ball(g, now, cat_x, f.cat_floor, &f.cat.pose);
        self.draw_room_names(g);
        if f.social_mark {
            let center = lround((self.cat_x + self.other_x) * 0.5);
            if self.social == Social::Play {
                art::draw_heart(g, center, ROOM_FLOOR_Y - 43, 4, pal::PINK);
            } else {
                g.draw_line(
                    center - 8,
                    ROOM_FLOOR_Y - 35,
                    center - 3,
                    ROOM_FLOOR_Y - 28,
                    pal::YELLOW,
                );
                g.draw_line(
                    center + 8,
                    ROOM_FLOOR_Y - 35,
                    center + 3,
                    ROOM_FLOOR_Y - 28,
                    pal::YELLOW,
                );
            }
        }

        if f.asleep && self.settle >= 1.0 {
            // Floating "z z Z"
            g.set_text_color(pal::WHITE);
            g.set_text_datum(Datum::MiddleCenter);
            for i in 0..3 {
                let p = fmodf(now as f32 * 0.0004 + i as f32 / 3.0, 1.0);
                g.set_font(if p > 0.6 {
                    Font::SansBold9
                } else {
                    Font::Font2
                });
                g.draw_string(
                    "z",
                    cat_x - 30 + (p * 40.0) as i32,
                    f.cat_floor - 50 - (p * 50.0) as i32,
                );
            }
        }

        if f.bubble != Reaction::None {
            let bubble_x = if cat_x > 155 {
                cat_x - 73
            } else {
                cat_x + (40.0 * f.cat.pose.scale) as i32
            };
            self.draw_bubble(g, bubble_x, 80.max(f.head_top - 8), f.bubble);
        } else {
            self.draw_wish_bubble(g);
        }
        self.paint_wish_burst(g, cat_x, f.head_top + 20, now);
        if self.laser_held {
            let (lx, ly) = (self.laser_x, self.laser_y);
            if self.tool == Tool::Feather {
                let tip = lx + lround(sinf(now as f32 * 0.024) * 4.0);
                g.draw_line(lx + 11, ly - 18, tip, ly, pal::INK);
                g.fill_ellipse(tip - 3, ly + 2, 7, 4, rgb(108, 163, 192));
                g.fill_ellipse(tip + 2, ly + 5, 6, 4, rgb(175, 99, 168));
                g.draw_line(tip - 7, ly + 4, tip + 6, ly + 2, pal::PAPER);
            } else {
                g.fill_circle(lx, ly, 4, pal::RED);
                g.fill_circle(lx, ly, 1, pal::WHITE);
            }
        }
        if self.brush_held {
            let (bx, by) = (self.brush_x, self.brush_y);
            art::wide_line(g, bx + 4, by - 4, bx + 13, by - 13, 4.0, rgb(121, 76, 51));
            g.fill_round_rect(bx - 7, by - 5, 13, 8, 3, rgb(202, 136, 83));
            let mut x = -5;
            while x <= 3 {
                g.draw_fast_vline(bx + x, by + 2, 4, pal::INK);
                x += 2;
            }
        }
        self.draw_chips(g, now);
    }

    /// Where each name tag goes; touch uses the same boxes. Once per frame, before drawing.
    fn place_name_tag(&mut self, cat: u8, x: i32, y: i32) {
        let width = self.stage.text_width(self.pet.name(cat)) + NAME_TAG_PADDING;
        let tag = &mut self.name_tags[cat as usize];
        tag.width = width;
        tag.x = constrain(x, width / 2 + 2, W - width / 2 - 2) - width / 2;
        tag.y = y - NAME_TAG_H / 2;
    }

    fn layout_room_names(&mut self, active_x: i32) {
        let selected = self.pet.selected();
        let y = ROOM_FLOOR_Y + 17;
        self.stage.font = Font::Font0;
        if !self.visiting {
            return; // the name chip is enough
        }
        let guest_x = lround(self.other_x);
        let active_left = active_x < guest_x || (active_x == guest_x && selected == 0);
        let left_cat = if active_left {
            selected
        } else {
            self.other_cat
        };
        let right_cat = if active_left {
            self.other_cat
        } else {
            selected
        };
        let half_left = (self.stage.text_width(self.pet.name(left_cat)) + NAME_TAG_PADDING + 1) / 2;
        let half_right =
            (self.stage.text_width(self.pet.name(right_cat)) + NAME_TAG_PADDING + 1) / 2;
        let separation = half_left + half_right + 7;
        let mut left = constrain(active_x.min(guest_x), half_left + 2, W - half_left - 2);
        let mut right = constrain(active_x.max(guest_x), half_right + 2, W - half_right - 2);
        if right - left < separation {
            left = constrain(
                (left + right - separation) / 2,
                half_left + 2,
                W - half_right - separation - 2,
            );
            right = left + separation;
        }
        self.place_name_tag(left_cat, left, y);
        self.place_name_tag(right_cat, right, y);
    }

    fn draw_cat_name(&self, g: &mut Gfx, cat: u8) {
        let tag = self.name_tags[cat as usize];
        let (_, top, _, rows) = g.clip_rect();
        if tag.y + NAME_TAG_H <= top || tag.y >= top + rows {
            return;
        }
        g.set_text_datum(Datum::MiddleCenter);
        g.fill_round_rect(tag.x, tag.y, tag.width, NAME_TAG_H, 3, pal::WHITE);
        g.set_text_color(if cat == self.pet.selected() {
            pal::INK
        } else {
            rgb(109, 103, 120)
        });
        g.draw_string(
            self.pet.name(cat),
            tag.x + tag.width / 2,
            tag.y + NAME_TAG_H / 2,
        );
    }

    fn draw_room_names(&self, g: &mut Gfx) {
        if self.visiting {
            g.set_font(Font::Font0);
            self.draw_cat_name(g, self.pet.selected());
            self.draw_cat_name(g, self.other_cat);
        }
    }

    pub(super) fn stop_social(&mut self, now: u32) {
        if self.social == Social::None {
            return;
        }
        self.social = Social::None;
        self.walk_start = self.cat_x;
        self.walk_target = lround(self.cat_x);
        self.last_walk = now;
        self.other_walk_at = now;
        self.other_walk_from = self.other_x;
        self.other_walk_to = self.other_x;
        self.next_social_at = now.wrapping_add(random_range(14000, 23000) as u32);
    }

    fn update_social(&mut self, now: u32, busy: bool) {
        if !self.visiting {
            return;
        }
        let selected = self.pet.selected();
        let available = !busy
            && !self.needs_break(selected, now)
            && !self.needs_break(self.other_cat, now)
            && !self.pet.sleeping()
            && !self.pet.sleeping_cat(self.other_cat)
            && self.settle == 0.0
            && self.perch_height < 2.0
            && self.other_perch_height < 2.0
            && !self.perch_goal
            && !self.other_perch_goal;
        if !available {
            self.stop_social(now);
            return;
        }
        if self.social == Social::None {
            if (now.wrapping_sub(self.next_social_at) as i32) < 0 {
                return;
            }
            self.next_social_at = now.wrapping_add(random_range(12000, 19000) as u32);
            self.social = self.pet.meet(self.other_cat, random(100) as u8);
            if self.social == Social::None {
                return;
            }
            self.social_at = now;
            self.social_from = self.cat_x;
            self.social_other_from = self.other_x;
            self.social_direction = if self.cat_x <= self.other_x { 1 } else { -1 };
        }

        let age = now.wrapping_sub(self.social_at);
        if age >= SOCIAL_SCENE_MS {
            let action = self.social;
            let before_partner = self.pet.partner(selected);
            let before_count = self.pet.count();
            self.pet.finish_visit(self.other_cat, action);
            if self.pet.count() != before_count
                || self.pet.partner(self.pet.selected()) != before_partner
            {
                let born = self.pet.count() != before_count;
                self.toast(
                    text!(
                        40,
                        "{}",
                        if born {
                            "A kitten is born!"
                        } else {
                            "They are a couple now"
                        }
                    ),
                    true,
                );
            }
            if action == Social::Play {
                self.fulfill_play_with_cat(self.other_cat);
            }
            self.stop_social(now);
            return;
        }
        let approach = ease(1.0f32.min(age as f32 / SOCIAL_APPROACH_MS as f32));
        let middle = (age.max(SOCIAL_APPROACH_MS) - SOCIAL_APPROACH_MS) as f32
            / (SOCIAL_SCENE_MS - SOCIAL_APPROACH_MS) as f32;
        let beat = sinf(middle * 5.0 * PI) * sinf(middle * PI);
        let play = self.social == Social::Play;
        let spread = if play {
            25.0 - 5.0 * beat
        } else {
            25.0 - 8.0 * beat + 14.0 * ease(middle)
        };
        let together = if play { beat * 9.0 } else { 0.0 };
        let direction = self.social_direction as f32;
        self.cat_x = self.social_from
            + (CAT_X as f32 - direction * spread + together - self.social_from) * approach;
        self.other_x = self.social_other_from
            + (CAT_X as f32 + direction * spread + together - self.social_other_from) * approach;
    }

    fn update_ball(&mut self, now: u32, elapsed: u32) {
        let room = self.room_cat as usize;
        let selected = self.pet.selected();
        let mut ball = self.balls[room];
        if !ball.placed {
            return;
        }
        if ball.play_at != 0 {
            let play_time = now.wrapping_sub(ball.play_at);
            let player_x = if ball.player == selected {
                self.cat_x
            } else {
                self.other_x
            };
            let asleep = self.pet.sleeping_cat(ball.player);
            ball.x = player_x + sinf(play_time as f32 * PI / 420.0) * 13.0;
            if play_time >= 2450 || asleep {
                ball.play_at = 0;
                ball.last_play = now;
                ball.speed = if asleep {
                    0.0
                } else if player_x < (W / 2) as f32 {
                    105.0
                } else {
                    -105.0
                };
                self.last_walk = now;
            }
            self.balls[room] = ball;
            return;
        }

        let seconds = elapsed as f32 / 1000.0;
        ball.x += ball.speed * seconds;
        if ball.x < 14.0 || ball.x > (W - 14) as f32 {
            ball.x = constrain(ball.x, 14.0, (W - 14) as f32);
            ball.speed *= -0.68;
        }
        ball.speed *= 0.0f32.max(1.0 - 0.85 * seconds);
        if fabsf(ball.speed) < 2.0 {
            ball.speed = 0.0;
        }
        let ready = ball.last_play == 0 || now.wrapping_sub(ball.last_play) >= 6500;
        let start = ready
            && self.social == Social::None
            && !self.pet.sleeping()
            && !self.laser_held
            && !self.laser_pounce().active()
            && !self.brush_held
            && self.perch_height < 2.0
            && self.settle == 0.0
            && !self.needs_break(selected, now)
            && self.animation().kind == Reaction::None
            && fabsf(ball.x - self.cat_x) < 20.0
            && fabsf(ball.speed) < 52.0;
        let mut fulfil = false;
        if start {
            ball.play_at = now;
            ball.player = selected;
            self.pet.toy_play();
            ball.speed = 0.0;
            self.walk_start = self.cat_x;
            self.walk_target = lround(self.cat_x);
            if ball.invitation_at != 0 && ball.invited_cat == ball.player {
                let recent = now.wrapping_sub(ball.invitation_at) <= 9000;
                ball.invitation_at = 0;
                fulfil = recent;
            }
        }
        self.balls[room] = ball;
        if fulfil {
            self.fulfill_wish(Wish::Ball);
            self.fulfill_wish(Wish::Play);
        }
    }

    fn draw_room_ball(
        &self,
        g: &mut Gfx,
        now: u32,
        mut cat_x: i32,
        mut cat_floor: i32,
        pose: &CatPose,
    ) {
        let ball = &self.balls[self.room_cat as usize];
        if !ball.placed {
            return;
        }
        let mut y = ROOM_FLOOR_Y - 6;
        if ball.play_at != 0 {
            let phase = now.wrapping_sub(ball.play_at) as f32 * PI / 420.0;
            let hand = if cosf(phase) < 0.0 { 1 } else { -1 };
            let effort = fabsf(cosf(phase));
            let mut paw = *pose;
            if ball.player != self.pet.selected() {
                cat_x = lround(self.other_x);
                cat_floor = ROOM_FLOOR_Y - lround(self.other_perch_height);
                paw = CatPose {
                    scale: cat_scale(self.pet.stage_of(ball.player)),
                    ..CatPose::default()
                };
                color_cat(
                    &mut paw,
                    self.pet.coat(ball.player),
                    self.pet.features(ball.player),
                );
            }
            let paw_x = cat_x + hand * (5.0 + effort * 8.0) as i32;
            y -= (fabsf(sinf(phase * 2.0)) * 4.0) as i32;
            art::wide_line(
                g,
                cat_x + hand * (7.0 * paw.scale) as i32,
                cat_floor - 11,
                paw_x,
                cat_floor - 6 - (effort * 2.0) as i32,
                4.0,
                paw.fur,
            );
            g.fill_ellipse(paw_x, cat_floor - 6 - (effort * 2.0) as i32, 4, 3, paw.fur);
        } else {
            y -= (fabsf(sinf(now as f32 * 0.013)) * 12.0f32.min(fabsf(ball.speed) * 0.12)) as i32;
        }
        g.fill_ellipse(lround(ball.x), ROOM_FLOOR_Y + 1, 7, 2, rgb(101, 78, 87));
        art::draw_ball(g, lround(ball.x), y, 6, rgb(205, 88, 120));
    }

    fn draw_bubble(&self, g: &mut Gfx, x: i32, y: i32, what: Reaction) {
        g.fill_round_rect(x, y, 40, 30, 10, pal::WHITE);
        g.fill_triangle(x + 6, y + 24, x + 16, y + 28, x - 2, y + 38, pal::WHITE);
        let cx = x + 20;
        let cy = y + 15;
        match what {
            Reaction::Eat => art::draw_fish(g, cx, cy, 12, rgb(240, 140, 60)),
            Reaction::Play => art::draw_ball(g, cx, cy, 8, pal::RED),
            Reaction::FellAsleep => art::draw_moon(g, cx, cy, 9, pal::BLUE, pal::WHITE),
            Reaction::NotHungry => {
                art::draw_fish(g, cx, cy, 12, rgb(240, 140, 60));
                art::wide_line(g, cx - 10, cy - 9, cx + 10, cy + 9, 1.5, pal::RED);
            }
            Reaction::WokeUp => {
                g.set_font(Font::SansBold12);
                g.set_text_color(pal::INK);
                g.set_text_datum(Datum::MiddleCenter);
                g.draw_string("!", cx, cy);
            }
            _ => {}
        }
    }
}
