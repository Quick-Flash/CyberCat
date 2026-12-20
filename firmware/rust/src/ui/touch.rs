//! Touch: hit testing, menus, room interactions, plus the backlight and LED.

use super::room::constrain;
use super::*;
use crate::math::hypotf;

impl Ui<'_> {
    fn hit_test(&self, x: i32, y: i32) -> Hit {
        if self.mode == Mode::AppDownload {
            return if x >= 14 && x < W - 14 && y >= BACK_ROW_Y && y < BACK_ROW_Y + SETTINGS_ROW_H {
                Hit::Back
            } else {
                Hit::None
            };
        }
        if self.mode == Mode::Options {
            if x < 14 || x >= W - 14 {
                return Hit::None;
            }
            let row = |top: i32| y >= top && y < top + SETTINGS_ROW_H;
            if row(APP_ROW_Y) {
                return Hit::AppDownload;
            }
            if self.pet.test_mode() && y < CARE_ROW_Y {
                return Hit::None;
            }
            if row(WIFI_ROW_Y) {
                return Hit::WiFi;
            }
            if row(CALIBRATE_ROW_Y) {
                return Hit::Calibrate;
            }
            if row(BACKLIGHT_ROW_Y) {
                return Hit::Backlight;
            }
            if row(CLOCK_FORMAT_ROW_Y) {
                return Hit::ClockFormat;
            }
            if row(CARE_ROW_Y) {
                return Hit::Care;
            }
            if TEST_BUILD && row(TEST_ROW_Y) {
                return Hit::Test;
            }
            if row(RESET_ROW_Y) {
                return Hit::Reset;
            }
            if row(SETTINGS_BACK_Y) {
                return Hit::Back;
            }
            return Hit::None;
        }
        if self.mode == Mode::ConfirmReset {
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if (14..112).contains(&x) {
                    return Hit::No;
                }
                if (128..226).contains(&x) {
                    return Hit::Yes;
                }
            }
            return Hit::None;
        }
        if y < HEADER_H {
            return if x >= OPTIONS_X {
                Hit::Options
            } else {
                Hit::Header
            };
        }
        if y >= BTN_Y - 4 {
            for (i, hit) in [Hit::Feed, Hit::PlayBtn, Hit::Sleep]
                .into_iter()
                .enumerate()
            {
                if x >= BTN_X[i] - 3 && x < BTN_X[i] + BTN_W + 3 {
                    return hit;
                }
            }
            return Hit::None;
        }
        if y >= STAGE_Y && y < STAGE_Y + STAGE_H {
            if y < STAGE_Y + HUD_H {
                if x >= SHOP_X {
                    return Hit::Shop;
                }
                if x >= ITEMS_X {
                    return Hit::Items;
                }
                if x >= ROOMS_W {
                    return Hit::Stats;
                }
                return Hit::Rooms;
            }
            let row = y - STAGE_Y;
            if (x - self.wall_light_x()).abs() <= 19 && (row - WALL_LIGHT_Y).abs() <= 18 {
                return Hit::Light;
            }
            let wx = self.window_x();
            if x >= wx - 3 && x <= wx + WINDOW_W + 3 && row >= WINDOW_Y - 2 && row <= WINDOW_Y + 28
            {
                return Hit::Shade;
            }
            let hits_name = |cat: u8| {
                let tag = &self.name_tags[cat as usize];
                x >= tag.x
                    && x < tag.x + tag.width
                    && row >= tag.y - 2
                    && row < tag.y + NAME_TAG_H + 2
            };
            if hits_name(self.pet.selected()) {
                return Hit::Cat;
            }
            if self.visiting && hits_name(self.other_cat) {
                return Hit::OtherCat;
            }
            if self.pet.decor_placed(self.room_cat, Decor::Post)
                && (x - self.decor_x(Decor::Post)).abs() < 16
                && y >= STAGE_Y + ROOM_FLOOR_Y - 43
                && y < STAGE_Y + ROOM_FLOOR_Y - 8
            {
                return Hit::Post;
            }
            let active_distance = fabsf(x as f32 - self.cat_x);
            let other_distance = fabsf(x as f32 - self.other_x);
            let active_floor = STAGE_Y + ROOM_FLOOR_Y - lround(self.perch_height);
            let other_floor = STAGE_Y + ROOM_FLOOR_Y - lround(self.other_perch_height);
            let active_scale = cat_scale(self.pet.stage())
                * (1.0 - 0.23 * self.perch_height / PERCH_HEIGHT as f32);
            let other = self.other_cat;
            let other_scale = cat_scale(self.pet.stage_of(other))
                * (1.0 - 0.25 * self.other_perch_height / PERCH_HEIGHT as f32);
            let yf = y as f32;
            let active_hit = active_distance < 56.0 * active_scale
                && yf >= active_floor as f32 - (98.0 - 48.0 * self.settle) * active_scale
                && y <= active_floor + 8;
            let guest_hit = self.visiting
                && ((other_distance < 56.0 * other_scale
                    && yf
                        >= other_floor as f32
                            - (if self.pet.sleeping_cat(other) {
                                50.0
                            } else {
                                98.0
                            }) * other_scale
                    && y <= other_floor + 8)
                    || (other_distance < 32.0 && y >= STAGE_Y + ROOM_FLOOR_Y));
            if guest_hit && (!active_hit || other_distance < active_distance) {
                return Hit::OtherCat;
            }
            if active_hit {
                return Hit::Cat;
            }
            if self.pet.decor_placed(self.room_cat, Decor::Perch)
                && (x - self.perch_x()).abs() < 33
                && y >= STAGE_Y + 35
                && y <= STAGE_Y + ROOM_FLOOR_Y - PERCH_HEIGHT + 7
            {
                return Hit::Perch;
            }
        }
        Hit::None
    }

    pub(super) fn resident_kitten(&self, room: u8) -> i32 {
        for cat in 0..self.pet.count() {
            if cat != room && self.pet.home_room(cat) == room {
                return cat as i32;
            }
        }
        -1
    }

    pub(super) fn enter_room(&mut self, cat: u8, mut guest: i32) {
        self.balls[self.room_cat as usize].play_at = 0;
        self.post_requested = [false; N];
        self.pet.select(cat);
        self.family_room = guest < 0;
        self.room_cat = if self.family_room {
            self.pet.home_room(cat)
        } else {
            cat
        };
        self.shade_position = (self.room_shade[self.room_cat as usize] as u8) as f32;
        if self.family_room {
            guest = if cat == self.room_cat {
                self.resident_kitten(self.room_cat)
            } else {
                self.room_cat as i32
            };
        }
        self.visiting = guest >= 0;
        self.other_cat = if self.visiting { guest as u8 } else { cat };
        self.next_scratch_at[cat as usize] = millis().wrapping_add(12000);
        if self.visiting {
            self.next_scratch_at[self.other_cat as usize] = millis().wrapping_add(18000);
        }
        self.social = Social::None;
        self.next_social_at = millis().wrapping_add(random_range(8000, 13000) as u32);
        self.cat_x = if !self.visiting {
            CAT_X as f32
        } else if cat == self.room_cat {
            65.0
        } else {
            171.0
        };
        self.other_x = if cat == self.room_cat { 171.0 } else { 65.0 };
        self.other_walk_from = self.other_x;
        self.other_walk_to = self.other_x;
        self.perch_height = 0.0;
        self.other_perch_height = 0.0;
        self.perch_goal = false;
        self.other_perch_goal = false;
        self.laser_pounce_mut().duration = 0;
        self.laser_pounces[self.other_cat as usize].duration = 0;
        self.laser_held = false;
        self.brush_held = false;
        self.wish_done_at = 0;
        self.walk_blend = 0.0;
        self.walk_start = self.cat_x;
        self.walk_target = lround(self.cat_x);
        self.settle = if self.pet.sleeping() { 1.0 } else { 0.0 };
        self.was_asleep = self.pet.sleeping();
        self.other_was_asleep = self.visiting && self.pet.sleeping_cat(self.other_cat);
        self.other_settle = if self.other_was_asleep { 1.0 } else { 0.0 };
        self.sleep_roll = 0.0;
        let now = millis();
        self.other_walk_at = now;
        self.other_sleep_started = now;
        self.sleep_started = now;
        self.last_walk = now;
        if !self.family_room {
            let g = guest as usize;
            if self.visit_target[cat as usize] as i32 == guest {
                self.fulfill_wish(Wish::Visit);
            }
            if self.wishes[g] == Wish::Visit && self.visit_target[g] == cat {
                self.wishes[g] = Wish::None;
                self.wish_at[g] = millis();
                self.pet.fulfill_wish(guest as u8);
            }
        }
    }

    fn select_companion(&mut self) {
        let now = millis();
        self.wish_done_at = 0;
        core::mem::swap(&mut self.cat_x, &mut self.other_x);
        core::mem::swap(&mut self.perch_height, &mut self.other_perch_height);
        core::mem::swap(&mut self.perch_goal, &mut self.other_perch_goal);
        core::mem::swap(&mut self.settle, &mut self.other_settle);
        core::mem::swap(&mut self.sleep_started, &mut self.other_sleep_started);
        core::mem::swap(&mut self.was_asleep, &mut self.other_was_asleep);
        core::mem::swap(&mut self.social_from, &mut self.social_other_from);
        self.social_direction = -self.social_direction;
        let next_walk = lround(self.other_walk_to);
        let next_blend = if self.other_walk_from == self.other_walk_to {
            0.0
        } else {
            sinf(1.0f32.min(now.wrapping_sub(self.other_walk_at) as f32 / 1450.0) * PI)
        };
        self.other_walk_from = self.other_x;
        self.other_walk_to = if self.other_perch_goal {
            self.perch_x() as f32
        } else {
            self.walk_target as f32
        };
        let previous = self.pet.selected();
        self.pet.select(self.other_cat);
        self.other_cat = previous;
        self.walk_start = self.cat_x;
        self.walk_target = if self.perch_goal {
            self.perch_x()
        } else {
            next_walk
        };
        self.walk_blend = next_blend;
        self.sleep_roll = sleeping_roll(now.wrapping_sub(self.sleep_started));
        self.other_walk_at = now;
        self.last_walk = now;
    }

    fn aim_laser(&mut self, x: i32, y: i32) {
        let now = millis();
        self.laser_x = constrain(x, 4, W - 5);
        self.laser_y = constrain(y - STAGE_Y, HUD_H + 4, STAGE_H - 5);
        if !self.laser_held {
            self.laser_held = true;
            self.laser_play_credited = false;
            self.laser_held_at = now;
            self.laser_sample_at = now;
            self.laser_sample_x = self.laser_x;
            self.laser_sample_y = self.laser_y;
            self.laser_speed = 0.0;
            self.laser_agitation = 0.0;
            self.laser_motion_direction = 0;
            self.laser_mood = LaserMood::Watch;
        }
    }

    pub(super) fn update_laser(&mut self, now: u32, asleep: bool) {
        if asleep
            || self.sulking()
            || self.needs_break(self.pet.selected(), now)
            || self.laser_mood == LaserMood::Ignore
            || self.laser_mood == LaserMood::Annoyed
        {
            return;
        }
        let sample_ms = now.wrapping_sub(self.laser_sample_at);
        if sample_ms >= 65 {
            let dx = self.laser_x - self.laser_sample_x;
            let dy = self.laser_y - self.laser_sample_y;
            let speed = hypotf(dx as f32, dy as f32) * 1000.0 / sample_ms as f32;
            self.laser_speed += (speed - self.laser_speed) * 0.45;
            let direction = if dx.abs() >= 8 {
                if dx > 0 { 1 } else { -1 }
            } else {
                0
            };
            let feint =
                direction != 0 && self.laser_motion_direction == -direction && speed > 125.0;
            if direction != 0 {
                self.laser_motion_direction = direction;
            }
            // Only teasing close to the cat bothers it; far away it just ignores the toy.
            let close = fabsf(self.laser_x as f32 - self.cat_x) < TOY_BOTHER_DISTANCE as f32;
            if close && (speed > 235.0 || feint) {
                self.laser_agitation += (if feint { 1.7 } else { 1.0 })
                    * if self.tool == Tool::Feather {
                        0.52
                    } else {
                        1.0
                    };
            } else {
                self.laser_agitation = 0.0f32.max(self.laser_agitation - 0.35);
            }
            self.laser_sample_x = self.laser_x;
            self.laser_sample_y = self.laser_y;
            self.laser_sample_at = now;
        }
        if self.laser_agitation >= 12.0 {
            self.laser_mood = LaserMood::Annoyed;
            self.start_break(self.laser_x, now);
            return;
        }
        if self.laser_mood == LaserMood::Watch && now.wrapping_sub(self.laser_held_at) >= 360 {
            let interest = (if self.laser_speed < 145.0 { 49 } else { 18 })
                + self.pet.affection() as i32 / 3
                + if self.tool == Tool::Feather { 13 } else { 0 };
            self.laser_mood = if random(100) < interest {
                LaserMood::Stalk
            } else {
                LaserMood::Ignore
            };
        }
        if self.laser_mood != LaserMood::Stalk {
            return;
        }
        if !self.laser_play_credited && now.wrapping_sub(self.laser_held_at) >= 2000 {
            self.laser_play_credited = true;
            self.pet.toy_play();
            self.fulfill_wish(Wish::Play);
            self.fulfill_wish(if self.tool == Tool::Feather {
                Wish::Feather
            } else {
                Wish::Laser
            });
        }
        if self.laser_pounce().active() || self.settle > 0.0 {
            return;
        }

        if self.pet.decor_placed(self.room_cat, Decor::Perch)
            && !self.other_perch_goal
            && self.other_perch_height < 5.0
            && (self.laser_x - self.perch_x()).abs() <= 29
            && self.laser_y <= ROOM_FLOOR_Y - PERCH_HEIGHT + 6
            && self.laser_speed < 125.0
        {
            self.go_to_perch();
            return;
        }
        let dot = constrain(self.laser_x, 55, W - 55);
        let distance = fabsf(dot as f32 - self.cat_x);
        let direction = if (dot as f32) < self.cat_x { -1 } else { 1 };
        let target = if distance <= 21.0 {
            lround(self.cat_x)
        } else {
            constrain(dot - 15 * direction, 55, W - 55)
        };
        if self.perch_goal || (target - self.walk_target).abs() >= 8 {
            self.perch_goal = false;
            self.walk_start = self.cat_x;
            self.walk_target = target;
        }
        if distance > 26.0 || self.laser_speed > 150.0 {
            self.laser_near_at = 0;
            return;
        }
        if self.laser_near_at == 0 {
            self.laser_near_at = now;
        }
        if now.wrapping_sub(self.laser_near_at) < 340
            || (self.laser_landed_at != 0 && now.wrapping_sub(self.laser_landed_at) < 1150)
        {
            return;
        }
        self.laser_near_at = now;
        self.laser_landed_at = now;
        let height = ROOM_FLOOR_Y - lround(self.perch_height) - self.laser_y;
        let high_dot = height >= 56;
        let leap_chance =
            (if high_dot { 57 } else { 45 }) + if self.tool == Tool::Feather { 15 } else { 0 };
        if random(100) >= leap_chance {
            return;
        }
        let landing = if high_dot {
            self.cat_x + direction as f32 * 12.0f32.min(distance)
        } else {
            dot as f32
        };
        let mut pounce = Pounce::new(
            self.cat_x,
            landing,
            now,
            POUNCE_MS + if high_dot { 80 } else { 0 },
        );
        pounce.lift = if high_dot {
            constrain((height - 32) as f32 * 0.75, 22.0, 45.0)
        } else {
            17.0
        };
        pounce.reaches_up = high_dot;
        *self.laser_pounce_mut() = pounce;
    }

    fn release_laser(&mut self) {
        if !self.laser_held {
            return;
        }
        self.laser_held = false;
        self.laser_near_at = 0;
        if self.laser_mood == LaserMood::Stalk && !self.perch_goal && !self.laser_pounce().active()
        {
            self.walk_start = self.cat_x;
            self.walk_target = lround(self.cat_x);
            self.last_walk = millis();
        }
    }

    fn go_to_post(&mut self) {
        let now = millis();
        if self.pet.sleeping() || self.needs_break(self.pet.selected(), now) {
            return;
        }
        self.stop_social(now);
        self.perch_goal = false;
        self.walk_start = self.cat_x;
        let x = self.decor_x(Decor::Post);
        self.walk_target = x + if x < W / 2 {
            POST_STANDOFF
        } else {
            -POST_STANDOFF
        };
        self.last_walk = now;
        let selected = self.pet.selected() as usize;
        self.post_requested[selected] = true;
        self.next_scratch_at[selected] = now.wrapping_add(random_range(25000, 42000) as u32);
    }

    fn go_to_perch(&mut self) {
        if self.pet.sleeping()
            || self.other_perch_goal
            || self.other_perch_height >= 5.0
            || (self.perch_goal && self.walk_target == self.perch_x())
        {
            return;
        }
        self.perch_goal = true;
        self.walk_start = self.cat_x;
        self.walk_target = self.perch_x();
        self.laser_near_at = 0;
    }

    /// Phone limits arrive with the radio (phase 6); until then only a held grudge sulks.
    pub(super) fn sulking(&self) -> bool {
        self.grudge_until != 0 || crate::companion::phone_over_limit(crate::sys::millis())
    }

    pub(super) fn ease_grudge(&mut self, ms: u32, now: u32) {
        if self.grudge_until != 0 {
            self.grudge_until = if self.grudge_until.wrapping_sub(now) as i32 > ms as i32 {
                self.grudge_until.wrapping_sub(ms)
            } else {
                now
            };
        }
    }

    pub(super) fn hold_grudge(&mut self, ms: u32, now: u32) {
        let ms = ms.min(GRUDGE_MAX_MS);
        if ms == 0 {
            return;
        }
        let until = now.wrapping_add(ms);
        if self.grudge_until == 0 || until.wrapping_sub(self.grudge_until) as i32 > 0 {
            self.grudge_until = until;
        }
    }

    pub(super) fn needs_break(&self, cat: u8, now: u32) -> bool {
        let until = self.interactions[cat as usize].break_until;
        until != 0 && until.wrapping_sub(now) as i32 > 0
    }

    fn start_break(&mut self, x: i32, now: u32) {
        let cat = self.pet.selected();
        if self.needs_break(cat, now) {
            return;
        }
        let state = &mut self.interactions[cat as usize];
        state.break_until = now.wrapping_add(12000);
        state.load = 0;
        state.last_at = now;
        self.pet.annoy(2);
        self.release_laser();
        self.brush_held = false;
        self.perch_goal = false;
        self.stop_social(now);
        let ball = &mut self.balls[self.room_cat as usize];
        if ball.play_at != 0 && ball.player == cat {
            ball.play_at = 0;
        }
        self.animation_mut().kind = Reaction::None;
        let direction = if x as f32 <= self.cat_x { 1.0 } else { -1.0 };
        let mut target = constrain(self.cat_x + direction * 36.0, 32.0, (W - 32) as f32);
        if fabsf(target - self.cat_x) < 18.0 {
            target = constrain(self.cat_x - direction * 34.0, 32.0, (W - 32) as f32);
        }
        let mut pounce = Pounce::new(self.cat_x, target, now, 460);
        pounce.lift = 14.0;
        *self.laser_pounce_mut() = pounce;
    }

    fn allow_interaction(&mut self, x: i32, toy: bool) -> bool {
        let now = millis();
        if self.sulking() {
            return false; // a sulking cat turns away from pets and toys
        }
        let cat = self.pet.selected();
        if self.needs_break(cat, now) {
            if toy {
                return false; // ignores toys until the break ends
            }
            let state = &mut self.interactions[cat as usize];
            if now.wrapping_sub(state.last_at) >= 1500 {
                state.last_at = now;
                state.break_until = now.wrapping_add(12000);
                state.angry_until = now.wrapping_add(2600);
                self.pet.annoy(4);
            }
            return false;
        }
        if self.pet.sleeping() {
            return true;
        }
        let state = &mut self.interactions[cat as usize];
        let elapsed = now.wrapping_sub(state.last_at);
        if state.load != 0 && elapsed < 600 {
            return true;
        }
        state.load = (0.max(state.load as i32 - (elapsed / 1900) as i32) + 1) as u8;
        state.last_at = now;
        let load = state.load;
        let (calm, limit) = if toy { (28, 40) } else { (6, 9) };
        if load < calm || (load < limit && random(4) != 0) {
            return true;
        }
        self.start_break(x, now);
        false
    }

    fn pet_cat(&mut self) {
        // A center tap should still leave room to jump sideways.
        if !self.allow_interaction(if self.cat_x < (W / 2) as f32 { 0 } else { W }, false) {
            return;
        }
        let reaction = self.pet.pet();
        self.react(reaction);
        if !self.pet.sleeping() {
            self.fulfill_wish(Wish::Pet);
        }
    }

    fn use_tool(&mut self, x: i32, y: i32, first: bool) {
        match self.tool {
            Tool::Hands => {}
            Tool::Laser | Tool::Feather => {
                // Steering the toy around the room is play; only jabbing it at the cat wears its patience.
                let allowed = if (x - lround(self.cat_x)).abs() < TOY_BOTHER_DISTANCE {
                    self.allow_interaction(x, true)
                } else {
                    !self.needs_break(self.pet.selected(), millis())
                };
                if allowed {
                    self.aim_laser(x, y);
                }
            }
            Tool::Brush => {
                if self.needs_break(self.pet.selected(), millis()) {
                    if self.hit_test(x, y) == Hit::Cat {
                        self.allow_interaction(x, false);
                    }
                    return;
                }
                self.brush_x = x;
                self.brush_y = y - STAGE_Y;
                if !self.brush_held || first || self.hit_test(x, y) != Hit::Cat {
                    self.brush_stroke_x = x;
                    self.brush_stroke_y = y;
                }
                self.brush_held = true;
                if self.hit_test(x, y) == Hit::Cat
                    && (x - self.brush_stroke_x).abs() + (y - self.brush_stroke_y).abs() >= 12
                {
                    self.brush_stroke_x = x;
                    self.brush_stroke_y = y;
                    if !self.allow_interaction(x, false) {
                        return;
                    }
                    let result = self.pet.brush();
                    if result == Reaction::Purr {
                        self.fulfill_wish(Wish::Brush);
                    }
                    if result != Reaction::None {
                        self.react(result);
                    }
                }
            }
            Tool::Ball => {
                if !first || !self.allow_interaction(x, false) {
                    return;
                }
                let selected = self.pet.selected();
                let cat_x = self.cat_x;
                let ball = &mut self.balls[self.room_cat as usize];
                ball.invitation_at = millis();
                ball.invited_cat = selected;
                let target = constrain(x as f32, 18.0, (W - 18) as f32);
                if !ball.placed {
                    ball.placed = true;
                    ball.x = target;
                    return;
                }
                ball.play_at = 0;
                let distance = target - ball.x;
                ball.speed = if fabsf(distance) < 7.0 {
                    if cat_x < ball.x { 54.0 } else { -54.0 }
                } else {
                    constrain(distance * 2.0, -125.0, 125.0)
                };
            }
        }
    }

    fn press_menu(&mut self, x: i32, y: i32) {
        if TEST_BUILD && self.mode == Mode::Test {
            self.press_test(x, y);
            return;
        }
        if self.mode == Mode::Backlight {
            if x < 14 || x >= W - 14 {
                return;
            }
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                self.saved_backlight = self.backlight;
                self.settings_changed = true;
                self.backlight_preview = -1;
                self.mode = Mode::Options;
                self.draw_options(None);
                return;
            }
            if y < LIGHT_CONTROL_Y || (y - LIGHT_CONTROL_Y) % LIGHT_CONTROL_GAP >= LIGHT_CONTROL_H {
                return;
            }
            let control = (y - LIGHT_CONTROL_Y) / LIGHT_CONTROL_GAP;
            let direction = if x < 14 + LIGHT_BUTTON_W {
                -1
            } else if x >= W - 14 - LIGHT_BUTTON_W {
                1
            } else {
                0
            };
            if control == 4 {
                self.backlight.enabled = (self.backlight.enabled == 0) as u8;
                self.backlight_preview = -1;
            } else if control < 2 {
                let percent = if control != 0 {
                    &mut self.backlight.night
                } else {
                    &mut self.backlight.day
                };
                *percent = constrain(*percent as i32 + direction * 5, 5, 100) as u8;
                self.backlight_preview = control as i8;
            } else if control < 4 && direction != 0 {
                let slot = if control == 2 {
                    &mut self.backlight.start
                } else {
                    &mut self.backlight.end
                };
                *slot = ((*slot as i32 + direction + 48) % 48) as u8;
                self.backlight_preview = -1;
            } else {
                return;
            }
            self.draw_backlight(false, false);
            return;
        }

        if self.mode == Mode::Care || self.mode == Mode::Paint {
            if x >= 14 && x < W - 14 && y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if self.mode == Mode::Care {
                    self.mode = Mode::Options;
                    self.draw_options(None);
                } else {
                    self.mode = Mode::Shop;
                    self.draw_shop(None);
                }
            } else if self.mode == Mode::Care && (10..227).contains(&x) {
                let level = ((x - 10) / 44) as u8;
                if (87..123).contains(&y) {
                    self.pet.set_care(level, self.pet.care_gain());
                } else if (169..205).contains(&y) {
                    self.pet.set_care(self.pet.care_drain(), level);
                }
                self.draw_care();
            } else if self.mode == Mode::Paint
                && (14..226).contains(&x)
                && (65..215).contains(&y)
                && (y - 65) % 53 < 44
            {
                let color = 2 * ((y - 65) / 53) + (x >= 126) as i32;
                let saved = self.pet.set_room_color(self.room_cat, color as u8);
                self.draw_paint(if saved {
                    None
                } else {
                    Some("Could not save color")
                });
            }
            return;
        }
        if self.mode == Mode::Stats {
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if (14..112).contains(&x) {
                    self.mode = Mode::Play;
                    self.redraw_all();
                } else if (128..226).contains(&x) {
                    self.mode = Mode::Clinic;
                    self.draw_clinic(None);
                }
            }
            return;
        }
        if self.mode == Mode::Items {
            if x < 14 || x >= W - 14 {
                return;
            }
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                self.mode = Mode::Play;
                self.redraw_all();
                return;
            }
            if y < ITEM_ROW_Y {
                return;
            }
            let row = ((y - ITEM_ROW_Y) / ITEM_ROW_GAP) as usize;
            if row >= TOOL_NAMES.len() || (y - ITEM_ROW_Y) % ITEM_ROW_GAP >= ITEM_ROW_H {
                return;
            }
            let room = self.room_cat as usize;
            if row == Tool::Ball as usize && x >= 135 && self.balls[room].placed {
                self.balls[room] = RoomBall::default();
                if self.tool == Tool::Ball {
                    self.tool = Tool::Hands;
                }
                if self.walk_target != self.perch_x() || !self.perch_goal {
                    self.walk_start = self.cat_x;
                    self.walk_target = lround(self.cat_x);
                }
                self.mode = Mode::Play;
                self.redraw_all();
                return;
            }
            if (row == 2 && !self.pet.owns(Purchase::Laser))
                || (row == 3 && !self.pet.owns(Purchase::Feather))
                || (row == 4 && !self.pet.owns(Purchase::Ball))
            {
                self.mode = Mode::Shop;
                self.shop_tab = ShopTab::Toys;
                self.draw_shop(None);
                return;
            }
            self.tool = [
                Tool::Hands,
                Tool::Brush,
                Tool::Laser,
                Tool::Feather,
                Tool::Ball,
            ][row];
            self.mode = Mode::Play;
            self.redraw_all();
            return;
        }
        if self.mode == Mode::Rehome || self.mode == Mode::ConfirmRehome {
            if x < 14 || x >= W - 14 {
                return;
            }
            if self.mode == Mode::ConfirmRehome {
                if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                    if x < 112 {
                        self.mode = Mode::Rehome;
                        self.draw_rehome();
                    } else if x >= 128 {
                        self.finish_rehome(self.rehome_cat);
                    }
                }
            } else if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                self.mode = Mode::Shelter;
                self.draw_shelter(None);
            } else if y >= ROOM_NAV_Y && y < ROOM_NAV_Y + ROOM_NAV_H {
                if x < 86 && self.rehome_page > 0 {
                    self.rehome_page -= 1;
                }
                if x >= 154
                    && self.rehome_entry((self.rehome_page as i32 + 1) * ROOMS_PER_PAGE) >= 0
                {
                    self.rehome_page += 1;
                }
                self.draw_rehome();
            } else if y >= ITEM_ROW_Y && (y - ITEM_ROW_Y) % ITEM_ROW_GAP < ITEM_ROW_H {
                let row = (y - ITEM_ROW_Y) / ITEM_ROW_GAP;
                let cat = if row < ROOMS_PER_PAGE {
                    self.rehome_entry(self.rehome_page as i32 * ROOMS_PER_PAGE + row)
                } else {
                    -1
                };
                if cat >= 0 {
                    self.rehome_cat = cat as u8;
                    self.mode = Mode::ConfirmRehome;
                    self.draw_rehome_confirm(None);
                }
            }
            return;
        }
        if self.mode == Mode::Shelter {
            if x < BTN_X[0] || x >= BTN_X[2] + BTN_W {
                return;
            }
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if x < BTN_X[0] + BTN_W {
                    self.mode = Mode::Shop;
                    self.draw_shop(None);
                } else if x >= BTN_X[1] && x < BTN_X[1] + BTN_W {
                    self.rehome_page = 0;
                    self.mode = Mode::Rehome;
                    self.draw_rehome();
                } else if x >= BTN_X[2] {
                    if self.pet.shelter_day() != self.shelter_day {
                        self.shelter_day = self.pet.shelter_day();
                        self.shelter_selection = -1;
                        self.draw_shelter(Some("New listings arrived"));
                    } else if self.shelter_selection >= 0
                        && self
                            .pet
                            .adopt(self.shelter_day, self.shelter_selection as u8)
                    {
                        self.enter_room(self.pet.selected(), -1);
                        self.mode = Mode::Play;
                        self.redraw_all();
                    } else if self.shelter_selection < 0
                        || !self.pet.room_ready()
                        || self.pet.count() >= MAX_CATS
                    {
                        self.draw_shelter(None);
                    } else {
                        let poor = self.pet.coins() < Pet::price(Purchase::Adopt);
                        self.draw_shelter(Some(if poor {
                            "Save more coins to adopt"
                        } else {
                            "Could not save adoption"
                        }));
                    }
                }
            } else if y >= SHOP_ROW_Y && (y - SHOP_ROW_Y) % SHOP_ROW_GAP < OPTION_ROW_H {
                let row = (y - SHOP_ROW_Y) / SHOP_ROW_GAP;
                if row < crate::pet::SHELTER_COUNT as i32
                    && self.pet.shelter_available(self.shelter_day, row as u8)
                {
                    self.shelter_selection = row as i8;
                    self.draw_shelter(None);
                }
            }
            return;
        }
        if self.mode == Mode::Profile {
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if (14..112).contains(&x) {
                    self.mode = Mode::Name;
                    self.draw_name();
                } else if (128..226).contains(&x) {
                    let name = self.name_draft;
                    if self.pet.create_cat(
                        name.as_str(),
                        self.draft_coat,
                        self.draft_gender,
                        self.draft_features,
                    ) {
                        self.creating_cat = false;
                        self.enter_room(self.pet.selected(), -1);
                        self.mode = Mode::Play;
                        self.redraw_all();
                    } else {
                        self.draw_profile(false, Some("Could not save cat"));
                    }
                }
                return;
            }
            let direction = if (14..56).contains(&x) {
                -1
            } else if (184..226).contains(&x) {
                1
            } else {
                0
            };
            let offset = y - HEADER_H - PROFILE_Y;
            if direction == 0
                || offset < 0
                || offset >= 5 * PROFILE_GAP
                || offset % PROFILE_GAP >= PROFILE_ROW_H
            {
                return;
            }
            let cycle = |value: u8, count: u8| {
                ((value as i32 + direction + count as i32) % count as i32) as u8
            };
            match offset / PROFILE_GAP {
                0 => self.draft_coat = Coat::from(cycle(self.draft_coat as u8, Coat::COUNT)),
                1 => {
                    self.draft_features.body =
                        BodyType::from(cycle(self.draft_features.body as u8, BodyType::COUNT))
                }
                2 => {
                    self.draft_features.ears = crate::pet::EarType::from(cycle(
                        self.draft_features.ears as u8,
                        crate::pet::EarType::COUNT,
                    ))
                }
                3 => {
                    self.draft_features.belly =
                        BellyType::from(cycle(self.draft_features.belly as u8, BellyType::COUNT))
                }
                _ => {
                    self.draft_gender = if self.draft_gender == Gender::Female {
                        Gender::Male
                    } else {
                        Gender::Female
                    }
                }
            }
            self.draw_profile(false, None);
            return;
        }
        if self.mode == Mode::Clinic {
            if x < 14 || x >= W - 14 {
                return;
            }
            let back = y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H;
            let vet = (165..165 + OPTION_ROW_H).contains(&y);
            let medicine = (105..105 + OPTION_ROW_H).contains(&y);
            if back || ((vet || medicine) && self.pet.treat(vet)) {
                self.mode = Mode::Stats;
                self.draw_cat_stats();
            } else if vet || medicine {
                let cat = self.pet.selected();
                let message = if !self.pet.sick(cat) {
                    "Treatment is for illness"
                } else if !vet && self.pet.needs_vet(cat) {
                    "Needs a vet visit"
                } else {
                    "Need coins or save unavailable"
                };
                self.draw_clinic(Some(message));
            }
            return;
        }
        if matches!(
            self.mode,
            Mode::Games | Mode::Rooms | Mode::Invite | Mode::InviteGuest
        ) {
            if x < 14 || x >= W - 14 {
                return;
            }
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if self.mode == Mode::Invite || self.mode == Mode::InviteGuest {
                    self.rooms_page = 0;
                    self.mode = if self.mode == Mode::InviteGuest {
                        Mode::Invite
                    } else {
                        Mode::Rooms
                    };
                    self.draw_rooms();
                } else {
                    self.mode = Mode::Play;
                    self.redraw_all();
                }
                return;
            }
            if self.mode == Mode::Games {
                if y < GAME_ROW_Y || (y - GAME_ROW_Y) % GAME_ROW_GAP >= GAME_ROW_H {
                    return;
                }
                let row = (y - GAME_ROW_Y) / GAME_ROW_GAP;
                const GAMES: [Mode; 6] = [
                    Mode::BugHunt,
                    Mode::FishCatch,
                    Mode::Maze,
                    Mode::ToyPuzzle,
                    Mode::YarnRally,
                    Mode::TreatTeam,
                ];
                if row < GAME_COUNT && (row < 4 || self.pet.has_companion()) {
                    if self.sulking() {
                        self.draw_games(true); // won't play while sulking
                    } else {
                        self.start_game(GAMES[row as usize], millis());
                    }
                }
                return;
            }
            let mut entries = [0i8; N + 2];
            let size = self.room_entries(&mut entries) as i32;
            if y >= ROOM_NAV_Y && y < ROOM_NAV_Y + ROOM_NAV_H {
                if x < 86 && self.rooms_page > 0 {
                    self.rooms_page -= 1;
                } else if x >= 154 && (self.rooms_page as i32 + 1) * ROOMS_PER_PAGE < size {
                    self.rooms_page += 1;
                }
                self.draw_rooms();
                return;
            }
            if y < ITEM_ROW_Y || (y - ITEM_ROW_Y) % ITEM_ROW_GAP >= ITEM_ROW_H {
                return;
            }
            let row = (y - ITEM_ROW_Y) / ITEM_ROW_GAP;
            let index = self.rooms_page as i32 * ROOMS_PER_PAGE + row;
            if row >= ROOMS_PER_PAGE || index >= size {
                self.draw_rooms();
                return;
            }
            let entry = entries[index as usize];
            if self.mode == Mode::Invite {
                self.host_draft = entry as u8;
                self.rooms_page = 0;
                self.mode = Mode::InviteGuest;
                self.draw_rooms();
            } else if self.mode == Mode::InviteGuest {
                self.enter_room(self.host_draft, entry as i32);
                self.mode = Mode::Play;
                self.redraw_all();
            } else if entry >= 0 {
                self.enter_room(entry as u8, -1);
                self.mode = Mode::Play;
                self.redraw_all();
            } else if entry == SPARE_ENTRY {
                self.shop_tab = ShopTab::Services;
                if self.pet.room_ready() {
                    self.mode = Mode::Shelter;
                    self.shelter_day = self.pet.shelter_day();
                    self.shelter_selection = -1;
                    self.draw_shelter(None);
                } else {
                    self.mode = Mode::Shop;
                    self.draw_shop(Some("Buy a spare room before adopting"));
                }
            } else if entry == INVITE_ENTRY {
                if !self.family_room {
                    self.enter_room(self.room_cat, -1);
                    self.mode = Mode::Play;
                    self.redraw_all();
                } else {
                    self.rooms_page = 0;
                    self.mode = Mode::Invite;
                    self.draw_rooms();
                }
            }
            return;
        }
        if self.mode == Mode::Shop {
            if (39..63).contains(&y) {
                for i in 0..4 {
                    if x >= SHOP_TABS[i] && x < SHOP_TABS[i + 1] - 3 {
                        self.shop_tab = [
                            ShopTab::Toys,
                            ShopTab::Furniture,
                            ShopTab::Clothes,
                            ShopTab::Services,
                        ][i];
                        self.furniture_page = 0;
                        self.draw_shop(None);
                        break;
                    }
                }
                return;
            }
            if x < 14 || x >= W - 14 {
                return;
            }
            if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                if self.shop_tab == ShopTab::Furniture && x >= 128 {
                    self.furniture_page =
                        ((self.furniture_page as i32 + 1) % FURNITURE_PAGES) as u8;
                    self.draw_shop(None);
                } else {
                    self.mode = Mode::Play;
                    self.redraw_all();
                }
                return;
            }
            let clothes = self.shop_tab == ShopTab::Clothes;
            let row_gap = if clothes {
                CLOTHES_ROW_GAP
            } else {
                STORE_ROW_GAP
            };
            let row_height = if clothes { CLOTHES_ROW_H } else { STORE_ROW_H };
            if y < STORE_ROW_Y || (y - STORE_ROW_Y) % row_gap >= row_height {
                return;
            }
            let slot = (y - STORE_ROW_Y) / row_gap;
            if self.shop_tab == ShopTab::Furniture && slot >= FURNITURE_ROWS {
                return;
            }
            let row = slot
                + if self.shop_tab == ShopTab::Furniture {
                    self.furniture_page as i32 * FURNITURE_ROWS
                } else {
                    0
                };
            let tab = self.shop_tab;
            if tab == ShopTab::Services && row == 0 {
                if self.pet.coins() >= crate::pet::RENAME_PRICE {
                    self.open_name(Mode::Shop);
                } else {
                    self.draw_shop(Some("Save more coins to rename"));
                }
            } else if tab == ShopTab::Furniture && row == PAINT_ENTRY {
                self.mode = Mode::Paint;
                self.draw_paint(None);
            } else if tab == ShopTab::Furniture && row < Decor::COUNT as i32 {
                self.placing_decor = Decor::from(row as u8);
                self.decor_preview_x =
                    self.pet.decor_position(self.room_cat, self.placing_decor) as i32;
                self.mode = Mode::PlaceDecor;
                self.draw_placement(None);
            } else if tab == ShopTab::Clothes && row < Outfit::COUNT as i32 {
                let outfit = Outfit::from(row as u8);
                let equipped = self.pet.set_outfit(outfit);
                if equipped {
                    self.fulfill_wish(Self::outfit_wish(outfit));
                    if outfit != Outfit::None {
                        self.fulfill_wish(Wish::Clothes);
                    }
                }
                self.draw_shop(if equipped {
                    None
                } else {
                    Some("Need coins or save unavailable")
                });
            } else if tab == ShopTab::Toys && row < 3 {
                let item = TOY_PURCHASES[row as usize];
                if !self.pet.owns(item) {
                    let bought = self.pet.buy(item);
                    self.draw_shop(Some(if bought {
                        "Available in Items"
                    } else {
                        "Need coins or save unavailable"
                    }));
                }
            } else if tab == ShopTab::Services && row == 1 {
                self.shelter_day = self.pet.shelter_day();
                self.shelter_selection = -1;
                self.mode = Mode::Shelter;
                self.draw_shelter(None);
            } else if tab == ShopTab::Services && row == 2 && !self.pet.room_ready() {
                if self.pet.count() >= MAX_CATS {
                    self.draw_shop(Some("House full"));
                } else {
                    let bought = self.pet.buy_room();
                    self.draw_shop(Some(if bought {
                        "Room ready for adoption"
                    } else {
                        "Need coins or save unavailable"
                    }));
                }
            }
            return;
        }

        // Naming
        if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
            if (128..226).contains(&x) {
                if self.name_draft.as_str().is_empty() {
                    self.draw_name_entry(Some("Type name"));
                    return;
                }
                if self.creating_cat {
                    self.mode = Mode::Profile;
                    self.draw_profile(true, None);
                    return;
                }
                let name = self.name_draft;
                if !self.pet.rename(name.as_str()) {
                    self.draw_name_entry(Some("Name unavailable"));
                    return;
                }
            } else if x < 14 || x >= 112 || self.creating_cat {
                return;
            }
            self.creating_cat = false;
            self.mode = self.name_return;
            if self.mode == Mode::Options {
                self.draw_options(None);
            } else if self.mode == Mode::Shop {
                self.draw_shop(None);
            } else {
                self.redraw_all();
            }
            return;
        }
        if x < 6 || x >= 6 + 6 * KEY_W || y < KEY_TOP || y >= KEY_TOP + 5 * KEY_H {
            return;
        }
        let key = ((y - KEY_TOP) / KEY_H * 6 + (x - 6) / KEY_W) as usize;
        if key >= KEYS.len() {
            return;
        }
        let draft = self.name_draft;
        let len = draft.as_str().len();
        if KEYS[key] == b'<' {
            if len != 0 {
                self.name_draft = text!(NAME_CAPACITY, "{}", &draft.as_str()[..len - 1]);
            }
        } else if len < NAME_CAPACITY - 1 && (len != 0 || KEYS[key] != b' ') {
            let _ = self.name_draft.write_char(KEYS[key] as char);
        }
        self.draw_name_entry(None);
    }

    pub(super) fn handle_touch(&mut self, touch: Option<(i32, i32)>) {
        let now = millis();
        let (x, y) = touch.unwrap_or((0, 0));
        let down = touch.is_some();

        if down && !self.touching {
            // finger down
            self.touching = true;
            self.toy_hold_stopped = false;
            if self.idle_clock_at != 0 {
                if self.idle_clock_exit_at == 0 {
                    self.idle_clock_exit_from = 1.0f32
                        .min(now.wrapping_sub(self.idle_clock_at) as f32 / CLOCK_GLIDE_MS as f32);
                    self.idle_clock_exit_at = now;
                }
                self.last_touch = now;
                self.down_hit = Hit::None;
                self.swallow = true;
                return;
            }
            // A dimmed screen only wakes up on the first touch
            let target = if self.mode == Mode::Play {
                self.hit_test(x, y)
            } else {
                Hit::None
            };
            let room_control = target == Hit::Light || target == Hit::Shade;
            let aiming = self.mode == Mode::Play
                && self.tool != Tool::Hands
                && y >= STAGE_Y + HUD_H
                && y < STAGE_Y + STAGE_H
                && target != Hit::OtherCat
                && target != Hit::Post
                && !room_control;
            self.swallow = !aiming
                && !room_control
                && self.brightness < self.active_brightness
                && now.wrapping_sub(self.last_touch) > 10000;
            self.last_touch = now;
            if self.mode == Mode::PlaceDecor {
                self.down_hit = Hit::None;
                self.press_placement(x, y);
                return;
            }
            if (TEST_BUILD && self.mode == Mode::Test)
                || matches!(
                    self.mode,
                    Mode::Backlight
                        | Mode::Care
                        | Mode::Paint
                        | Mode::Stats
                        | Mode::Name
                        | Mode::Shop
                        | Mode::Rooms
                        | Mode::Items
                        | Mode::Invite
                        | Mode::Games
                        | Mode::InviteGuest
                        | Mode::Profile
                        | Mode::Clinic
                        | Mode::Shelter
                        | Mode::Rehome
                        | Mode::ConfirmRehome
                )
            {
                self.down_hit = Hit::None;
                self.press_menu(x, y);
                return;
            }
            if self.mode == Mode::Play && y >= HEADER_H && y < STAGE_Y {
                if self.percent_meter >= 0 {
                    self.shown_pct[self.percent_meter as usize] = -1;
                }
                self.percent_meter = constrain(x / 48, 0, 4) as i8;
                self.shown_pct[self.percent_meter as usize] = -1;
                self.percent_until = now.wrapping_add(3000);
                self.down_hit = Hit::None;
                self.draw_stats(false);
                return;
            }
            if aiming {
                self.down_hit = Hit::None;
                self.use_tool(x, y, true);
                return;
            }
            if self.mode == Mode::YarnRally || self.mode == Mode::TreatTeam {
                if self.mode == Mode::YarnRally {
                    self.press_yarn_rally(x, y, now);
                } else {
                    self.press_treat_team(x, y, now);
                }
                return;
            }
            if self.mode == Mode::Maze || self.mode == Mode::ToyPuzzle {
                if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
                    if now.wrapping_sub(self.board_opened_at) < 350 {
                        return;
                    }
                    let puzzle = self.mode == Mode::ToyPuzzle;
                    let first = x >= BTN_X[0] && x < BTN_X[0] + BTN_W;
                    let second = x >= BTN_X[1] && x < BTN_X[1] + BTN_W;
                    let third = x >= BTN_X[2] && x < BTN_X[2] + BTN_W;
                    if third {
                        self.mode = Mode::Play;
                        self.redraw_all();
                    } else if self.board_complete_at != 0 {
                        return;
                    } else if !puzzle && second {
                        self.start_game(Mode::Maze, now);
                    } else if (!puzzle && first) || (puzzle && second) {
                        self.start_board_game(now);
                    } else if puzzle && first && self.toy_undo_count != 0 {
                        self.toy_undo_count -= 1;
                        let mv = self.toy_undo[self.toy_undo_count as usize];
                        if mv.pushed {
                            let cat = self.board_cat as i32;
                            let destination = 2 * cat - mv.cat as i32;
                            let w = BOARD_W;
                            let previous = &mut self.board[(cat / w) as usize][(cat % w) as usize];
                            *previous = if *previous == b'.' { b'*' } else { b'B' };
                            let ball = &mut self.board[(destination / w) as usize]
                                [(destination % w) as usize];
                            *ball = if *ball == b'*' { b'.' } else { b' ' };
                        }
                        self.board_cat = mv.cat as i16;
                        self.board_from = mv.cat as i16;
                        self.toy_rolling_to = -1;
                        self.queued_tile = -1;
                        self.board_blocked_until = 0;
                        self.board_move_at = now.wrapping_sub(BOARD_STEP_MS);
                        self.draw_board_game(now);
                    }
                } else {
                    self.move_board_cat(x, y - STAGE_Y, now);
                }
                return;
            }
            if self.mode == Mode::FishCatch {
                if y >= BTN_Y && x >= BTN_X[1] && x < BTN_X[1] + BTN_W {
                    self.finish_fish_catch();
                } else if y >= STAGE_Y && y < STAGE_Y + STAGE_H {
                    self.fish_target = constrain(x, 20, W - 20);
                }
                return;
            }
            if self.mode == Mode::BugHunt {
                if y >= BTN_Y && x >= BTN_X[1] && x < BTN_X[1] + BTN_W {
                    self.finish_hunt();
                } else {
                    self.target_bug(x, y - STAGE_Y, now);
                }
                return;
            }
            self.down_hit = if self.swallow {
                Hit::None
            } else if self.mode == Mode::Play {
                target
            } else {
                self.hit_test(x, y)
            };
            if self.down_hit != Hit::None && self.down_hit != Hit::Header {
                self.on_press(self.down_hit);
            }
        } else if down {
            // still holding
            self.last_touch = now;
            if (self.mode == Mode::Maze || self.mode == Mode::ToyPuzzle)
                && now.wrapping_sub(self.board_move_at) >= self.board_step_ms()
            {
                self.move_board_cat(x, y - STAGE_Y, now);
            }
            if self.mode == Mode::FishCatch && y >= STAGE_Y && y < STAGE_Y + STAGE_H {
                self.fish_target = constrain(x, 20, W - 20);
            }
            if self.mode == Mode::PlaceDecor && y >= STAGE_Y && y < STAGE_Y + STAGE_H {
                self.move_placement(x);
            }
            if !self.swallow
                && self.mode == Mode::Play
                && self.tool != Tool::Hands
                && self.down_hit == Hit::None
                && y >= STAGE_Y + HUD_H
                && y < STAGE_Y + STAGE_H
            {
                self.use_tool(x, y, false);
            }
            if self.down_hit == Hit::Cat && self.hit_test(x, y) == Hit::Cat {
                self.pet_cat();
            }
        } else if self.touching {
            // finger up
            self.touching = false;
            if self.brush_held {
                self.brush_held = false;
                if self.mode == Mode::Play {
                    self.render_stage();
                }
            }
            if self.laser_held {
                self.release_laser();
                if self.mode == Mode::Play {
                    self.render_stage();
                }
            }
        }
    }

    fn on_press(&mut self, hit: Hit) {
        match hit {
            Hit::Shop => {
                self.mode = Mode::Shop;
                self.draw_shop(None);
            }
            Hit::Stats => {
                self.mode = Mode::Stats;
                self.draw_cat_stats();
            }
            Hit::Rooms => {
                self.rooms_page = 0;
                self.mode = Mode::Rooms;
                self.draw_rooms();
            }
            Hit::Items => {
                self.mode = Mode::Items;
                self.draw_items();
            }
            Hit::Light | Hit::Shade => {
                let room = self.room_cat as usize;
                if hit == Hit::Light {
                    self.room_light[room] = !self.room_light[room];
                } else {
                    self.room_shade[room] = !self.room_shade[room];
                }
                let darkness = self.room_darkness(
                    daylight_darkness(self.pet.sleeping()),
                    (self.room_shade[room] as u8) as f32,
                );
                if darkness <= BRIGHT_WISH_MAX {
                    self.fulfill_wish(Wish::Bright);
                }
                if darkness >= DARK_WISH_MIN {
                    self.fulfill_wish(Wish::Dark);
                }
                self.render_stage();
            }
            Hit::Post => self.go_to_post(),
            Hit::Perch => self.go_to_perch(),
            Hit::ClockFormat => {
                self.clock_12_hour = !self.clock_12_hour;
                self.settings_changed = true;
                let g = &mut self.lcd;
                g.fill_round_rect(14, CLOCK_FORMAT_ROW_Y, W - 28, SETTINGS_ROW_H, 8, HEADER_BG);
                g.set_text_datum(Datum::MiddleCenter);
                g.set_font(Font::SansBold9);
                g.set_text_color(pal::WHITE);
                g.draw_string(
                    if self.clock_12_hour {
                        "Clock format: AM/PM"
                    } else {
                        "Clock format: 24-hour"
                    },
                    W / 2,
                    CLOCK_FORMAT_ROW_Y + SETTINGS_ROW_H / 2,
                );
            }
            Hit::Backlight => {
                self.mode = Mode::Backlight;
                self.backlight_preview = -1;
                self.draw_backlight(true, false);
            }
            Hit::Care => {
                self.mode = Mode::Care;
                self.draw_care();
            }
            Hit::Test => {
                if self.pet.begin_test() {
                    self.test_other = (self.pet.selected() + 1) % self.pet.count();
                    self.mode = Mode::Test;
                    self.draw_test(None);
                } else {
                    self.draw_options(Some("Could not save"));
                }
            }
            Hit::Reset => {
                if self.pet.test_mode() {
                    self.request = Request::Restart;
                    return;
                }
                self.mode = Mode::ConfirmReset;
                self.draw_confirm(None);
            }
            Hit::OtherCat => {
                self.select_companion();
                self.seen_revision = self.pet.revision();
                self.shown_header.clear();
                self.draw_header(false);
                self.draw_stats(false);
                if self.pet.sleeping() != self.shown_sleeping {
                    self.draw_button(2, false);
                }
                self.shown_sleeping = self.pet.sleeping();
                self.render_stage();
            }
            Hit::Options => {
                self.mode = Mode::Options;
                self.draw_options(None);
            }
            Hit::WiFi => {
                // The device runs setup, then the cat comes back; Options stays one tap away.
                self.request = Request::ConfigureWiFi;
                self.last_touch = millis();
                self.mode = Mode::Play;
                self.redraw_all();
            }
            Hit::Calibrate => {
                self.request = Request::RecalibrateTouch;
                self.last_touch = millis();
                self.draw_options(None);
            }
            Hit::AppDownload => {
                self.mode = Mode::AppDownload;
                self.draw_app_download();
            }
            Hit::Back => {
                if self.mode == Mode::AppDownload {
                    self.mode = Mode::Options;
                    self.draw_options(None);
                    return;
                }
                self.mode = Mode::Play;
                self.redraw_all();
            }
            Hit::PlayBtn => {
                self.mode = Mode::Games;
                self.draw_games(false);
            }
            Hit::Feed | Hit::Sleep => {
                let i = if hit == Hit::Feed { 0 } else { 2 };
                self.pressed_btn = i as i8;
                self.pressed_until = millis().wrapping_add(150);
                self.draw_button(i, true);
                let reaction = if i == 0 {
                    self.pet.feed()
                } else {
                    self.pet.toggle_sleep()
                };
                self.react(reaction);
                if hit == Hit::Sleep && self.pet.sleeping() {
                    self.fulfill_wish(Wish::Nap);
                }
            }
            Hit::Cat => self.pet_cat(),
            Hit::Yes => {
                if self.pet.reset() {
                    self.request = Request::ClearDeviceSettings;
                } else {
                    self.draw_confirm(Some("Could not save reset"));
                }
            }
            Hit::No => {
                self.mode = Mode::Options;
                self.draw_options(None);
            }
            Hit::None | Hit::Header => {}
        }
    }

    pub(super) fn react(&mut self, mut r: Reaction) {
        if r == Reaction::None || r == Reaction::FellAsleep {
            self.animation_mut().kind = Reaction::None;
            return;
        }
        if r == Reaction::Snore {
            r = Reaction::Purr; // sleeping cat: just some hearts
        }
        if r == self.animation().kind && r == Reaction::Purr {
            return; // keep the running heart animation
        }
        let now = millis();
        let cat_x = self.cat_x;
        if r == Reaction::Eat {
            self.perch_goal = false;
            self.social = Social::None;
            self.laser_pounce_mut().duration = 0;
        }
        let a = self.animation_mut();
        a.kind = r;
        a.at = now;
        a.duration = anim_length(r);
        if r == Reaction::Eat {
            a.meal_from = cat_x;
            a.bowl_x = if cat_x < (W / 2) as f32 { W - 52 } else { 52 };
            a.approach = 350 + (fabsf(cat_x - a.bowl_x as f32) * 12.0) as u32;
            a.duration += a.approach;
        }
    }

    // ----------------------------------------------------------------------
    // Backlight and LED
    // ----------------------------------------------------------------------

    pub(super) fn update_backlight(&mut self) {
        let idle = millis().wrapping_sub(self.last_touch);
        let stamp = time();
        let minute: i64 = if stamp >= CLOCK_SET {
            (stamp / 60) as i64
        } else {
            -1
        };
        if minute != self.backlight_clock_minute {
            let clock_was_set = self.backlight_local_minute >= 0;
            self.backlight_clock_minute = minute;
            self.backlight_local_minute = local_minute().map_or(-1, |m| m as i16);
            if self.mode == Mode::Backlight && clock_was_set != (self.backlight_local_minute >= 0) {
                self.draw_backlight(false, false);
            }
        }
        let b = self.backlight;
        let start = b.start as i16 * 30;
        let end = b.end as i16 * 30;
        let local = self.backlight_local_minute;
        let scheduled_night = b.enabled != 0
            && local >= 0
            && if start <= end {
                local >= start && local < end
            } else {
                local >= start || local < end
            };
        let level = if scheduled_night { b.night } else { b.day } as u32;
        self.active_brightness = ((level * 255 + 50) / 100) as u8;
        let mut target = self.active_brightness;
        if self.mode == Mode::Play {
            if self.pet.sleeping() && !self.room_light[self.room_cat as usize] {
                target = target.min(if idle < 10000 {
                    BRIGHTNESS_IDLE
                } else {
                    BRIGHTNESS_NIGHT
                });
            } else if idle >= IDLE_DIM_MS {
                target = target.min(BRIGHTNESS_IDLE);
            }
            if self.idle_clock_at != 0 {
                target = if self.idle_clock_exit_at != 0 {
                    self.active_brightness
                } else {
                    target.min(if self.pet.sleeping() { 38 } else { 70 })
                };
            }
        } else if self.mode == Mode::Backlight && self.backlight_preview >= 0 {
            let preview = if self.backlight_preview == 0 {
                b.day
            } else {
                b.night
            } as u32;
            target = ((preview * 255 + 50) / 100) as u8;
        }
        if target == self.brightness {
            return;
        }
        // Fade down one step at a time and brighten immediately.
        if target < self.brightness && millis().wrapping_sub(self.last_fade) < 8 {
            return;
        }
        self.last_fade = millis();
        self.brightness = if target > self.brightness {
            target
        } else {
            self.brightness - 1
        };
    }

    pub(super) fn update_led(&mut self) {
        self.led = self.pet.needs_attention() && millis() % 3000 < 80;
    }
}
