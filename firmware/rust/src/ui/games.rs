//! Minigames: Bug Hunt, Fish Catch, Mouse Maze, Toy Tidy, Yarn Rally, Treat Team.

use super::room::constrain;
use super::*;
use crate::math::cosf;

#[derive(Clone, Copy)]
pub(super) struct BoardGeometry {
    pub width: i32,
    pub height: i32,
    pub tile: i32,
    pub left: i32,
}

impl Bug {
    fn draw_x(&self, now: u32) -> i32 {
        self.x + lround(sinf(now.wrapping_sub(self.born) as f32 * 0.0035) * 11.0)
    }
}

fn rally_progress(ball: &RallyBall, now: u32) -> f32 {
    if ball.duration == 0 {
        return 0.0;
    }
    let elapsed = now.wrapping_sub(ball.flight_at) as i32;
    constrain(elapsed as f32 / ball.duration as f32, 0.0, 1.0)
}

impl Ui<'_> {
    fn spawn_bugs(&mut self, now: u32) {
        let mut live = 0;
        let mut slot = 0usize;
        for i in 0..3 {
            let bug = &mut self.bugs[i];
            if i as i32 != self.hunt_target && now.wrapping_sub(bug.born) >= 3500 {
                bug.live = false;
            }
            if bug.live {
                live += 1;
            } else {
                slot = i;
            }
        }
        let wave = now.wrapping_sub(self.hunt_start) % 5900;
        let limit = if (2100..3800).contains(&wave) { 3 } else if (850..4800).contains(&wave) { 2 } else { 1 };
        if live >= limit || (live != 0 && (now.wrapping_sub(self.next_bug_at) as i32) < 0) {
            return;
        }
        for _ in 0..14 {
            let x = random_range(30, W - 30);
            let y = random_range(FLOOR_Y - 18, FLOOR_Y - 5);
            if fabsf(x as f32 - self.hunt_cat_x) < 40.0 {
                continue;
            }
            let clear = !self.bugs.iter().any(|bug| bug.live && (x - bug.draw_x(now)).abs() < 40);
            if !clear {
                continue;
            }
            let bug = &mut self.bugs[slot];
            bug.x = x;
            bug.y = y;
            bug.born = now;
            bug.scale = 0.72 + random(3) as f32 * 0.20;
            bug.bee = random(3) == 0;
            bug.live = true;
            self.next_bug_at = now.wrapping_add(540);
            return;
        }
        self.next_bug_at = now.wrapping_add(180);
    }

    pub(super) fn target_bug(&mut self, x: i32, y: i32, now: u32) -> bool {
        if self.hunt_pounce.active() || now.wrapping_sub(self.hunt_start) >= HUNT_MS {
            return false;
        }
        let mut closest = 1.0f32;
        let mut target = -1;
        for (i, bug) in self.bugs.iter().enumerate() {
            if !bug.live {
                continue;
            }
            let dx = (x - bug.draw_x(now)) as f32 / (8.0 + 13.0 * bug.scale);
            let dy = (y - bug.y) as f32 / (8.0 + 10.0 * bug.scale);
            let distance = dx * dx + dy * dy;
            if distance <= closest {
                closest = distance;
                target = i as i32;
            }
        }
        if target < 0 {
            return false;
        }
        let bug = &mut self.bugs[target as usize];
        bug.x = bug.draw_x(now);
        let bug_x = bug.x;
        self.hunt_target = target;
        self.hunt_pounce = Pounce::new(self.hunt_cat_x, bug_x as f32, now, POUNCE_MS);
        true
    }

    fn reward_hunt(&mut self) {
        if self.hunt_paid {
            return;
        }
        self.hunt_paid = true;
        self.pet.reward_bug_hunt(self.caught);
        if self.caught != 0 {
            self.fulfill_wish(Wish::Play);
        }
    }

    pub(super) fn finish_hunt(&mut self) {
        self.reward_hunt();
        self.mode = Mode::Play;
        self.settle_play_reward(self.caught);
        self.redraw_all();
    }

    fn settle_play_reward(&mut self, score: u8) {
        if self.pet.play(score) == Reaction::Play {
            self.react(Reaction::Purr);
        }
    }

    pub(super) fn draw_games(&mut self, refused: bool) {
        self.present(0, 320, |ui, g| {
            g.fill_screen(BG);
            g.fill_rect(0, 0, W, HEADER_H, if refused { rgb(153, 63, 82) } else { HEADER_BG });
            g.set_font(if refused { Font::Font2 } else { Font::SansBold12 });
            g.set_text_datum(Datum::MiddleCenter);
            g.set_text_color(pal::WHITE);
            let title = if refused {
                let left = ui.grudge_until.wrapping_sub(millis()).wrapping_add(999) / 1000;
                text!(40, "Sulking, won't play for {}:{:02}", left / 60, left % 60)
            } else {
                text!(40, "Games")
            };
            g.draw_string(title.as_str(), W / 2, HEADER_H / 2);
            g.set_font(Font::SansBold12);
            let games = ["Bug Hunt", "Fish Catch", "Mouse Maze", "Toy Tidy", "Yarn Rally", "Treat Team"];
            let instructions = [
                "Tap bugs to pounce", "Catch fish. Dodge boots.", "Chase the mouse", "Push toys onto mats",
                "Take turns batting the yarn", "Swap lanes to match treats",
            ];
            for i in 0..GAME_COUNT as usize {
                let y = GAME_ROW_Y + i as i32 * GAME_ROW_GAP;
                g.fill_round_rect(14, y, W - 28, GAME_ROW_H, 8, HEADER_BG);
                g.set_font(Font::SansBold9);
                g.draw_string(games[i], W / 2, y + 10);
                g.set_font(Font::Font2);
                g.draw_string(if i >= 4 && !ui.pet.has_companion() { "Requires two cats" } else { instructions[i] }, W / 2, y + 24);
            }
            g.fill_round_rect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
            g.draw_string("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }

    pub(super) fn start_game(&mut self, game: Mode, now: u32) {
        self.pet.start_game(self.pet.selected());
        self.mode = game;
        self.down_hit = Hit::None;
        self.pressed_btn = -1;
        if game == Mode::YarnRally || game == Mode::TreatTeam {
            let partner = self.pet.partner(self.pet.selected());
            let other = if partner >= 0 { partner as u8 } else { (self.pet.selected() + 1) % self.pet.count() };
            self.pet.start_game(other);
            self.draw_header(true);
            self.draw_stats(true);
            self.draw_duo_buttons(DuoPhase::Ready);
            if game == Mode::YarnRally {
                self.rally = Rally { other, ..Rally::default() };
                self.draw_yarn_rally(now);
            } else {
                self.treats = TreatTeam { other, ..TreatTeam::default() };
                self.draw_treat_team(now);
            }
            return;
        }
        if game == Mode::Maze || game == Mode::ToyPuzzle {
            if game == Mode::Maze {
                let count = MAZES.len() as i32;
                self.maze_layout = if self.maze_layout < 0 {
                    random(count)
                } else {
                    (self.maze_layout as i32 + 1 + random(count - 1)) % count
                } as i8;
            } else {
                let count = TOY_PUZZLES.len() as i32;
                self.toy_layout = if self.toy_layout < 0 {
                    random(count)
                } else {
                    (self.toy_layout as i32 + 1 + random(count - 1)) % count
                } as i8;
            }
            self.board_mirror = random(2) != 0;
            self.start_board_game(now);
            return;
        }
        self.hunt_start = now;
        self.hunt_cat_x = if game == Mode::FishCatch { CAT_X as f32 } else { self.cat_x };
        self.hunt_pounce.duration = 0;
        self.hunt_target = -1;
        for bug in &mut self.bugs {
            bug.live = false;
        }
        self.next_bug_at = now;
        self.catch_at = 0;
        self.hunt_paid = false;
        self.caught = 0;
        self.falling = [FallingItem::default(); 4];
        self.fish_frame = now;
        self.next_drop = now;
        self.fish_target = CAT_X;
        self.fish_score = 0;
        self.fish_stun_until = 0;
        self.draw_header(true);
        self.draw_stats(true);
        self.draw_buttons();
        if game == Mode::BugHunt {
            self.draw_bug_hunt(now);
        } else {
            self.draw_fish_catch(now);
        }
    }

    pub(super) fn finish_fish_catch(&mut self) {
        if !self.hunt_paid {
            self.hunt_paid = true;
            self.pet.reward_fish_catch(self.fish_score);
        }
        if self.fish_score != 0 {
            self.fulfill_wish(Wish::Play);
        }
        self.mode = Mode::Play;
        self.settle_play_reward(self.fish_score);
        self.redraw_all();
    }

    fn fish_y(&self, item: &FallingItem, now: u32) -> i32 {
        let speed = 0.085 + 0.040 * item.born.wrapping_sub(self.hunt_start) as f32 / FISH_CATCH_MS as f32;
        34 + lround(now.wrapping_sub(item.born) as f32 * speed)
    }

    pub(super) fn draw_fish_catch(&mut self, now: u32) {
        let age = now.wrapping_sub(self.hunt_start);
        if age >= FISH_CATCH_MS + 2400 {
            self.finish_fish_catch();
            return;
        }
        let frame = now.wrapping_sub(self.fish_frame).min(70);
        self.fish_frame = now;
        let playing = age < FISH_CATCH_MS;
        let stunned = self.fish_stun_until != 0 && (now.wrapping_sub(self.fish_stun_until) as i32) < 0;
        let max_step = frame as f32 * if stunned { 0.032 } else { 0.17 };
        let dx = if playing { constrain(self.fish_target as f32 - self.hunt_cat_x, -max_step, max_step) } else { 0.0 };
        self.hunt_cat_x += dx;

        if playing && now.wrapping_sub(self.next_drop) as i32 >= 0 {
            for i in 0..self.falling.len() {
                if self.falling[i].born != 0 {
                    continue;
                }
                self.falling[i].born = now;
                self.falling[i].x = random_range(22, W - 22);
                self.falling[i].boot = age > 2800 && random(4) == 0;
                self.next_drop = now.wrapping_add(420.max(880 - (age / 52) as i32) as u32);
                break;
            }
        }
        for i in 0..self.falling.len() {
            let item = self.falling[i];
            if !playing || item.born == 0 {
                continue;
            }
            let y = self.fish_y(&item, now);
            if y >= FLOOR_Y - 28 && y <= FLOOR_Y - 9 && fabsf(self.hunt_cat_x - item.x as f32) < 19.0 {
                if item.boot {
                    self.fish_stun_until = now.wrapping_add(850);
                    if self.fish_score != 0 {
                        self.fish_score -= 1;
                    }
                } else {
                    self.fish_score += 1;
                }
                self.falling[i].born = 0;
            } else if y > FLOOR_Y + 7 {
                self.falling[i].born = 0;
            }
        }

        self.present(STAGE_Y, STAGE_H, |ui, g| {
            // Keep the center of the lake quiet so falling fish and boots stay visible.
            g.fill_screen(rgb(227, 241, 231));
            g.fill_ellipse(42, 52, 111, 23, rgb(149, 190, 172));
            g.fill_ellipse(196, 55, 118, 25, rgb(157, 197, 186));
            g.fill_ellipse(72, 58, 83, 18, rgb(111, 160, 144));
            g.fill_ellipse(200, 59, 68, 16, rgb(101, 150, 137));
            let mut x = 8;
            while x < W {
                let height = 8 + (x * 7) % 13;
                g.fill_triangle(x - 5, 62, x + 5, 62, x, 62 - height, rgb(78, 133, 113));
                x += 17;
            }
            let near_water = rgb(93, 164, 183);
            let far_water = rgb(166, 211, 213);
            let mut y = 62;
            while y < 160 {
                g.fill_rect(0, y, W, 7.min(160 - y), blend(far_water, near_water, (y - 62) as f32 / 98.0));
                y += 7;
            }
            for i in 0..15 {
                let x = 8 + (i * 53) % 207;
                let y = 68 + (i * 23) % 85;
                g.draw_fast_hline(x, y, 8 + i % 4 * 4, rgb(165, 211, 215));
            }
            for x in [10, 231] {
                g.fill_ellipse(x, 155, 13, 5, rgb(77, 132, 110));
                for i in -2i32..=2 {
                    let top = 128 + i.abs() * 5;
                    g.draw_line(x + i * 2, 158, x + i * 4, top, rgb(66, 122, 86));
                    if i % 2 == 0 {
                        g.fill_round_rect(x + i * 4 - 1, top - 3, 3, 7, 1, rgb(143, 105, 69));
                    }
                }
            }
            g.fill_round_rect(13, 151, W - 26, 6, 2, rgb(169, 204, 197));
            let seams = rgb(132, 91, 66);
            let boards = [rgb(205, 164, 118), rgb(217, 178, 132), rgb(197, 151, 107)];
            for row in 0..3 {
                let y = 156 + row * 15;
                g.fill_rect(0, y, W, 15, boards[row as usize]);
                g.draw_fast_hline(0, y, W, seams);
                let mut x = 37 + row * 21;
                while x < W {
                    g.draw_fast_vline(x, y, 15, seams);
                    g.draw_pixel(x + 3, y + 4, seams);
                    x += 74;
                }
            }
            g.fill_round_rect(15, 145, 7, 21, 2, seams);
            g.fill_round_rect(W - 22, 145, 7, 21, 2, seams);
            for item in &ui.falling {
                if !playing || item.born == 0 {
                    continue;
                }
                let y = ui.fish_y(item, now);
                if item.boot {
                    g.fill_round_rect(item.x - 5, y - 9, 10, 16, 2, rgb(99, 69, 60));
                    g.fill_round_rect(item.x - 12, y + 1, 17, 7, 3, rgb(99, 69, 60));
                    g.draw_fast_hline(item.x - 4, y - 6, 8, pal::WHITE);
                } else {
                    art::draw_fish(g, item.x, y, 10, rgb(44, 129, 174));
                }
            }

            let selected = ui.pet.selected();
            let mut pose = CatPose { scale: cat_scale(ui.pet.stage()), ..CatPose::default() };
            color_cat(&mut pose, ui.pet.coat(selected), ui.pet.features(selected));
            pose.outfit = ui.pet.outfit(selected) as u8;
            pose.mouth = if stunned { art::Mouth::Frown } else { art::Mouth::Smile };
            art::draw_cat_pose(g, lround(ui.hunt_cat_x), FLOOR_Y, &pose, 0.0, 0.0, 1.0f32.min(fabsf(dx) * 0.28),
                if dx < 0.0 { -1 } else { 1 }, ui.hunt_cat_x * 0.29, 0.0, false);
            g.set_font(Font::Font2);
            g.set_text_color(pal::INK);
            g.set_text_datum(Datum::MiddleCenter);
            let status = if playing {
                g.draw_string(if stunned { "Slowed!" } else { "Drag to move" }, W / 2, 11);
                text!(38, "{} fish   {} s", ui.fish_score, (FISH_CATCH_MS - age + 999) / 1000)
            } else {
                g.fill_round_rect(44, 5, W - 88, 35, 7, pal::PAPER);
                g.draw_string("Round finished", W / 2, 11);
                text!(38, "{} fish   +{} coins", ui.fish_score, Pet::game_coins(ui.fish_score, false))
            };
            g.draw_string(status.as_str(), W / 2, 27);
        });
    }

    fn duo_difficulty(&self) -> DuoDifficulty {
        self.duo_difficulty[(self.mode == Mode::TreatTeam) as usize]
    }

    fn press_duo_difficulty(&mut self, x: i32, y: i32) -> bool {
        if y < STAGE_Y + DUO_DIFFICULTY_Y || y >= STAGE_Y + DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H {
            return false;
        }
        for i in 0..3 {
            if x >= BTN_X[i] && x < BTN_X[i] + BTN_W {
                self.duo_difficulty[(self.mode == Mode::TreatTeam) as usize] =
                    [DuoDifficulty::Easy, DuoDifficulty::Normal, DuoDifficulty::Hard][i];
            }
        }
        true
    }

    fn draw_duo_difficulty(&self, g: &mut Gfx) {
        let labels = ["Easy", "Normal", "Hard"];
        g.set_font(Font::Font2);
        g.set_text_datum(Datum::MiddleCenter);
        g.set_text_color(pal::WHITE);
        for i in 0..3 {
            let color = if i == self.duo_difficulty() as usize { rgb(78, 119, 106) } else { HEADER_BG };
            g.fill_round_rect(BTN_X[i], DUO_DIFFICULTY_Y, BTN_W, DUO_DIFFICULTY_H, 6, color);
            g.draw_string(labels[i], BTN_X[i] + BTN_W / 2, DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H / 2);
        }
    }

    fn rally_ball_count(&self) -> usize {
        if self.duo_difficulty() == DuoDifficulty::Hard { 2 } else { 1 }
    }

    fn rally_flight_ms(&self) -> i32 {
        const OPENING: [i32; 3] = [1550, 1350, 1500];
        OPENING[self.duo_difficulty() as usize] - 7.min(self.rally.hits as i32) * 80
    }

    fn rally_hit_window(&self) -> f32 {
        const WINDOW: [f32; 3] = [0.58, 0.70, 0.73];
        WINDOW[self.duo_difficulty() as usize]
    }

    fn serve_rally_ball(&mut self, id: usize, right: bool, at: u32) {
        let duration = self.rally_flight_ms() as u16;
        let ball = &mut self.rally.balls[id];
        ball.right = right;
        ball.flight_at = at;
        ball.duration = duration;
        ball.from_x = RALLY_CONTACT_X[(!right) as usize];
        ball.from_y = RALLY_PAWS_Y;
    }

    fn update_yarn_rally(&mut self, now: u32) {
        let mut i = 0;
        while i < self.rally_ball_count() && self.rally.phase == DuoPhase::Playing {
            let ball = self.rally.balls[i];
            if rally_progress(&ball, now) >= 1.0 {
                self.rally.misses += 1;
                if self.rally.misses as i32 == RALLY_MISS_LIMIT {
                    self.rally.phase = DuoPhase::Lost;
                    self.draw_duo_buttons(self.rally.phase);
                } else {
                    self.serve_rally_ball(i, !ball.right, now.wrapping_add(700));
                }
            }
            i += 1;
        }
    }

    fn rally_ball_position(&self, id: usize, progress: f32) -> (i32, i32) {
        let ball = &self.rally.balls[id];
        let x = lround(ball.from_x as f32 + (RALLY_CONTACT_X[ball.right as usize] - ball.from_x) as f32 * progress);
        let y = lround(
            ball.from_y as f32 + (RALLY_PAWS_Y - ball.from_y) as f32 * progress
                - sinf(progress * PI) * if id != 0 { 66.0 } else { 36.0 },
        );
        (x, y)
    }

    fn draw_duo_buttons(&mut self, phase: DuoPhase) {
        self.present_band(STAGE_Y + STAGE_H, 320, |_, g| {
            g.fill_screen(BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold9);
            g.set_text_color(pal::WHITE);
            g.fill_round_rect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
            g.fill_round_rect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
            let label = match phase {
                DuoPhase::Ready => "Start",
                DuoPhase::Playing => "Retry",
                _ => "Setup",
            };
            g.draw_string(label, 63, BACK_ROW_Y + OPTION_ROW_H / 2);
            g.draw_string("Exit", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }

    pub(super) fn press_yarn_rally(&mut self, x: i32, y: i32, now: u32) {
        if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
            if (128..226).contains(&x) {
                self.mode = Mode::Play;
                self.redraw_all();
            } else if (14..112).contains(&x) {
                let finished = self.rally.phase == DuoPhase::Won || self.rally.phase == DuoPhase::Lost;
                self.rally = Rally { other: self.rally.other, ..Rally::default() };
                if !finished {
                    self.rally.phase = DuoPhase::Playing;
                    self.serve_rally_ball(0, true, now.wrapping_add(600));
                    if self.rally_ball_count() == 2 {
                        self.serve_rally_ball(1, false, now.wrapping_add(1090));
                    }
                }
                self.draw_duo_buttons(self.rally.phase);
                self.draw_yarn_rally(now);
            }
            return;
        }
        if y < STAGE_Y + 42 || y >= STAGE_Y + STAGE_H {
            return;
        }
        if self.rally.phase == DuoPhase::Ready {
            if !self.press_duo_difficulty(x, y) && x >= W / 2 {
                loop {
                    self.rally.other = (self.rally.other + 1) % self.pet.count();
                    if self.rally.other != self.pet.selected() {
                        break;
                    }
                }
            }
            self.draw_yarn_rally(now);
            return;
        }
        self.update_yarn_rally(now);
        if self.rally.phase != DuoPhase::Playing {
            return;
        }
        let right = x >= W / 2;
        let mut chosen = None;
        let mut least_time = u32::MAX;
        for i in 0..self.rally_ball_count() {
            let ball = &self.rally.balls[i];
            let progress = rally_progress(ball, now);
            if ball.right != right || progress < self.rally_hit_window() || progress >= 1.0 {
                continue;
            }
            let remaining = ball.flight_at.wrapping_add(ball.duration as u32).wrapping_sub(now);
            if remaining >= least_time {
                continue;
            }
            chosen = Some(i);
            least_time = remaining;
        }
        let Some(chosen) = chosen else { return };
        let (fx, fy) = self.rally_ball_position(chosen, rally_progress(&self.rally.balls[chosen], now));
        let duration = {
            self.rally.hits += 1;
            self.rally_flight_ms() as u16
        };
        let ball = &mut self.rally.balls[chosen];
        ball.from_x = fx;
        ball.from_y = fy;
        ball.flight_at = now;
        ball.right = !right;
        ball.duration = duration;
        self.rally.hit_at[right as usize] = now;
        if self.rally.hits as i32 == RALLY_GOAL {
            self.rally.phase = DuoPhase::Won;
            self.pet.reward_duo_game(self.rally.other);
            self.fulfill_play_with_cat(self.rally.other);
            self.draw_duo_buttons(self.rally.phase);
        }
        self.draw_yarn_rally(now);
    }

    pub(super) fn draw_yarn_rally(&mut self, now: u32) {
        self.update_yarn_rally(now);
        let playing = self.rally.phase == DuoPhase::Playing;
        let mut target = [false; 2];
        let mut waiting = playing;
        if playing {
            for i in 0..self.rally_ball_count() {
                let ball = &self.rally.balls[i];
                if (now.wrapping_sub(ball.flight_at) as i32) < 0 {
                    continue;
                }
                waiting = false;
                target[ball.right as usize] |= rally_progress(ball, now) >= self.rally_hit_window();
            }
        }
        self.present(STAGE_Y, STAGE_H, |ui, g| {
            let wall = rgb(215, 226, 216);
            let floor = rgb(215, 179, 139);
            let stripe = rgb(161, 112, 106);
            let carpet = rgb(106, 141, 149);
            g.fill_screen(wall);
            g.fill_rect(0, 112, W, STAGE_H - 112, floor);
            g.fill_rect(0, 106, W, 6, rgb(172, 152, 136));
            let mut y = 116;
            while y < STAGE_H {
                g.draw_fast_hline(0, y, W, rgb(182, 143, 113));
                let mut x = 19 + (y * 7) % 49;
                while x < W {
                    g.draw_fast_vline(x, y, 15, rgb(182, 143, 113));
                    x += 58;
                }
                y += 15;
            }
            g.fill_round_rect(19, 133, W - 38, 45, 14, shade(carpet));
            g.fill_round_rect(19, 130, W - 38, 43, 14, carpet);
            g.draw_round_rect(24, 135, W - 48, 33, 10, rgb(185, 204, 195));
            for i in 0..2 {
                let right = i == 1;
                let hit_at = ui.rally.hit_at[i];
                let swat = hit_at != 0 && now.wrapping_sub(hit_at) < 260;
                let x = if right { W - 51 } else { 51 };
                let y = 153;
                let cat = if right { ui.rally.other } else { ui.pet.selected() };
                let mat = if right { stripe } else { rgb(78, 121, 154) };
                g.fill_ellipse(x, y + 6, 31, 9, if target[i] { pal::YELLOW } else { mat });
                g.draw_ellipse(x, y + 6, 27, 6, pal::PAPER);
                let mut pose = CatPose { scale: 0.46, outfit: ui.pet.outfit(cat) as u8, ..CatPose::default() };
                color_cat(&mut pose, ui.pet.coat(cat), ui.pet.features(cat));
                let hop = if swat { sinf(now.wrapping_sub(hit_at) as f32 * PI / 260.0) } else { 0.0 };
                art::draw_cat_pose(g, x, y - lround(hop * 12.0), &pose, 0.0, 0.0, hop * 0.5, if right { -1 } else { 1 }, 0.0, hop, false);
                g.set_font(Font::Font2);
                g.set_text_datum(Datum::MiddleCenter);
                g.set_text_color(pal::INK);
                g.draw_string(ui.pet.name(cat), x, 184);
                if target[i] {
                    g.fill_round_rect(x - 25, 61, 50, 21, 5, pal::YELLOW);
                    g.draw_string("Tap!", x, 71);
                }
            }
            if playing {
                for i in 0..ui.rally_ball_count() {
                    let ball = &ui.rally.balls[i];
                    if (now.wrapping_sub(ball.flight_at) as i32) < 0 {
                        continue;
                    }
                    let (x, y) = ui.rally_ball_position(i, rally_progress(ball, now));
                    g.fill_ellipse(x, 148, 7, 2, rgb(81, 120, 132));
                    art::draw_ball(g, x, y, 8, if i != 0 { rgb(88, 147, 207) } else { rgb(211, 94, 123) });
                }
            } else if ui.rally.phase == DuoPhase::Ready || ui.rally.phase == DuoPhase::Won {
                art::draw_ball(g, W / 2, 127, 8, rgb(211, 94, 123));
            }
            for i in 0..2 {
                let hit_at = ui.rally.hit_at[i];
                if hit_at == 0 || now.wrapping_sub(hit_at) >= 260 {
                    continue;
                }
                let x = RALLY_CONTACT_X[i];
                let size = 3 + (now.wrapping_sub(hit_at) / 55) as i32;
                g.draw_fast_vline(x, RALLY_PAWS_Y - 19 - size, size, pal::YELLOW);
                g.draw_line(x + 4, RALLY_PAWS_Y - 18, x + 7 + size, RALLY_PAWS_Y - 20 - size, pal::YELLOW);
            }

            g.fill_round_rect(27, 3, W - 54, 38, 8, pal::PAPER);
            g.set_font(Font::SansBold9);
            g.set_text_color(pal::INK);
            g.set_text_datum(Datum::MiddleCenter);
            let title = match ui.rally.phase {
                DuoPhase::Won => "Rally won! +4 coins",
                DuoPhase::Lost => "Rally over",
                _ if waiting && ui.rally.misses != 0 => "Missed. New serve",
                _ => "Yarn Rally",
            };
            g.draw_string(title, W / 2, 14);
            g.set_font(Font::Font0);
            if ui.rally.phase == DuoPhase::Ready {
                g.draw_string("Tap right cat to switch", W / 2, 31);
                ui.draw_duo_difficulty(g);
            } else {
                let guide = text!(32, "Returns {}/{}   Misses {}/{}", ui.rally.hits, RALLY_GOAL, ui.rally.misses, RALLY_MISS_LIMIT);
                g.draw_string(guide.as_str(), W / 2, 31);
            }
        });
    }

    fn treat_fall_ms(&self) -> i32 {
        const OPENING: [i32; 3] = [1470, 1330, 1210];
        OPENING[self.duo_difficulty() as usize] - 9.min(self.treats.wave as i32) * 65
    }

    fn serve_treats(&mut self, now: u32) {
        let difficulty = self.duo_difficulty();
        let t = &self.treats;
        let room_for_two = (t.caught as i32) + 1 < TREAT_GOAL && (t.missed as i32) + 1 < TREAT_MISS_LIMIT;
        let pair = room_for_two
            && (difficulty == DuoDifficulty::Hard
                || if difficulty == DuoDifficulty::Normal { t.wave % 2 == 1 } else { t.wave % 3 == 2 });
        let first = random(2) as u8;
        self.treats.first_lane = first;
        self.treats.lanes = if pair { 3 } else { 1 << first };
        self.treats.drop_at[first as usize] = now.wrapping_add(420);
        let stagger = match difficulty {
            DuoDifficulty::Hard => 240,
            DuoDifficulty::Normal => 390,
            DuoDifficulty::Easy => 0,
        };
        self.treats.drop_at[(first == 0) as usize] = now.wrapping_add(420 + stagger);
        if pair && difficulty != DuoDifficulty::Easy && (difficulty == DuoDifficulty::Hard || random(2) != 0) {
            // Identical treats require the matching cat to cross after the first catch.
            self.treats.chicken = if random(2) != 0 { 3 } else { 0 };
        } else {
            self.treats.chicken = if pair {
                1 << random(2)
            } else if random(2) != 0 {
                self.treats.lanes
            } else {
                0
            };
        }
    }

    fn update_treat_team(&mut self, now: u32) {
        if self.treats.phase != DuoPhase::Playing {
            return;
        }
        let fall = self.treat_fall_ms();
        let chicken_lane: u8 = if self.treats.swapped { 1 } else { 2 };
        let first = self.treats.first_lane as usize;
        for lane in [first, (first == 0) as usize] {
            let t = &mut self.treats;
            let bit = 1u8 << lane;
            if t.lanes & bit == 0 || (now.wrapping_sub(t.drop_at[lane]) as i32) < fall {
                continue;
            }
            let landed = t.drop_at[lane].wrapping_add(fall as u32);
            let reached = !t.swapping || landed.wrapping_sub(t.swap_at) >= TREAT_SWAP_MS;
            let matched = reached && (t.chicken ^ chicken_lane) & bit == 0;
            t.lanes &= !bit;
            t.caught_lanes &= !bit;
            t.resolved_at[lane] = now;
            if matched {
                t.caught_lanes |= bit;
                t.caught += 1;
            } else {
                t.missed += 1;
            }
        }
        if self.treats.caught as i32 >= TREAT_GOAL {
            self.treats.phase = DuoPhase::Won;
            self.pet.reward_duo_game(self.treats.other);
            self.fulfill_play_with_cat(self.treats.other);
            self.draw_duo_buttons(self.treats.phase);
        } else if self.treats.missed as i32 >= TREAT_MISS_LIMIT {
            self.treats.phase = DuoPhase::Lost;
            self.draw_duo_buttons(self.treats.phase);
        } else if self.treats.lanes == 0 {
            self.treats.wave += 1;
            self.serve_treats(now);
        }
    }

    pub(super) fn press_treat_team(&mut self, x: i32, y: i32, now: u32) {
        if y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H {
            if (128..226).contains(&x) {
                self.mode = Mode::Play;
                self.redraw_all();
            } else if (14..112).contains(&x) {
                let finished = self.treats.phase == DuoPhase::Won || self.treats.phase == DuoPhase::Lost;
                self.treats = TreatTeam { other: self.treats.other, ..TreatTeam::default() };
                if !finished {
                    self.treats.phase = DuoPhase::Playing;
                    self.serve_treats(now);
                }
                self.draw_duo_buttons(self.treats.phase);
                self.draw_treat_team(now);
            }
            return;
        }
        if y < STAGE_Y + 42 || y >= STAGE_Y + STAGE_H {
            return;
        }
        if self.treats.phase == DuoPhase::Ready {
            if !self.press_duo_difficulty(x, y) && x >= W / 2 {
                loop {
                    self.treats.other = (self.treats.other + 1) % self.pet.count();
                    if self.treats.other != self.pet.selected() {
                        break;
                    }
                }
            }
            self.draw_treat_team(now);
            return;
        }
        self.update_treat_team(now);
        if self.treats.phase == DuoPhase::Playing
            && (!self.treats.swapping || now.wrapping_sub(self.treats.swap_at) >= TREAT_SWAP_MS)
        {
            self.treats.swapped = !self.treats.swapped;
            self.treats.swapping = true;
            self.treats.swap_at = now;
        }
        self.draw_treat_team(now);
    }

    pub(super) fn draw_treat_team(&mut self, now: u32) {
        self.update_treat_team(now);
        self.present(STAGE_Y, STAGE_H, |ui, g| {
            let treat = |g: &mut Gfx, x: i32, y: i32, chicken: bool, size: i32| {
                if chicken {
                    art::wide_line(g, x - size / 2, y + 2, x - size, y + size / 2, 3.0, pal::PAPER);
                    g.fill_circle(x - size, y + size / 2 - 1, 2, pal::PAPER);
                    g.fill_circle(x - size + 1, y + size / 2 + 2, 2, pal::PAPER);
                    g.fill_ellipse(x + 1, y - 1, size - 1, size / 2 + 1, rgb(177, 92, 48));
                    g.fill_ellipse(x + 2, y - 2, size - 2, size / 2, rgb(232, 154, 74));
                } else {
                    art::draw_fish(g, x, y, size, rgb(50, 127, 176));
                }
            };
            let t = &ui.treats;
            g.fill_screen(rgb(243, 225, 196));
            g.fill_rect(0, 124, W, STAGE_H - 124, rgb(191, 150, 129));
            for x in TREAT_LANES_X {
                // Keep falling treats clear against the two softly shaded chutes.
                g.fill_round_rect(x - 39, 39, 78, 93, 14, rgb(226, 198, 165));
                g.fill_round_rect(x - 33, 42, 66, 91, 12, rgb(249, 235, 209));
                g.draw_fast_vline(x - 27, 54, 67, rgb(230, 204, 173));
                g.draw_fast_vline(x + 26, 54, 67, rgb(230, 204, 173));
                g.fill_round_rect(x - 41, TREAT_LINE_Y + 5, 82, 12, 4, rgb(150, 105, 92));
                g.draw_fast_hline(x - 34, TREAT_LINE_Y + 6, 68, rgb(215, 176, 137));
                g.fill_ellipse(x, 168, 34, 8, rgb(149, 118, 111));
            }
            let mut y = 145;
            while y < STAGE_H {
                g.draw_fast_hline(0, y, W, rgb(170, 129, 115));
                g.draw_fast_vline(if y % 2 != 0 { 118 } else { 121 }, y, 17, rgb(170, 129, 115));
                y += 17;
            }

            if t.phase == DuoPhase::Playing {
                let fall = ui.treat_fall_ms();
                for lane in 0..2 {
                    let elapsed = now.wrapping_sub(t.drop_at[lane]) as i32;
                    if t.lanes & (1 << lane) == 0 || elapsed < 0 {
                        continue;
                    }
                    let y = 48 + lround(((TREAT_LINE_Y - 48) * elapsed) as f32 / fall as f32);
                    treat(g, TREAT_LANES_X[lane], y, t.chicken & (1 << lane) != 0, 10);
                }
            }
            let mv = if t.swapping { 1.0f32.min(now.wrapping_sub(t.swap_at) as f32 / TREAT_SWAP_MS as f32) } else { 1.0 };
            let glide = ease(mv);
            for cat in 0..2usize {
                let lane = cat ^ t.swapped as usize;
                let from = TREAT_LANES_X[(lane == 0) as usize];
                let to = TREAT_LANES_X[lane];
                let x = lround(from as f32 + (to - from) as f32 * glide);
                let hop = sinf(mv * PI);
                let floor = 164 - lround(hop * if cat != 0 { 6.0 } else { 17.0 });
                let id = if cat != 0 { t.other } else { ui.pet.selected() };
                let mut pose = CatPose::default();
                color_cat(&mut pose, ui.pet.coat(id), ui.pet.features(id));
                pose.scale = 0.43;
                pose.outfit = ui.pet.outfit(id) as u8;
                art::draw_cat_pose(g, x, floor, &pose, 0.0, 0.0, hop * 0.45, if lane != 0 { -1 } else { 1 }, mv * 2.0 * PI, 0.0, false);
                g.fill_round_rect(x - 13, floor + 2, 26, 16, 5, if cat != 0 { rgb(242, 209, 152) } else { rgb(192, 220, 232) });
                treat(g, x, floor + 10, cat != 0, 6);
                g.set_font(Font::Font0);
                g.set_text_datum(Datum::MiddleCenter);
                g.set_text_color(pal::INK);
                g.draw_string(ui.pet.name(id), x, floor + 25);
            }
            g.set_font(Font::Font2);
            g.set_text_datum(Datum::MiddleCenter);
            for lane in 0..2 {
                if t.resolved_at[lane] == 0 || now.wrapping_sub(t.resolved_at[lane]) >= 315 {
                    continue;
                }
                let caught = t.caught_lanes & (1 << lane) != 0;
                let x = TREAT_LANES_X[lane];
                g.fill_round_rect(x - 24, 96, 48, 20, 5, if caught { rgb(183, 222, 155) } else { rgb(236, 172, 159) });
                g.set_text_color(pal::INK);
                g.draw_string(if caught { "Yum!" } else { "Miss" }, x, 106);
            }

            g.fill_round_rect(28, 2, W - 56, 39, 8, pal::PAPER);
            g.set_font(Font::SansBold9);
            g.set_text_color(pal::INK);
            g.set_text_datum(Datum::MiddleCenter);
            let title = match t.phase {
                DuoPhase::Won => "All fed! +4 coins",
                DuoPhase::Lost => "Kitchen closed",
                _ => "Treat Team",
            };
            g.draw_string(title, W / 2, 14);
            g.set_font(Font::Font0);
            if t.phase == DuoPhase::Ready {
                g.draw_string("Tap right cat to switch", W / 2, 31);
                ui.draw_duo_difficulty(g);
            } else if t.phase == DuoPhase::Playing && t.wave == 0 && t.caught == 0 && t.missed == 0 {
                g.draw_string("Tap to swap lanes", W / 2, 31);
            } else {
                let guide = text!(36, "Caught {}/{}   Misses {}/{}", t.caught, TREAT_GOAL, t.missed, TREAT_MISS_LIMIT);
                g.draw_string(guide.as_str(), W / 2, 31);
            }
        });
    }

    pub(super) fn board_geometry(&self) -> BoardGeometry {
        if self.mode == Mode::Maze {
            return BoardGeometry { width: MAZE_W as i32, height: MAZE_H as i32, tile: 14, left: (W - MAZE_W as i32 * 14) / 2 };
        }
        BoardGeometry { width: BOARD_W, height: BOARD_H, tile: TILE, left: BOARD_X }
    }

    pub(super) fn board_step_ms(&self) -> u32 {
        if self.mode == Mode::Maze && self.mouse_run_length != 0 { 280 } else { BOARD_STEP_MS }
    }

    pub(super) fn start_board_game(&mut self, now: u32) {
        let grid = self.board_geometry();
        let puzzle = self.mode == Mode::ToyPuzzle;
        let layout: &[&str] = if puzzle {
            &TOY_PUZZLES[self.toy_layout as usize]
        } else {
            &MAZES[self.maze_layout as usize]
        };
        self.maze_seen = [[false; MAZE_W]; MAZE_H];
        self.mouse_tile = -1;
        self.mouse_run_length = 0;
        self.mouse_bursts = 0;
        self.toy_rolling_to = -1;
        self.toy_hold_stopped = false;
        for y in 0..grid.height {
            for x in 0..grid.width {
                let source = if self.board_mirror { grid.width - 1 - x } else { x };
                let mut tile = layout[y as usize].as_bytes()[source as usize];
                if tile == b'@' {
                    self.board_cat = (y * grid.width + x) as i16;
                    tile = b' ';
                }
                if self.mode == Mode::Maze && tile == b'G' {
                    self.mouse_tile = (y * grid.width + x) as i16;
                }
                self.board[y as usize][x as usize] = tile;
            }
        }
        self.board_from = self.board_cat;
        self.board_move_at = now.wrapping_sub(BOARD_STEP_MS);
        self.board_complete_at = 0;
        self.board_blocked_until = 0;
        self.board_opened_at = now;
        self.toy_undo_count = 0;
        self.queued_tile = -1;
        self.draw_header(true);
        self.draw_stats(true);
        self.present_band(STAGE_Y + STAGE_H, 320, |_, g| {
            g.fill_screen(BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold9);
            g.set_text_color(pal::WHITE);
            if !puzzle {
                g.set_font(Font::Font2);
            }
            let labels = [if puzzle { "Undo" } else { "Restart" }, if puzzle { "Restart" } else { "New maze" }, "Exit"];
            for i in 0..3 {
                g.fill_round_rect(BTN_X[i], BACK_ROW_Y, BTN_W, OPTION_ROW_H, 8, HEADER_BG);
                g.draw_string(labels[i], BTN_X[i] + BTN_W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
            }
        });
        self.draw_board_game(now);
    }

    pub(super) fn move_board_cat(&mut self, x: i32, y: i32, now: u32) {
        let grid = self.board_geometry();
        if self.board_complete_at != 0
            || (self.mode == Mode::ToyPuzzle && self.toy_hold_stopped)
            || x < grid.left
            || y < BOARD_Y
            || x >= grid.left + grid.width * grid.tile
            || y >= BOARD_Y + grid.height * grid.tile
        {
            return;
        }
        let tap_x = (x - grid.left) / grid.tile;
        let tap_y = (y - BOARD_Y) / grid.tile;
        let cat_x = self.board_cat as i32 % grid.width;
        let cat_y = self.board_cat as i32 / grid.width;
        let gap_x = tap_x - cat_x;
        let gap_y = tap_y - cat_y;
        let puzzle = self.mode == Mode::ToyPuzzle;
        if (gap_x != 0 && gap_y != 0) || (gap_x == 0 && gap_y == 0) {
            return;
        }
        if now.wrapping_sub(self.board_move_at) < self.board_step_ms() {
            self.queued_tile = (tap_y * grid.width + tap_x) as i16;
            return;
        }
        let dx = gap_x.signum();
        let dy = gap_y.signum();
        let tx = cat_x + dx;
        let ty = cat_y + dy;
        let next = self.board[ty as usize][tx as usize];
        if next == b'#' {
            return;
        }
        let pushes = puzzle && (next == b'B' || next == b'*');
        let bx = tx + dx;
        let by = ty + dy;
        if pushes
            && (bx < 0
                || bx >= grid.width
                || by < 0
                || by >= grid.height
                || (self.board[by as usize][bx as usize] != b'.' && self.board[by as usize][bx as usize] != b' '))
        {
            if self.board_blocked_until == 0 {
                self.board_blocked_until = now.wrapping_add(1000);
            }
            return;
        }
        if puzzle {
            let capacity = self.toy_undo.len();
            if self.toy_undo_count as usize == capacity {
                self.toy_undo.copy_within(1.., 0);
                self.toy_undo_count -= 1;
            }
            self.toy_undo[self.toy_undo_count as usize] = ToyMove { cat: self.board_cat as i8, pushed: pushes };
            self.toy_undo_count += 1;
        }
        self.toy_rolling_to = -1;
        let mut next = next;
        if pushes {
            let beyond = &mut self.board[by as usize][bx as usize];
            *beyond = if *beyond == b'.' { b'*' } else { b'B' };
            let stopped = *beyond == b'*';
            next = if next == b'*' { b'.' } else { b' ' };
            self.board[ty as usize][tx as usize] = next;
            self.toy_rolling_to = (by * grid.width + bx) as i8;
            self.toy_hold_stopped = stopped;
        }
        self.board_blocked_until = 0;
        self.queued_tile = -1;
        self.board_from = self.board_cat;
        self.board_cat = (ty * grid.width + tx) as i16;
        self.board_move_at = now;
        let mut won = next == b'G';
        self.mouse_run_length = 0;
        if self.mode == Mode::Maze && !won {
            self.flee_mouse();
        }
        if puzzle {
            won = true;
            for y in 0..grid.height as usize {
                for x in 0..grid.width as usize {
                    if self.board[y][x] == b'B' {
                        won = false;
                    }
                }
            }
        }
        if won {
            self.board_complete_at = now;
            self.pet.reward_board_game(puzzle);
            self.settle_play_reward(3);
            self.fulfill_wish(Wish::Play);
        }
    }

    fn maze_light(&self, x: i32, y: i32, cat: i32) -> u8 {
        let cx = cat % MAZE_W as i32;
        let cy = cat / MAZE_W as i32;
        let dx = x - cx;
        let dy = y - cy;
        let distance = dx.abs() + dy.abs();
        if distance <= 1 {
            return (3 - distance) as u8;
        }
        if distance != 2 {
            return 0;
        }
        if (dx != 0 && self.board[cy as usize][(cx + dx.signum()) as usize] != b'#')
            || (dy != 0 && self.board[(cy + dy.signum()) as usize][cx as usize] != b'#')
        {
            return 1;
        }
        0
    }

    fn flee_mouse(&mut self) {
        let mw = MAZE_W as i32;
        if self.mouse_bursts >= 3
            || self.mouse_tile < 0
            || self.maze_light(self.mouse_tile as i32 % mw, self.mouse_tile as i32 / mw, self.board_cat as i32) == 0
        {
            return;
        }
        let directions = [1, mw, -1, -mw];
        let cat_x = self.board_cat as i32 % mw;
        let cat_y = self.board_cat as i32 / mw;
        self.mouse_run[0] = self.mouse_tile;
        for step in 1..self.mouse_run.len() {
            let current = self.mouse_run[step - 1] as i32;
            let distance = (current % mw - cat_x).abs() + (current / mw - cat_y).abs();
            let first = random(4);
            let mut next = -1;
            for i in 0..4 {
                let candidate = current + directions[((first + i) % 4) as usize];
                if self.board[(candidate / mw) as usize][(candidate % mw) as usize] != b' ' || candidate == self.board_cat as i32 {
                    continue;
                }
                if step > 1 && candidate == self.mouse_run[step - 2] as i32 {
                    continue;
                }
                if step == 1 && (candidate % mw - cat_x).abs() + (candidate / mw - cat_y).abs() <= distance {
                    continue;
                }
                next = candidate;
                break;
            }
            if next < 0 {
                break;
            }
            self.mouse_run[step] = next as i16;
            self.mouse_run_length = step as u8;
        }
        if self.mouse_run_length == 0 {
            // A cornered mouse stays put until the cat can catch it.
            self.mouse_bursts = 3;
            return;
        }
        let tile = self.mouse_tile as i32;
        self.board[(tile / mw) as usize][(tile % mw) as usize] = b' ';
        self.mouse_tile = self.mouse_run[self.mouse_run_length as usize];
        let tile = self.mouse_tile as i32;
        self.board[(tile / mw) as usize][(tile % mw) as usize] = b'G';
        self.mouse_bursts += 1;
    }

    pub(super) fn draw_board_game(&mut self, now: u32) {
        let grid = self.board_geometry();
        let puzzle = self.mode == Mode::ToyPuzzle;
        if self.board_complete_at != 0 && now.wrapping_sub(self.board_complete_at) >= 2400 {
            self.mode = Mode::Play;
            self.redraw_all();
            return;
        }
        // Tiles the cat lights stay remembered; worked out once, not per strip.
        if self.mode == Mode::Maze {
            for y in 1..grid.height - 1 {
                for x in 1..grid.width - 1 {
                    if self.maze_light(x, y, self.board_from as i32) != 0 || self.maze_light(x, y, self.board_cat as i32) != 0 {
                        self.maze_seen[y as usize][x as usize] = true;
                    }
                }
            }
        }
        self.present(STAGE_Y, STAGE_H, |ui, g| ui.draw_board_frame(g, grid, puzzle, now));
    }

    fn draw_board_frame(&self, g: &mut Gfx, grid: BoardGeometry, puzzle: bool, now: u32) {
        let maze = self.mode == Mode::Maze;
        let floor = if puzzle { rgb(227, 194, 158) } else { rgb(223, 211, 161) };
        let fog = rgb(19, 26, 43);
        let backdrop = if puzzle { rgb(206, 185, 158) } else { rgb(71, 88, 114) };
        let border = if puzzle { rgb(116, 84, 97) } else { rgb(35, 47, 68) };
        let mut y = 0;
        while y < STAGE_H {
            g.fill_rect(0, y, W, 8, blend(blend(backdrop, pal::PAPER, 0.45), backdrop, y as f32 / STAGE_H as f32));
            y += 8;
        }
        if puzzle {
            let mut y = 14;
            while y < STAGE_H {
                g.draw_fast_hline(0, y, W, rgb(216, 176, 142));
                let mut x = 11 + y % 19;
                while x < W {
                    g.draw_fast_vline(x, y, 18, rgb(225, 187, 153));
                    x += 43;
                }
                y += 18;
            }
        }
        let board_width = grid.width * grid.tile;
        let board_height = grid.height * grid.tile;
        g.fill_round_rect(grid.left - 6, BOARD_Y - 2, board_width + 12, board_height + 7, 6, shade(border));
        g.fill_round_rect(grid.left - 5, BOARD_Y - 4, board_width + 10, board_height + 8, 5, border);
        g.draw_round_rect(grid.left - 3, BOARD_Y - 2, board_width + 6, board_height + 4, 4, backdrop);
        {
            // The blocked perimeter remains part of the board, but draws as one continuous frame.
            let rim = if maze { rgb(48, 62, 85) } else { rgb(148, 106, 95) };
            let trim = if maze { rgb(86, 103, 123) } else { rgb(202, 157, 119) };
            g.fill_round_rect(grid.left, BOARD_Y, board_width, board_height, 5, rim);
            let inset = grid.tile - 2;
            let inner_width = board_width - 2 * inset;
            let inner_height = board_height - 2 * inset;
            g.draw_rect(grid.left + inset, BOARD_Y + inset, inner_width, inner_height, shade(rim));
            g.draw_fast_hline(grid.left + inset, BOARD_Y + inset, inner_width, trim);
            g.draw_fast_vline(grid.left + inset, BOARD_Y + inset, inner_height, trim);
        }
        g.fill_round_rect(19, 2, W - 38, 29, 8, if maze { rgb(37, 48, 68) } else { pal::PAPER });
        let draw_toy = |g: &mut Gfx, x: i32, y: i32, parked: bool, turn: f32| {
            let yarn = if parked { rgb(230, 163, 76) } else { rgb(206, 92, 116) };
            g.fill_ellipse(x + 1, y + 6, 8, 3, rgb(116, 87, 110));
            g.fill_circle(x, y - 1, 7, shade(yarn));
            g.fill_circle(x - 1, y - 2, 6, yarn);
            for band in [-3, 0, 3] {
                let bend = lround(sinf(turn) * 3.0);
                g.draw_line(x - 4, y + band + bend, x + 3, y + band - bend - 2, blend(yarn, pal::PAPER, 0.5));
            }
            g.draw_line(x + 5, y + 2, x + 8, y + 4, yarn);
            g.draw_pixel(x + 9, y + 3, yarn);
        };
        let step = 1.0f32.min(now.wrapping_sub(self.board_move_at) as f32 / BOARD_STEP_MS as f32);
        let glide = ease(step);
        let run_progress = 1.0f32.min(now.wrapping_sub(self.board_move_at) as f32 / self.board_step_ms() as f32);
        let from_x = self.board_from as i32 % grid.width;
        let to_x = self.board_cat as i32 % grid.width;
        let from_y = self.board_from as i32 / grid.width;
        let to_y = self.board_cat as i32 / grid.width;
        let mut on_mats = 0;
        let mut stranded = false;
        let board = &self.board;
        let wall_at = |x: i32, y: i32| x >= 0 && y >= 0 && x < grid.width && y < grid.height && board[y as usize][x as usize] == b'#';
        for y in 0..grid.height {
            for x in 0..grid.width {
                if x == 0 || y == 0 || x == grid.width - 1 || y == grid.height - 1 {
                    continue;
                }
                let left = grid.left + x * grid.tile;
                let top = BOARD_Y + y * grid.tile;
                let cx = left + grid.tile / 2;
                let cy = top + grid.tile / 2;
                let tile = board[y as usize][x as usize];
                if maze {
                    let before = self.maze_light(x, y, self.board_from as i32);
                    let after = self.maze_light(x, y, self.board_cat as i32);
                    if !self.maze_seen[y as usize][x as usize] {
                        g.fill_rect(left, top, grid.tile, grid.tile, fog);
                        continue;
                    }
                    let light = (before as f32 + (after as i32 - before as i32) as f32 * glide) / 3.0;
                    let path = blend(rgb(63, 72, 92), rgb(172, 169, 150), light);
                    g.fill_rect(left, top, grid.tile, grid.tile, path);
                    if tile == b'#' {
                        let west = x > 1 && wall_at(x - 1, y);
                        let east = x < grid.width - 2 && wall_at(x + 1, y);
                        let north = y > 1 && wall_at(x, y - 1);
                        let south = y < grid.height - 2 && wall_at(x, y + 1);
                        let wall_x = left + if west { 0 } else { 2 };
                        let wall_y = top + if north { 0 } else { 2 };
                        let width = grid.tile - (wall_x - left) - if east { 0 } else { 2 };
                        let height = grid.tile - (wall_y - top) - if south { 0 } else { 2 };
                        let stone = blend(rgb(48, 60, 79), rgb(116, 134, 143), light);
                        let edge_light = blend(stone, rgb(187, 192, 185), 0.18 + light * 0.30);
                        let edge_shade = blend(fog, stone, 0.53);
                        g.fill_rect(wall_x, wall_y, width, height, stone);
                        if !north {
                            g.draw_fast_hline(wall_x, wall_y, width, edge_light);
                        }
                        if !west {
                            g.draw_fast_vline(wall_x, wall_y + 1, height - 1, edge_light);
                        }
                        if !south {
                            g.fill_rect(wall_x, wall_y + height - 2, width, 2, edge_shade);
                        }
                        if !east {
                            g.draw_fast_vline(wall_x + width - 1, wall_y + 1, height - 1, edge_shade);
                        }
                        if !north && !west {
                            g.draw_pixel(wall_x, wall_y, path);
                        }
                        if !south && !east {
                            g.draw_pixel(wall_x + width - 1, wall_y + height - 1, path);
                        }

                        // Sample stone grain in board coordinates so it never resets at tile seams.
                        let mut row = (wall_y + 3) & !1;
                        while row < wall_y + height - 2 {
                            let mut col = (wall_x + 3) & !1;
                            while col < wall_x + width - 2 {
                                let (c, r) = (col as u32, row as u32);
                                let grain = (c.wrapping_mul(19).wrapping_add(r.wrapping_mul(43))) ^ (col.wrapping_mul(row) as u32).wrapping_mul(7);
                                if grain % 11 == 0 {
                                    g.draw_pixel(col, row, blend(stone, edge_shade, 0.34));
                                } else if grain % 13 == 0 {
                                    g.draw_pixel(col, row, blend(stone, edge_light, 0.38));
                                }
                                col += 2;
                            }
                            row += 2;
                        }
                        let detail = ((x * 37 + y * 61 + x * y * 13) % 47) as u32;
                        if !south && detail % 4 == 0 {
                            let moss_x = wall_x + width / 2 + (detail % 3) as i32 - 1;
                            let moss_y = wall_y + height - 3;
                            let moss = blend(stone, rgb(94, 127, 107), 0.23 + light * 0.42);
                            g.draw_fast_hline(moss_x - 2, moss_y, 4, moss);
                            g.draw_fast_hline(moss_x, moss_y - 1, 3, moss);
                        }
                    } else {
                        let gravel = (x * 19 + y * 41 + x * y * 7) % 23;
                        if gravel % 3 == 0 {
                            g.draw_fast_hline(left + 3 + gravel % 5, top + 4 + gravel / 4, 2, shade(path));
                        }
                        if wall_at(x, y - 1) {
                            g.draw_fast_hline(left, top, grid.tile, blend(path, fog, 0.30));
                        }
                    }
                    continue;
                }
                if tile == b'#' {
                    let wood = rgb(150, 111, 99);
                    let trim = rgb(205, 162, 127);
                    let shadow = rgb(108, 77, 76);
                    g.fill_rect(left, top, grid.tile, grid.tile, wood);
                    if !wall_at(x, y - 1) {
                        g.fill_rect(left, top, grid.tile, 3, trim);
                    }
                    if !wall_at(x - 1, y) {
                        g.fill_rect(left, top, 2, grid.tile, trim);
                    }
                    if !wall_at(x, y + 1) {
                        g.fill_rect(left, top + grid.tile - 3, grid.tile, 3, shadow);
                    }
                    if !wall_at(x + 1, y) {
                        g.draw_fast_vline(left + grid.tile - 1, top, grid.tile, shadow);
                    }
                    let grain = (x * 43 + y * 29 + x * y * 11) % 19;
                    if grain % 3 != 0 {
                        g.draw_fast_hline(left + 3 + grain % 6, top + 5 + grain / 2, 5 + grain % 7, rgb(171, 130, 110));
                    }
                } else {
                    g.fill_rect(left, top, grid.tile, grid.tile, floor);
                    g.draw_fast_hline(left, top + grid.tile - 1, grid.tile, if puzzle { rgb(199, 157, 126) } else { rgb(203, 190, 142) });
                    if puzzle {
                        g.draw_fast_hline(left + 3, top + 3 + (x + y) % 3, 9, rgb(237, 208, 175));
                    } else if (x + 2 * y) % 3 == 0 {
                        g.draw_fast_hline(left + 6, top + 15, 4, rgb(196, 177, 135));
                    }
                    if tile == b'.' || tile == b'*' {
                        let occupied = tile == b'*' && (step >= 1.0 || y * grid.width + x != self.toy_rolling_to as i32);
                        let cloth = if occupied { rgb(74, 156, 132) } else { rgb(89, 127, 133) };
                        g.fill_round_rect(left + 1, top + 2, grid.tile - 2, grid.tile - 3, 4, shade(cloth));
                        g.fill_round_rect(left + 2, top + 2, grid.tile - 4, grid.tile - 5, 4, cloth);
                        let mut stripe = top + 5;
                        while stripe < top + grid.tile - 5 {
                            g.draw_fast_hline(left + 4, stripe, grid.tile - 8, blend(cloth, pal::PAPER, 0.48));
                            stripe += 4;
                        }
                        if occupied {
                            on_mats += 1;
                        }
                    }
                    if tile == b'B' || tile == b'*' {
                        if tile == b'B' {
                            // Layouts keep all mats off the outer walls. A ball against one cannot return.
                            let (ux, uy) = (x as usize, y as usize);
                            stranded |= x == 1
                                || x == grid.width - 2
                                || y == 1
                                || y == grid.height - 2
                                || ((board[uy][ux - 1] == b'#' || board[uy][ux + 1] == b'#')
                                    && (board[uy - 1][ux] == b'#' || board[uy + 1][ux] == b'#'));
                        }
                        if y * grid.width + x != self.toy_rolling_to as i32 || step >= 1.0 {
                            draw_toy(g, cx, cy, tile == b'*', 0.0);
                        }
                    }
                }
            }
        }
        if maze && self.mouse_tile >= 0 && self.board_complete_at == 0 {
            let run_length = self.mouse_run_length as i32;
            let run = run_length as f32 * run_progress;
            let leg = (run as i32).min(0.max(run_length - 1));
            let from = if run_length != 0 { self.mouse_run[leg as usize] as i32 } else { self.mouse_tile as i32 };
            let to = if run_length != 0 { self.mouse_run[leg as usize + 1] as i32 } else { self.mouse_tile as i32 };
            let fraction = run - leg as f32;
            let (fx, fy) = (from % grid.width, from / grid.width);
            let (tx, ty) = (to % grid.width, to / grid.width);
            let x = if fraction < 0.5 { fx } else { tx };
            let y = if fraction < 0.5 { fy } else { ty };
            let light = self.maze_light(x, y, self.board_from as i32) + self.maze_light(x, y, self.board_cat as i32);
            if light != 0 {
                let mx = grid.left + lround((fx as f32 + (tx - fx) as f32 * fraction + 0.5) * grid.tile as f32);
                let my = BOARD_Y + lround((fy as f32 + (ty - fy) as f32 * fraction + 0.5) * grid.tile as f32);
                let mut dx = tx - fx;
                let mut dy = ty - fy;
                if dx == 0 && dy == 0 {
                    let away_x = x - self.board_cat as i32 % grid.width;
                    let away_y = y - self.board_cat as i32 / grid.width;
                    if away_x.abs() > away_y.abs() {
                        dx = if away_x > 0 { 1 } else { -1 };
                    } else {
                        dy = if away_y > 0 { 1 } else { -1 };
                    }
                }
                let running = run_length != 0 && run_progress < 1.0;
                let stride = if running { if (now / 55) % 2 != 0 { 1 } else { -1 } } else { 0 };
                art::draw_maze_mouse(g, mx, my, dx, dy, 0.72 + light as f32 * 0.045, stride);
            }
        }
        if puzzle && self.toy_rolling_to >= 0 && step < 1.0 {
            let dx = self.toy_rolling_to as i32 % grid.width - to_x;
            let dy = self.toy_rolling_to as i32 / grid.width - to_y;
            let ball_x = grid.left + lround((to_x as f32 + dx as f32 * glide + 0.5) * grid.tile as f32);
            let ball_y = BOARD_Y + lround((to_y as f32 + dy as f32 * glide + 0.5) * grid.tile as f32);
            draw_toy(g, ball_x, ball_y, false, glide * 3.6);
        }
        let cx = grid.left + lround((from_x as f32 + (to_x - from_x) as f32 * glide + 0.5) * grid.tile as f32);
        let cy = BOARD_Y + lround((from_y as f32 + (to_y - from_y) as f32 * glide + 1.0) * grid.tile as f32) - 1;
        let selected = self.pet.selected();
        let mut pose = CatPose { scale: if maze { 0.15 } else { 0.225 }, outfit: self.pet.outfit(selected) as u8, ..CatPose::default() };
        color_cat(&mut pose, self.pet.coat(selected), self.pet.features(selected));
        art::draw_cat_pose(g, cx, cy, &pose, 0.0, 0.0, sinf(step * PI) * 0.7, if to_x < from_x { -1 } else { 1 }, step * 2.0 * PI, 0.0, false);
        g.set_font(Font::SansBold9);
        g.set_text_color(if maze { pal::PAPER } else { pal::INK });
        g.set_text_datum(Datum::MiddleCenter);
        let message = if self.board_complete_at != 0 && step >= 1.0 {
            if puzzle { "Tidy! +4 coins" } else { "Mouse caught! +3 coins" }
        } else if stranded {
            "Toy stuck. Tap Undo"
        } else if self.board_blocked_until != 0 {
            "Blocked. Try another side"
        } else if puzzle {
            "Roll both toys onto mats"
        } else {
            "Chase the mouse"
        };
        g.draw_string(message, W / 2, 12);
        if maze && self.board_complete_at == 0 {
            g.set_font(Font::Font0);
            g.draw_string(
                if self.mouse_run_length != 0 && run_progress < 1.0 { "It scurried ahead!" } else { "Tap or hold in line with the cat" },
                W / 2,
                25,
            );
        }
        if puzzle && self.board_complete_at == 0 {
            g.set_font(Font::Font0);
            let goal = text!(35, "Mats {}/2   Undo {}", on_mats, self.toy_undo_count);
            g.draw_string(goal.as_str(), W / 2, 27);
        }
    }

    fn draw_garden(&self, g: &mut Gfx) {
        g.fill_screen(rgb(192, 224, 226));
        let mut y = 0;
        while y < 72 {
            let sky = blend(rgb(156, 205, 231), rgb(232, 239, 203), y as f32 / 72.0);
            g.fill_rect(0, y, W, 12, sky);
            y += 12;
        }
        let cloud = rgb(241, 248, 224);
        g.fill_ellipse(38, 39, 25, 6, cloud);
        g.fill_ellipse(45, 34, 13, 9, cloud);
        g.fill_ellipse(190, 48, 27, 6, cloud);
        g.fill_ellipse(184, 44, 10, 8, cloud);
        g.fill_ellipse(36, 95, 82, 38, rgb(117, 168, 130));
        g.fill_ellipse(171, 98, 109, 43, rgb(128, 181, 135));
        g.fill_ellipse(103, 108, 130, 27, rgb(156, 194, 124));
        let mut x = 3;
        while x < W {
            let base = 103 - (x * 11) % 10;
            let height = 9 + (x * 7) % 17;
            g.fill_triangle(x - 7, base, x + 7, base, x, base - height, rgb(93, 151, 119));
            g.fill_triangle(x - 5, base - 5, x + 5, base - 5, x, base - height, rgb(106, 167, 128));
            x += 15;
        }
        let mut y = 103;
        while y < STAGE_H {
            let grass = blend(rgb(178, 207, 126), rgb(142, 187, 111), (y - 103) as f32 / (STAGE_H - 103) as f32);
            g.fill_rect(0, y, W, 8, grass);
            y += 8;
        }
        g.fill_ellipse(127, 161, 102, 34, rgb(187, 214, 137));
        g.fill_ellipse(126, 160, 90, 26, rgb(207, 224, 154));
        g.fill_rect(0, STAGE_H - 5, W, 5, rgb(144, 181, 105));

        let stem = rgb(92, 143, 88);
        for i in 0..14 {
            let x = 6 + (i * 41 + 11) % (W - 12);
            let y = FLOOR_Y - 52 + (i * 13) % 58;
            g.draw_line(x, y, x - 3, y - 4, stem);
            g.draw_line(x, y, x + 2, y - 3, stem);
        }
        for x in [8, 20, 39, 196, 210, 228, 238] {
            let y = STAGE_H - 12 - (x % 9);
            let petals = if x % 2 != 0 { rgb(241, 215, 222) } else { rgb(255, 247, 211) };
            g.draw_fast_vline(x, y, 7, stem);
            g.fill_circle(x - 2, y, 2, petals);
            g.fill_circle(x + 2, y, 2, petals);
            g.fill_circle(x, y - 2, 2, petals);
            g.fill_circle(x, y, 1, rgb(215, 164, 63));
        }
    }

    pub(super) fn draw_bug_hunt(&mut self, now: u32) {
        let elapsed = now.wrapping_sub(self.hunt_start);
        let direction = if self.hunt_pounce.to < self.hunt_pounce.from { -1 } else { 1 };
        let mut frame = PounceFrame { travel: 0.0, lift: 0.0, reach: 0.0 };
        if self.hunt_pounce.active() {
            let p = self.hunt_pounce;
            let progress = 1.0f32.min(now.wrapping_sub(p.start) as f32 / p.duration as f32);
            frame = pounce_frame(progress);
            self.hunt_cat_x = p.from + (p.to - p.from) * frame.travel;
            if progress >= 1.0 {
                self.hunt_pounce.duration = 0;
                self.caught += 1;
                self.catch_at = now;
                let bug = &mut self.bugs[self.hunt_target as usize];
                self.catch_x = bug.x;
                self.catch_y = bug.y;
                bug.live = false;
                self.hunt_target = -1;
            }
        } else if elapsed >= HUNT_MS + 1800 {
            self.finish_hunt();
            return;
        }
        if elapsed < HUNT_MS {
            self.spawn_bugs(now);
        }
        let finished = elapsed >= HUNT_MS && !self.hunt_pounce.active();
        if finished {
            self.reward_hunt();
        }
        self.present(STAGE_Y, STAGE_H, |ui, g| {
            ui.draw_garden(g);
            let mut cat = CatPose { scale: cat_scale(ui.pet.stage()) * 0.84, ..CatPose::default() };
            let selected = ui.pet.selected();
            color_cat(&mut cat, ui.pet.coat(selected), ui.pet.features(selected));
            cat.look = (direction * 3) as i8;
            let jump = lround(frame.lift * 26.0);
            g.fill_ellipse(lround(ui.hunt_cat_x), FLOOR_Y, 18 - jump / 3, 4, rgb(116, 162, 86));
            if elapsed < HUNT_MS || ui.hunt_pounce.active() {
                for (i, bug) in ui.bugs.iter().enumerate() {
                    if !bug.live {
                        continue;
                    }
                    let crawl_direction = if cosf(now.wrapping_sub(bug.born) as f32 * 0.0035) < 0.0 { -1 } else { 1 };
                    let target = i as i32 == ui.hunt_target;
                    let x = if target { bug.x } else { bug.draw_x(now) };
                    if target {
                        g.draw_ellipse(x, bug.y, 14, 10, pal::PAPER);
                    }
                    g.fill_ellipse(x, bug.y + if bug.bee { 11 } else { 5 }, if bug.bee { 5 } else { 7 }, 2, rgb(140, 179, 111));
                    art::draw_hunt_bug(g, x, bug.y, crawl_direction, bug.bee, bug.scale, now);
                }
            }
            art::draw_cat_pose(g, lround(ui.hunt_cat_x), FLOOR_Y - jump, &cat, 0.0, 0.0, frame.lift * 0.7, direction, 0.0, frame.reach, false);
            if ui.catch_at != 0 && now.wrapping_sub(ui.catch_at) < 280 {
                let radius = 3 + (now.wrapping_sub(ui.catch_at) / 21) as i32;
                for side in [-1, 1] {
                    g.draw_line(ui.catch_x + side * radius, ui.catch_y - radius, ui.catch_x + side * (radius + 4),
                        ui.catch_y - radius - 4, pal::WHITE);
                }
            }
            g.fill_round_rect(45, 4, W - 90, 36, 8, pal::PAPER);
            g.set_font(Font::Font2);
            g.set_text_color(pal::INK);
            g.set_text_datum(Datum::MiddleCenter);
            if finished {
                let status = text!(32, "{} caught, +{} coins", ui.caught, Pet::game_coins(ui.caught, true));
                g.draw_string("Round finished", W / 2, 13);
                g.draw_string(status.as_str(), W / 2, 30);
            } else {
                let seconds = if elapsed < HUNT_MS { (HUNT_MS - elapsed + 999) / 1000 } else { 0 };
                let status = text!(32, "{} caught   {} s", ui.caught, seconds);
                g.draw_string("Tap a bug to pounce", W / 2, 13);
                g.draw_string(status.as_str(), W / 2, 30);
            }
        });
    }
}
