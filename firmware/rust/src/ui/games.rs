//! Minigames: Bug Hunt, Fish Catch, Mouse Maze, Toy Tidy, Yarn Rally, Treat Team.

use super::room::constrain;
use super::*;
use crate::math::cosf;
use crate::math::sqrtf;

#[derive(Clone, Copy)]
pub(super) struct BoardGeometry {
    pub width: i32,
    pub height: i32,
    pub tile: i32,
    pub left: i32,
}

/// How long a bee flies around, with its way in and out.
const BEE_MS: u32 = 6500;
const BEE_FLY_IN_MS: u32 = 900;

impl Bug {
    fn position(&self, now: u32) -> (i32, i32) {
        let age = now.wrapping_sub(self.born);
        let t = age as f32;
        match self.kind {
            BugKind::Ladybug => (self.x + lround(sinf(t * 0.0035) * 11.0), self.y),
            BugKind::Butterfly => (
                self.x + lround(sinf(t * 0.0035) * 11.0),
                self.y - 6 + lround(sinf(t * 0.006) * 3.0),
            ),
            BugKind::Bee => {
                // Loops over the lawn, from one side of the screen and off the other.
                let side = if self.x < W / 2 { -1.0 } else { 1.0 };
                let x = self.x as f32 + sinf(t * 0.0013) * -side * 62.0;
                let y = self.y as f32 - 12.0 + sinf(t * 0.0039) * 13.0;
                let away = if age < BEE_FLY_IN_MS {
                    side * (1.0 - ease(t / BEE_FLY_IN_MS as f32))
                } else {
                    -side * deck::ramp(t, (BEE_MS - 800) as f32, BEE_MS as f32)
                };
                (lround(x + away * 150.0), lround(y - fabsf(away) * 40.0))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum FishLook {
    Clown,
    Coral,
    Koi,
    Minnow,
    Gold,
}

/// A swimming fish, nose to the left.
pub(super) fn draw_lake_fish(g: &mut Gfx, x: i32, y: i32, look: FishLook, now: u32) {
    if g.misses(y - 14, y + 14) {
        return;
    }
    let (body, belly, fin, edge) = match look {
        FishLook::Clown => (
            rgb(255, 140, 48),
            rgb(255, 190, 104),
            rgb(255, 168, 72),
            rgb(158, 62, 34),
        ),
        FishLook::Coral => (
            rgb(240, 92, 92),
            rgb(255, 164, 146),
            rgb(255, 128, 112),
            rgb(142, 34, 62),
        ),
        FishLook::Koi => (
            rgb(255, 246, 232),
            rgb(255, 255, 255),
            rgb(255, 214, 180),
            rgb(136, 92, 98),
        ),
        FishLook::Minnow => (
            rgb(255, 142, 200),
            rgb(255, 208, 230),
            rgb(255, 176, 218),
            rgb(158, 48, 118),
        ),
        FishLook::Gold => (
            rgb(255, 206, 52),
            rgb(255, 240, 150),
            rgb(255, 226, 104),
            rgb(168, 98, 12),
        ),
    };
    let (long, tall) = match look {
        FishLook::Minnow => (8, 4),
        FishLook::Gold => (11, 8),
        _ => (10, 7),
    };
    let swish = lround(sinf(now as f32 * 0.014 + x as f32 * 0.05) * 2.0);
    let tail = x + long + 1;
    let lobe = tall / 2 + 1;
    // Everything once a pixel larger in the edge color, then in its own.
    for (rim, ink) in [(1, edge), (0, fin)] {
        g.fill_triangle(
            x + long - 4 - rim,
            y,
            tail + 5 + rim,
            y - lobe - 3 - rim + swish,
            tail + 3 + rim,
            y + 1 + swish,
            ink,
        );
        g.fill_triangle(
            x + long - 4 - rim,
            y,
            tail + 5 + rim,
            y + lobe + 3 + rim + swish,
            tail + 3 + rim,
            y - 1 + swish,
            ink,
        );
        g.fill_triangle(
            x - 4 - rim,
            y - tall + 2,
            x + 6 + rim,
            y - tall + 2,
            x + 4 + rim,
            y - tall - 3 - rim,
            ink,
        );
        g.fill_triangle(
            x - rim,
            y + tall - 2,
            x + 6 + rim,
            y + tall - 2,
            x + 5 + rim,
            y + tall + 2 + rim,
            ink,
        );
        g.fill_ellipse(
            x,
            y,
            long + rim,
            tall + rim,
            if rim == 1 { edge } else { body },
        );
    }
    g.fill_ellipse(x - 1, y + tall / 2, long - 3, tall / 2 - 1, belly);
    match look {
        FishLook::Clown => {
            for (dx, half) in [(-2, 5), (4, 4)] {
                g.fill_rect(x + dx, y - half, 3, 2 * half + 1, rgb(255, 250, 240));
            }
        }
        FishLook::Coral => {
            for (dx, dy) in [(1, -3), (4, -1), (0, 0), (4, 2)] {
                g.fill_rect(x + dx, y + dy, 2, 2, rgb(255, 206, 170));
            }
        }
        FishLook::Koi => {
            let patch = rgb(246, 116, 48);
            g.fill_rect(x - 4, y - 5, 6, 3, patch);
            g.fill_rect(x - 3, y - 2, 4, 1, patch);
            g.fill_ellipse(x + 6, y - 2, 2, 3, patch);
        }
        FishLook::Minnow => g.draw_fast_hline(x - 2, y - 1, 8, rgb(214, 84, 160)),
        FishLook::Gold => {
            for (dx, dy) in [(0, -2), (4, -2), (2, 1), (6, 1)] {
                g.draw_fast_vline(x + dx, y + dy, 2, rgb(232, 158, 24));
            }
        }
    }
    // Side fin, light on the back, eye and cheek.
    if look != FishLook::Minnow {
        g.fill_triangle(x, y + 1, x + 5, y - 1, x + 5, y + 4, edge);
        g.fill_triangle(x + 1, y + 1, x + 4, y, x + 4, y + 3, fin);
        if look != FishLook::Koi {
            g.draw_fast_hline(x - 4, y - tall + 2, 5, belly);
        }
    }
    let eye = x - long / 2 - 1;
    g.fill_rect(eye - 1, y - 2, 3, 3, pal::INK);
    g.draw_pixel(eye - 1, y - 2, pal::WHITE);
    g.fill_rect(eye, y + 2, 2, 1, rgb(255, 120, 130));
}

/// Two happy hops after a round with any points.
pub(super) fn victory_hop(age: u32, length: u32, score: u8) -> i32 {
    match age.checked_sub(length) {
        Some(t) if t < 1000 && score != 0 => lround(fabsf(sinf(t as f32 * PI / 500.0)) * 16.0),
        _ => 0,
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
        for (i, bug) in self.bugs.iter_mut().enumerate() {
            let stay = match bug.kind {
                BugKind::Ladybug => 3500,
                BugKind::Butterfly => 2500,
                BugKind::Bee => BEE_MS,
            };
            if i as i32 != self.hunt_target && now.wrapping_sub(bug.born) >= stay {
                bug.live = false;
            }
        }
        let age = now.wrapping_sub(self.hunt_start);
        let bees = 3..if age < 4000 {
            4
        } else if age < 8000 {
            5
        } else {
            6
        };
        if now.wrapping_sub(self.next_bee_at) as i32 >= 0
            && let Some(slot) = bees.into_iter().find(|&i| !self.bugs[i].live)
        {
            let x = if random(2) == 0 {
                random_range(36, 90)
            } else {
                random_range(W - 90, W - 36)
            };
            let y = random_range(FLOOR_Y - 26, FLOOR_Y - 10);
            self.bugs[slot] = Bug {
                born: now,
                x,
                y,
                kind: BugKind::Bee,
                live: true,
            };
            self.next_bee_at = now.wrapping_add(1300);
        }

        let live = self.bugs[..3].iter().filter(|bug| bug.live).count();
        let wave = age % 5900;
        let limit = if (2100..3800).contains(&wave) {
            3
        } else if (850..4800).contains(&wave) {
            2
        } else {
            1
        };
        let Some(slot) = self.bugs[..3].iter().position(|bug| !bug.live) else {
            return;
        };
        if live >= limit || (live != 0 && (now.wrapping_sub(self.next_bug_at) as i32) < 0) {
            return;
        }
        for _ in 0..14 {
            let x = random_range(30, W - 30);
            let y = random_range(FLOOR_Y - 18, FLOOR_Y - 5);
            if fabsf(x as f32 - self.hunt_cat_x) < 40.0
                || self.bugs[..3]
                    .iter()
                    .any(|bug| bug.live && (x - bug.position(now).0).abs() < 40)
            {
                continue;
            }
            let kind = if age >= self.butterfly_at {
                self.butterfly_at = u32::MAX; // one a round
                BugKind::Butterfly
            } else {
                BugKind::Ladybug
            };
            self.bugs[slot] = Bug {
                born: now,
                x,
                y,
                kind,
                live: true,
            };
            self.next_bug_at = now.wrapping_add(540);
            return;
        }
        self.next_bug_at = now.wrapping_add(180);
    }

    /// What a finished pounce brought.
    fn land_on(&mut self, target: usize, now: u32) {
        let bug = &mut self.bugs[target];
        bug.live = false;
        let quick = self.catch_at != 0 && now.wrapping_sub(self.catch_at) < COMBO_MS;
        self.catch_points = if bug.kind == BugKind::Bee {
            self.combo = 0;
            self.stun_until = now.wrapping_add(900);
            -1
        } else {
            self.combo = if quick {
                self.combo.saturating_add(1)
            } else {
                1
            };
            let worth = if bug.kind == BugKind::Butterfly { 3 } else { 1 };
            worth + self.combo.is_multiple_of(3) as i8 // every third quick catch counts extra
        };
        self.caught = self.caught.saturating_add_signed(self.catch_points);
        self.catch_at = now;
        self.catch_x = bug.x;
        self.catch_y = bug.y;
    }

    pub(super) fn target_bug(&mut self, x: i32, y: i32, now: u32) -> bool {
        if self.hunt_pounce.active()
            || self.dazed(now)
            || now.wrapping_sub(self.hunt_start) >= HUNT_MS
        {
            return false;
        }
        let mut closest = 1.0f32;
        let mut target = -1;
        for (i, bug) in self.bugs.iter().enumerate() {
            if !bug.live {
                continue;
            }
            let (bug_x, bug_y) = bug.position(now);
            let dx = (x - bug_x) as f32 / 21.0;
            let dy = (y - bug_y) as f32 / 18.0;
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
        (bug.x, bug.y) = bug.position(now);
        let bug_x = bug.x;
        self.hunt_target = target;
        self.hunt_pounce = Pounce::new(self.hunt_cat_x, bug_x as f32, now, POUNCE_MS);
        true
    }

    fn dazed(&self, now: u32) -> bool {
        self.stun_until != 0 && (now.wrapping_sub(self.stun_until) as i32) < 0
    }

    fn game_index(&self) -> usize {
        pages::GAMES
            .iter()
            .position(|&game| game == self.mode)
            .unwrap_or(0)
    }

    /// Pays a Bug Hunt or Fish Catch round, once.
    fn close_round(&mut self) {
        if self.hunt_paid {
            return;
        }
        self.hunt_paid = true;
        let hunt = self.mode == Mode::BugHunt;
        let (score, length) = if hunt {
            (self.caught, HUNT_MS)
        } else {
            (self.fish_score, FISH_CATCH_MS)
        };
        let coins = if hunt {
            Pet::bug_coins(score)
        } else {
            Pet::stars(1, score)
        };
        self.pet.reward_game(coins);
        if score != 0 {
            self.fulfill_wish(Wish::Play);
        }
        if score != 0 || millis().wrapping_sub(self.hunt_start) as i32 >= length as i32 {
            self.first_play();
        }
        self.keep_score("Round over", score, coins);
        self.draw_exit();
    }

    pub(super) fn leave_round(&mut self, again: bool) {
        self.close_round();
        let score = self.result.score;
        self.settle_play_reward(score);
        if again {
            self.start_game(self.mode, millis());
        } else {
            self.mode = Mode::Play;
            self.redraw_all();
        }
    }

    pub(super) fn keep_score(&mut self, title: &'static str, score: u8, coins: u8) {
        let (record, bonus) = self.pet.record_score(self.game_index() as u8, score);
        self.result = RoundResult {
            title,
            score,
            coins: coins + bonus,
            record,
        };
        self.draw_game_header();
    }

    /// Stars, score and coins over a finished game.
    fn draw_result(&self, g: &mut Gfx) {
        let result = &self.result;
        let game = self.game_index() as u8;
        let score = if result.record {
            text!(40, "Score {}   New best!", result.score)
        } else {
            text!(
                40,
                "Score {}   Best {}",
                result.score,
                self.pet.life().best[game as usize]
            )
        };
        let line = match Pet::next_star(game, result.score) {
            Some(goal) => text!(40, "+{} coins   Next star: {}", result.coins, goal),
            None => text!(40, "+{} coins   All stars!", result.coins),
        };
        self.draw_card(
            g,
            Pet::stars(game, result.score),
            score.as_str(),
            line.as_str(),
        );
    }

    pub(super) fn draw_card(&self, g: &mut Gfx, stars: u8, score: &str, line: &str) {
        g.fill_round_rect(22, 3, W - 44, 104, 12, HEADER_BG);
        deck::center(g, Font::SansBold9, CREAM, self.result.title, W / 2, 16);
        for i in 0..3 {
            let y = if i == 1 { 41 } else { 44 };
            deck::star(
                g,
                W / 2 + (i - 1) * 36,
                y,
                15.0,
                if i < stars as i32 { deck::GOLD } else { BUTTON },
            );
        }
        deck::center(
            g,
            Font::Font2,
            if self.result.record {
                deck::GOLD
            } else {
                CREAM
            },
            score,
            W / 2,
            72,
        );
        deck::center(g, Font::Font2, CREAM, line, W / 2, 92);
    }

    /// "+1" floating up from a catch.
    fn draw_points(&self, g: &mut Gfx, now: u32) {
        let age = now.wrapping_sub(self.catch_at);
        if self.catch_at == 0 || age >= 650 || self.catch_points == 0 {
            return;
        }
        let points = text!(8, "{:+}", self.catch_points);
        let (x, y) = (self.catch_x, self.catch_y - 26 - (age / 22) as i32);
        let color = if self.catch_points < 0 {
            rgb(190, 40, 60)
        } else {
            HEADER_BG
        };
        g.fill_round_rect(
            x - 15,
            y - 10,
            30,
            20,
            8,
            if self.catch_points > 1 {
                deck::GOLD
            } else {
                CREAM
            },
        );
        deck::center(g, Font::SansBold9, color, points.as_str(), x, y);
    }

    /// 3, 2, 1 before a round.
    fn draw_countdown(&self, g: &mut Gfx, now: u32) {
        let left = self.hunt_start.wrapping_sub(now);
        if left == 0 || left > COUNTDOWN_MS {
            return;
        }
        let count = text!(4, "{}", left.div_ceil(COUNTDOWN_MS / 3));
        g.fill_circle(W / 2, 92, 27, HEADER_BG);
        g.enlarged(W / 2 - 24, 68, 24, 24, 2, |g| {
            deck::center(g, Font::SansBold12, CREAM, count.as_str(), 12, 12)
        });
    }

    pub(super) fn settle_play_reward(&mut self, score: u8) {
        if self.pet.play(score) == Reaction::Play {
            self.react(Reaction::Purr);
        }
    }

    /// Title and first-play bonus above the game.
    pub(super) fn draw_game_header(&mut self) {
        let game = self.game_index();
        self.present(0, PLAY_Y, |ui, g| {
            deck::heading(g, pages::GAME_NAMES[game]);
            deck::purse(g, &ui.pet);
            let paid = ui.pet.life().played & (1 << game) != 0;
            deck::coin(g, 16, 46);
            deck::left(
                g,
                Font::Font2,
                pal::INK,
                if paid {
                    "Today's bonus is yours"
                } else {
                    "First play today: +3 coins"
                },
                28,
                46,
            );
        });
    }

    /// Finishing any game pays a bonus once a day, win or lose.
    pub(super) fn first_play(&mut self) {
        let game = self.game_index();
        if self.pet.first_play(game as u8) {
            self.toast(text!(40, "First play today  +3"), true);
            self.draw_game_header();
        }
    }

    fn draw_exit(&mut self) {
        self.present_band(PLAY_Y + PLAY_H, 320, |ui, g| {
            g.fill_screen(BG);
            if ui.hunt_paid {
                deck::button(g, 14, BACK_ROW_Y, 102, 42, deck::GOLD, pal::INK, "Again");
                deck::button(g, 124, BACK_ROW_Y, 102, 42, BUTTON, CREAM, "Room");
            } else {
                deck::button(g, 14, BACK_ROW_Y, 212, 42, BUTTON, CREAM, "Done");
            }
        });
    }

    pub(super) fn start_game(&mut self, game: Mode, now: u32) {
        if game == Mode::ToyPuzzle {
            self.open_levels();
            return;
        }
        self.pet.start_game(self.pet.selected());
        self.mode = game;
        self.down_hit = Hit::None;
        self.pressed_btn = -1;
        if game == Mode::YarnRally || game == Mode::TreatTeam {
            let partner = self.pet.partner(self.pet.selected());
            let other = if partner >= 0 {
                partner as u8
            } else {
                (self.pet.selected() + 1) % self.pet.count()
            };
            self.pet.start_game(other);
            self.draw_game_header();
            self.draw_duo_buttons(DuoPhase::Ready);
            if game == Mode::YarnRally {
                self.rally = Rally {
                    other,
                    ..Rally::default()
                };
                self.draw_yarn_rally(now);
            } else {
                self.treats = TreatTeam {
                    other,
                    ..TreatTeam::default()
                };
                self.draw_treat_team(now);
            }
            return;
        }
        if game == Mode::Maze {
            self.start_maze(now);
            return;
        }
        let start = now.wrapping_add(COUNTDOWN_MS);
        self.hunt_start = start;
        self.hunt_cat_x = if game == Mode::FishCatch {
            CAT_X as f32
        } else {
            self.cat_x
        };
        self.hunt_pounce.duration = 0;
        self.hunt_target = -1;
        for bug in &mut self.bugs {
            bug.live = false;
        }
        self.next_bug_at = start;
        self.next_bee_at = start.wrapping_add(1200);
        self.butterfly_at = random_range(4500, 11000) as u32;
        self.catch_at = 0;
        self.combo = 0;
        self.stun_until = 0;
        self.hunt_paid = false;
        self.caught = 0;
        self.falling = [FallingItem::default(); 10];
        self.fish_frame = now;
        self.next_drop = start;
        self.fish_row = 0;
        self.fish_rush_until = 0;
        self.fish_slow_until = 0;
        self.gull_at = now;
        self.gull_fed = true;
        self.fish_target = CAT_X;
        self.fish_score = 0;
        self.draw_game_header();
        self.draw_exit();
        if game == Mode::BugHunt {
            self.draw_bug_hunt(now);
        } else {
            self.draw_fish_catch(now);
        }
    }

    /// Something reached the paws.
    fn catch_drop(&mut self, item: FallingItem, now: u32) {
        let rush = now < self.fish_rush_until;
        self.catch_points = match item.kind {
            Drop::Fish => 1,
            Drop::Minnow => 2,
            Drop::Gold => 3,
            Drop::Boot | Drop::Jelly => -1,
            Drop::Bubble => 0,
        };
        if self.catch_points < 0 {
            self.stun_until = now.wrapping_add(800);
            self.fish_row = 0;
        } else if item.kind == Drop::Bubble {
            self.fish_slow_until = now.wrapping_add(2500);
        } else if !rush {
            self.fish_row += 1;
            if self.fish_row == FISH_ROW {
                self.fish_row = 0;
                self.fish_rush_until = now.wrapping_add(2500);
            }
        }
        self.fish_score = self.fish_score.saturating_add_signed(self.catch_points);
        self.catch_at = now;
        self.catch_x = lround(item.x);
        self.catch_y = FLOOR_Y - 28;
    }

    fn next_drop_kind(&self, age: u32, rush: bool) -> Drop {
        let roll = random(20);
        if rush {
            return if roll < 3 { Drop::Minnow } else { Drop::Fish };
        }
        match roll {
            _ if age <= 2500 => Drop::Fish,
            0..=2 => Drop::Boot,
            3 if age > FISH_WIND_MS => Drop::Jelly,
            4 if age > FISH_STORM_MS => Drop::Jelly,
            7..=9 => Drop::Minnow,
            10 => Drop::Gold,
            11 => Drop::Bubble,
            _ => Drop::Fish,
        }
    }

    /// Sideways push in pixels a millisecond: none, then gusts, then a storm.
    fn fish_wind(age: u32) -> f32 {
        let strength = if age < FISH_WIND_MS {
            0.0
        } else if age < FISH_STORM_MS {
            0.018
        } else {
            0.032
        };
        sinf((age - age.min(FISH_WIND_MS)) as f32 * 0.0014) * strength
    }

    fn gull_x(&self, now: u32) -> i32 {
        now.wrapping_sub(self.gull_at) as i32 * (W + 60) / GULL_MS as i32 - 30
    }

    pub(super) fn draw_fish_catch(&mut self, now: u32) {
        let waiting = (now.wrapping_sub(self.hunt_start) as i32) < 0;
        let age = if waiting {
            0
        } else {
            now.wrapping_sub(self.hunt_start)
        };
        let frame = now.wrapping_sub(self.fish_frame).min(70);
        self.fish_frame = now;
        let playing = age < FISH_CATCH_MS;
        let stunned = self.dazed(now);
        let rush = now < self.fish_rush_until;
        let slow = now < self.fish_slow_until;
        let max_step = frame as f32 * if stunned { 0.032 } else { 0.17 };
        let dx = if playing {
            constrain(
                self.fish_target as f32 - self.hunt_cat_x,
                -max_step,
                max_step,
            )
        } else {
            0.0
        };
        self.hunt_cat_x += dx;

        if playing
            && !waiting
            && now.wrapping_sub(self.next_drop) as i32 >= 0
            && let Some(i) = self.falling.iter().position(|item| item.born == 0)
        {
            let kind = self.next_drop_kind(age, rush);
            // A rush stays within reach of the cat.
            let near = if rush { 60 } else { W };
            let x = lround(self.hunt_cat_x);
            let speed = 0.090 + 0.050 * age as f32 / FISH_CATCH_MS as f32;
            let (pace, sway) = match kind {
                Drop::Minnow => (1.2, 0.05),
                Drop::Gold => (1.3, 0.0),
                Drop::Jelly => (0.75, 0.05),
                _ => (1.0, 0.0),
            };
            self.falling[i] = FallingItem {
                born: now,
                x: random_range((x - near).max(22), (x + near).min(W - 22)) as f32,
                y: 34.0,
                speed: speed * pace,
                sway,
                kind,
            };
            self.next_drop = now.wrapping_add(if rush {
                250
            } else {
                410.max(840 - (age / 55) as i32) as u32
            });
        }
        if age > GULL_FROM_MS && playing && now.wrapping_sub(self.gull_at) > GULL_MS + 3000 {
            self.gull_at = now;
            self.gull_fed = false;
        }
        let gull = self.gull_x(now);
        let time = frame as f32 * if slow { 0.45 } else { 1.0 };
        for i in 0..self.falling.len() {
            if !playing || self.falling[i].born == 0 {
                continue;
            }
            let item = &mut self.falling[i];
            let swing = cosf(now.wrapping_sub(item.born) as f32 * 0.007) * item.sway;
            item.y += time * item.speed;
            item.x = constrain(
                item.x + time * (swing + Self::fish_wind(age)),
                16.0,
                (W - 16) as f32,
            );
            let item = *item;
            let y = lround(item.y);
            let food = matches!(item.kind, Drop::Fish | Drop::Minnow | Drop::Gold);
            if food
                && !self.gull_fed
                && fabsf(item.x - gull as f32) < 13.0
                && (y - GULL_Y).abs() < 12
            {
                self.gull_fed = true;
                self.falling[i].born = 0;
            } else if (FLOOR_Y - 28..=FLOOR_Y - 9).contains(&y)
                && fabsf(self.hunt_cat_x - item.x) < 20.0
            {
                self.catch_drop(item, now);
                self.falling[i].born = 0;
            } else if y > FLOOR_Y + 7 {
                self.falling[i].born = 0;
                if food && !rush {
                    self.fish_row = 0;
                }
            }
        }
        if !playing {
            self.close_round();
        }
        let storm = deck::ramp(
            age as f32,
            FISH_WIND_MS as f32,
            FISH_STORM_MS as f32 + 1500.0,
        ) * 0.25;
        let sky = move |color: u16| blend(color, rgb(62, 78, 112), storm);

        self.present(PLAY_Y, PLAY_H, |ui, g| {
            // Keep the center of the lake quiet so falling fish and boots stay visible.
            g.fill_screen(sky(rgb(227, 241, 231)));
            g.fill_ellipse(42, 52, 111, 23, sky(rgb(149, 190, 172)));
            g.fill_ellipse(196, 55, 118, 25, sky(rgb(157, 197, 186)));
            g.fill_ellipse(72, 58, 83, 18, sky(rgb(111, 160, 144)));
            g.fill_ellipse(200, 59, 68, 16, sky(rgb(101, 150, 137)));
            let mut x = 8;
            while x < W {
                let height = 8 + (x * 7) % 13;
                g.fill_triangle(x - 5, 62, x + 5, 62, x, 62 - height, sky(rgb(78, 133, 113)));
                x += 17;
            }
            let near_water = sky(rgb(93, 164, 183));
            let far_water = sky(rgb(166, 211, 213));
            let mut y = 62;
            while y < 160 {
                g.fill_rect(
                    0,
                    y,
                    W,
                    7.min(160 - y),
                    blend(far_water, near_water, (y - 62) as f32 / 98.0),
                );
                y += 7;
            }
            for i in 0..15 {
                let x = 8 + (i * 53) % 207;
                let y = 68 + (i * 23) % 85;
                g.draw_fast_hline(x, y, 8 + i % 4 * 4, sky(rgb(165, 211, 215)));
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
            let wind = Self::fish_wind(age);
            if fabsf(wind) > 0.012 && playing {
                let drift = lround(wind * 900.0);
                for i in 0..9 {
                    let x = ((i * 67 + (now / 9) as i32 * wind.signum() as i32).rem_euclid(W + 40))
                        - 20;
                    let y = 48 + (i * 29) % 96;
                    g.draw_line(x, y, x + drift, y + 1, rgb(232, 244, 246));
                    if age >= FISH_STORM_MS {
                        let fall = (y * 3 + (now / 4) as i32) % 110;
                        g.draw_line(x, 42 + fall, x + drift / 5, 51 + fall, rgb(178, 206, 228));
                    }
                }
            }
            for item in &ui.falling {
                if !playing || item.born == 0 {
                    continue;
                }
                let (x, y) = (lround(item.x), lround(item.y));
                match item.kind {
                    Drop::Boot => {
                        g.fill_round_rect(x - 5, y - 9, 10, 16, 2, rgb(99, 69, 60));
                        g.fill_round_rect(x - 12, y + 1, 17, 7, 3, rgb(99, 69, 60));
                        g.draw_fast_hline(x - 4, y - 6, 8, pal::WHITE);
                    }
                    Drop::Fish => {
                        let look = [FishLook::Clown, FishLook::Coral, FishLook::Koi]
                            [(item.born / 7 % 3) as usize];
                        draw_lake_fish(g, x, y, look, now);
                    }
                    Drop::Minnow => draw_lake_fish(g, x, y, FishLook::Minnow, now),
                    Drop::Gold => {
                        draw_lake_fish(g, x, y, FishLook::Gold, now);
                        deck::sparkle(g, x + 9, y - 9, 3, CREAM);
                    }
                    Drop::Jelly => {
                        let wave = lround(sinf(now as f32 * 0.012) * 2.0);
                        for leg in [-6, -2, 2, 6] {
                            g.draw_line(x + leg, y, x + leg + wave, y + 10, rgb(112, 60, 170));
                        }
                        g.fill_ellipse(x, y - 3, 10, 8, rgb(112, 60, 170));
                        g.fill_ellipse(x, y - 4, 8, 6, rgb(176, 124, 226));
                        g.fill_rect(x - 10, y + 1, 21, 3, rgb(112, 60, 170));
                        g.fill_rect(x - 4, y - 4, 2, 3, pal::INK);
                        g.fill_rect(x + 3, y - 4, 2, 3, pal::INK);
                    }
                    Drop::Bubble => {
                        g.fill_circle(x, y, 10, rgb(214, 240, 250));
                        g.draw_ellipse(x, y, 10, 10, rgb(74, 130, 176));
                        g.fill_circle(x - 3, y - 4, 2, pal::WHITE);
                        // Clock hands: it slows time.
                        g.draw_fast_vline(x, y - 5, 6, HEADER_BG);
                        g.draw_fast_hline(x, y, 4, HEADER_BG);
                    }
                }
            }

            if playing && age > GULL_FROM_MS && (-30..W + 30).contains(&gull) {
                let flap = lround(sinf(now as f32 * 0.016) * 7.0);
                if ui.gull_fed {
                    draw_lake_fish(g, gull + 13, GULL_Y + 7, FishLook::Coral, now);
                }
                for side in [-1, 1] {
                    g.fill_triangle(
                        gull + side * 4,
                        GULL_Y - 2,
                        gull + side * 4,
                        GULL_Y + 3,
                        gull + side * 19,
                        GULL_Y - 4 - flap,
                        rgb(150, 164, 184),
                    );
                }
                g.fill_ellipse(gull, GULL_Y, 10, 5, pal::WHITE);
                g.fill_circle(gull + 9, GULL_Y - 3, 4, pal::WHITE);
                g.fill_triangle(
                    gull + 12,
                    GULL_Y - 4,
                    gull + 12,
                    GULL_Y,
                    gull + 18,
                    GULL_Y - 1,
                    deck::GOLD,
                );
                g.fill_rect(gull + 10, GULL_Y - 5, 2, 2, pal::INK);
            }

            let selected = ui.pet.selected();
            let mut pose = CatPose {
                scale: cat_scale(ui.pet.stage()),
                ..CatPose::default()
            };
            dress_cat(&mut pose, &ui.pet, selected);
            pose.mouth = if stunned {
                art::Mouth::Frown
            } else {
                art::Mouth::Smile
            };
            let hop = victory_hop(age, FISH_CATCH_MS, ui.fish_score);
            art::draw_cat_pose(
                g,
                lround(ui.hunt_cat_x),
                FLOOR_Y - hop,
                &pose,
                0.0,
                0.0,
                1.0f32.min(fabsf(dx) * 0.28),
                if dx < 0.0 { -1 } else { 1 },
                ui.hunt_cat_x * 0.29,
                0.0,
                false,
            );
            ui.draw_points(g, now);
            ui.draw_countdown(g, now);
            if !playing {
                ui.draw_result(g);
                return;
            }
            g.set_font(Font::Font2);
            g.set_text_color(pal::INK);
            g.set_text_datum(Datum::MiddleCenter);
            g.fill_round_rect(50, 2, W - 100, 34, 9, HEADER_BG);
            g.set_text_color(CREAM);
            let row = text!(24, "{} in a row", ui.fish_row);
            let hint = if stunned {
                "Slowed!"
            } else if rush {
                g.fill_round_rect(50, 2, W - 100, 34, 9, deck::GOLD);
                g.set_text_color(pal::INK);
                "Fish rush!"
            } else if slow {
                "Time slows down"
            } else if (FISH_WIND_MS..FISH_WIND_MS + 1500).contains(&age) {
                "Wind is coming up!"
            } else if (FISH_STORM_MS..FISH_STORM_MS + 1500).contains(&age) {
                "Storm!"
            } else if ui.fish_row >= 2 {
                row.as_str()
            } else {
                "Drag to move"
            };
            g.draw_string(hint, W / 2, 11);
            let status = text!(
                38,
                "{} points   {} s",
                ui.fish_score,
                (FISH_CATCH_MS - age).div_ceil(1000)
            );
            g.draw_string(status.as_str(), W / 2, 27);
        });
    }

    fn duo_difficulty(&self) -> DuoDifficulty {
        // Endless is the same for everyone, so best scores compare.
        if if self.mode == Mode::TreatTeam {
            self.treats.endless
        } else {
            self.rally.endless
        } {
            return DuoDifficulty::Normal;
        }
        self.duo_difficulty[(self.mode == Mode::TreatTeam) as usize]
    }

    fn press_duo_difficulty(&mut self, x: i32, y: i32) -> bool {
        if !(PLAY_Y + DUO_DIFFICULTY_Y..PLAY_Y + DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H).contains(&y) {
            return false;
        }
        for i in 0..3 {
            if x >= BTN_X[i] && x < BTN_X[i] + BTN_W {
                self.duo_difficulty[(self.mode == Mode::TreatTeam) as usize] = [
                    DuoDifficulty::Easy,
                    DuoDifficulty::Normal,
                    DuoDifficulty::Hard,
                ][i];
            }
        }
        true
    }

    fn draw_duo_difficulty(&self, g: &mut Gfx) {
        let labels = ["Easy", "Normal", "Hard"];
        g.set_font(Font::Font2);
        g.set_text_datum(Datum::MiddleCenter);
        g.set_text_color(CREAM);
        for i in 0..3 {
            let color = if i == self.duo_difficulty() as usize {
                rgb(78, 119, 106)
            } else {
                BUTTON
            };
            g.fill_round_rect(
                BTN_X[i],
                DUO_DIFFICULTY_Y,
                BTN_W,
                DUO_DIFFICULTY_H,
                6,
                color,
            );
            g.draw_string(
                labels[i],
                BTN_X[i] + BTN_W / 2,
                DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H / 2,
            );
        }
    }

    fn rally_ball_count(&self) -> usize {
        if self.duo_difficulty() == DuoDifficulty::Hard {
            2
        } else {
            1
        }
    }

    fn rally_flight_ms(&self) -> i32 {
        const OPENING: [i32; 3] = [1550, 1350, 1500];
        OPENING[self.duo_difficulty() as usize]
            - 7.min(self.rally.hits as i32) * 80
            - (self.rally.hits as i32 - RALLY_GOAL).clamp(0, 24) * 14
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
                    self.first_play();
                    self.keep_score(
                        if self.rally.endless {
                            "What a rally!"
                        } else {
                            "Rally over"
                        },
                        self.rally.hits,
                        0,
                    );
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
        let x = lround(
            ball.from_x as f32
                + (RALLY_CONTACT_X[ball.right as usize] - ball.from_x) as f32 * progress,
        );
        let y = lround(
            ball.from_y as f32 + (RALLY_PAWS_Y - ball.from_y) as f32 * progress
                - sinf(progress * PI) * if id != 0 { 66.0 } else { 36.0 },
        );
        (x, y)
    }

    fn draw_duo_buttons(&mut self, phase: DuoPhase) {
        self.present_band(PLAY_Y + PLAY_H, 320, |_, g| {
            g.fill_screen(BG);
            g.set_text_datum(Datum::MiddleCenter);
            g.set_font(Font::SansBold9);
            g.set_text_color(CREAM);
            g.fill_round_rect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, BUTTON);
            g.fill_round_rect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, BUTTON);
            let label = match phase {
                DuoPhase::Ready => "Start",
                DuoPhase::Playing => "Retry",
                DuoPhase::Won => "Endless",
                DuoPhase::Lost => "Setup",
            };
            g.draw_string(label, 63, BACK_ROW_Y + OPTION_ROW_H / 2);
            g.draw_string("Exit", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
        });
    }

    pub(super) fn press_yarn_rally(&mut self, x: i32, y: i32, now: u32) {
        if (BACK_ROW_Y..BACK_ROW_Y + OPTION_ROW_H).contains(&y) {
            if self.rally.endless {
                self.pet
                    .record_score(self.game_index() as u8, self.rally.hits); // also when leaving halfway
            }
            if (128..226).contains(&x) {
                self.mode = Mode::Play;
                self.redraw_all();
            } else if (14..112).contains(&x) {
                let phase = self.rally.phase;
                let hits = if phase == DuoPhase::Won {
                    self.rally.hits
                } else {
                    0
                };
                self.rally = Rally {
                    other: self.rally.other,
                    endless: hits != 0,
                    hits,
                    ..Rally::default()
                };
                if phase != DuoPhase::Lost {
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
        if !(PLAY_Y + 42..PLAY_Y + PLAY_H).contains(&y) {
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
            let remaining = ball
                .flight_at
                .wrapping_add(ball.duration as u32)
                .wrapping_sub(now);
            if remaining >= least_time {
                continue;
            }
            chosen = Some(i);
            least_time = remaining;
        }
        let Some(chosen) = chosen else { return };
        let (fx, fy) =
            self.rally_ball_position(chosen, rally_progress(&self.rally.balls[chosen], now));
        let duration = {
            self.rally.hits = self.rally.hits.saturating_add(1);
            self.rally_flight_ms() as u16
        };
        let ball = &mut self.rally.balls[chosen];
        ball.from_x = fx;
        ball.from_y = fy;
        ball.flight_at = now;
        ball.right = !right;
        ball.duration = duration;
        self.rally.hit_at[right as usize] = now;
        if self.rally.hits as i32 == RALLY_GOAL && !self.rally.endless {
            self.rally.phase = DuoPhase::Won;
            self.pet.reward_duo_game(self.rally.other);
            self.fulfill_play_with_cat(self.rally.other);
            self.first_play();
            self.keep_score("Rally won!", self.rally.hits, 4);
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
        self.present(PLAY_Y, PLAY_H, |ui, g| {
            let wall = rgb(215, 226, 216);
            let floor = rgb(215, 179, 139);
            let stripe = rgb(161, 112, 106);
            let carpet = rgb(106, 141, 149);
            g.fill_screen(wall);
            g.fill_rect(0, 112, W, PLAY_H - 112, floor);
            g.fill_rect(0, 106, W, 6, rgb(172, 152, 136));
            let mut y = 116;
            while y < PLAY_H {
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
                let cat = if right {
                    ui.rally.other
                } else {
                    ui.pet.selected()
                };
                let mat = if right { stripe } else { rgb(78, 121, 154) };
                g.fill_ellipse(x, y + 6, 31, 9, if target[i] { pal::YELLOW } else { mat });
                g.draw_ellipse(x, y + 6, 27, 6, pal::PAPER);
                let mut pose = CatPose {
                    scale: 0.46,
                    ..CatPose::default()
                };
                dress_cat(&mut pose, &ui.pet, cat);
                let hop = if swat {
                    sinf(now.wrapping_sub(hit_at) as f32 * PI / 260.0)
                } else {
                    0.0
                };
                art::draw_cat_pose(
                    g,
                    x,
                    y - lround(hop * 12.0),
                    &pose,
                    0.0,
                    0.0,
                    hop * 0.5,
                    if right { -1 } else { 1 },
                    0.0,
                    hop,
                    false,
                );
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
                    art::draw_ball(
                        g,
                        x,
                        y,
                        8,
                        if i != 0 {
                            rgb(88, 147, 207)
                        } else {
                            rgb(211, 94, 123)
                        },
                    );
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
                g.draw_line(
                    x + 4,
                    RALLY_PAWS_Y - 18,
                    x + 7 + size,
                    RALLY_PAWS_Y - 20 - size,
                    pal::YELLOW,
                );
            }

            if matches!(ui.rally.phase, DuoPhase::Won | DuoPhase::Lost) {
                ui.draw_result(g);
                return;
            }
            g.fill_round_rect(27, 3, W - 54, 38, 8, HEADER_BG);
            g.set_font(Font::SansBold9);
            g.set_text_color(CREAM);
            g.set_text_datum(Datum::MiddleCenter);
            let title = match ui.rally.phase {
                _ if waiting && ui.rally.misses != 0 => "Missed. New serve",
                _ if ui.rally.endless => "Endless rally",
                _ => "Yarn Rally",
            };
            g.draw_string(title, W / 2, 14);
            g.set_font(Font::Font0);
            if ui.rally.phase == DuoPhase::Ready {
                g.draw_string("Tap right cat to switch", W / 2, 31);
                ui.draw_duo_difficulty(g);
            } else {
                let guide = if ui.rally.endless {
                    text!(
                        40,
                        "{}   Best {}   Misses {}/{}",
                        ui.rally.hits,
                        ui.pet.life().best[4].max(ui.rally.hits),
                        ui.rally.misses,
                        RALLY_MISS_LIMIT
                    )
                } else {
                    text!(
                        40,
                        "Returns {}/{}   Misses {}/{}",
                        ui.rally.hits,
                        RALLY_GOAL,
                        ui.rally.misses,
                        RALLY_MISS_LIMIT
                    )
                };
                g.draw_string(guide.as_str(), W / 2, 31);
            }
        });
    }

    fn treat_fall_ms(&self, lane: usize) -> i32 {
        const OPENING: [i32; 3] = [1470, 1330, 1210];
        let wave = self.treats.wave as i32;
        let fall = OPENING[self.duo_difficulty() as usize]
            - 9.min(wave) * 65
            - (wave - 9).clamp(0, 45) * 9;
        if self.treats.gold & (1 << lane) != 0 {
            fall * 7 / 10
        } else {
            fall
        }
    }

    fn serve_treats(&mut self, now: u32) {
        let difficulty = self.duo_difficulty();
        let t = &self.treats;
        let room_for_two = (t.endless || (t.caught as i32) + 1 < TREAT_GOAL)
            && (t.missed as i32) + 1 < TREAT_MISS_LIMIT;
        let pair = room_for_two
            && (difficulty == DuoDifficulty::Hard
                || if difficulty == DuoDifficulty::Normal {
                    t.wave % 2 == 1
                } else {
                    t.wave % 3 == 2
                });
        let first = random(2) as u8;
        self.treats.first_lane = first;
        self.treats.lanes = if pair { 3 } else { 1 << first };
        self.treats.gold = if !pair && self.treats.wave >= 3 && random(4) == 0 {
            1 << first
        } else {
            0
        };
        self.treats.drop_at[first as usize] = now.wrapping_add(420);
        let stagger = match difficulty {
            DuoDifficulty::Hard => 240,
            DuoDifficulty::Normal => 390,
            DuoDifficulty::Easy => 0,
        };
        self.treats.drop_at[(first == 0) as usize] = now.wrapping_add(420 + stagger);
        if pair
            && difficulty != DuoDifficulty::Easy
            && (difficulty == DuoDifficulty::Hard || random(2) != 0)
        {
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
        let chicken_lane: u8 = if self.treats.swapped { 1 } else { 2 };
        let first = self.treats.first_lane as usize;
        for lane in [first, (first == 0) as usize] {
            let fall = self.treat_fall_ms(lane);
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
                t.caught = t
                    .caught
                    .saturating_add(if t.gold & bit != 0 { 3 } else { 1 });
            } else if t.gold & bit == 0 {
                t.missed += 1;
            }
        }
        if self.treats.caught as i32 >= TREAT_GOAL && !self.treats.endless {
            self.treats.phase = DuoPhase::Won;
            self.pet.reward_duo_game(self.treats.other);
            self.fulfill_play_with_cat(self.treats.other);
            self.first_play();
            self.keep_score("All fed!", self.treats.caught, 4);
            self.draw_duo_buttons(self.treats.phase);
        } else if self.treats.missed as i32 >= TREAT_MISS_LIMIT {
            self.treats.phase = DuoPhase::Lost;
            self.first_play();
            self.keep_score(
                if self.treats.endless {
                    "What a feast!"
                } else {
                    "Kitchen closed"
                },
                self.treats.caught,
                0,
            );
            self.draw_duo_buttons(self.treats.phase);
        } else if self.treats.lanes == 0 {
            self.treats.wave = self.treats.wave.saturating_add(1);
            self.serve_treats(now);
        }
    }

    pub(super) fn press_treat_team(&mut self, x: i32, y: i32, now: u32) {
        if (BACK_ROW_Y..BACK_ROW_Y + OPTION_ROW_H).contains(&y) {
            if self.treats.endless {
                self.pet
                    .record_score(self.game_index() as u8, self.treats.caught); // also when leaving halfway
            }
            if (128..226).contains(&x) {
                self.mode = Mode::Play;
                self.redraw_all();
            } else if (14..112).contains(&x) {
                let TreatTeam {
                    phase,
                    other,
                    caught,
                    wave,
                    ..
                } = self.treats;
                self.treats = TreatTeam {
                    other,
                    ..TreatTeam::default()
                };
                if phase == DuoPhase::Won {
                    self.treats = TreatTeam {
                        endless: true,
                        caught,
                        wave,
                        ..self.treats
                    };
                }
                if phase != DuoPhase::Lost {
                    self.treats.phase = DuoPhase::Playing;
                    self.serve_treats(now);
                }
                self.draw_duo_buttons(self.treats.phase);
                self.draw_treat_team(now);
            }
            return;
        }
        if !(PLAY_Y + 42..PLAY_Y + PLAY_H).contains(&y) {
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
        self.present(PLAY_Y, PLAY_H, |ui, g| {
            let treat = |g: &mut Gfx, x: i32, y: i32, chicken: bool, size: i32| {
                if chicken {
                    art::wide_line(
                        g,
                        x - size / 2,
                        y + 2,
                        x - size,
                        y + size / 2,
                        3.0,
                        pal::PAPER,
                    );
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
            g.fill_rect(0, 124, W, PLAY_H - 124, rgb(191, 150, 129));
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
            while y < PLAY_H {
                g.draw_fast_hline(0, y, W, rgb(170, 129, 115));
                g.draw_fast_vline(
                    if y % 2 != 0 { 118 } else { 121 },
                    y,
                    17,
                    rgb(170, 129, 115),
                );
                y += 17;
            }

            if t.phase == DuoPhase::Playing {
                for lane in 0..2 {
                    let fall = ui.treat_fall_ms(lane);
                    let elapsed = now.wrapping_sub(t.drop_at[lane]) as i32;
                    if t.lanes & (1 << lane) == 0 || elapsed < 0 {
                        continue;
                    }
                    let y = 48 + lround(((TREAT_LINE_Y - 48) * elapsed) as f32 / fall as f32);
                    if t.gold & (1 << lane) != 0 {
                        g.fill_circle(TREAT_LANES_X[lane], y, 15, deck::GOLD);
                        deck::sparkle(g, TREAT_LANES_X[lane] + 13, y - 12, 4, deck::GOLD_DARK);
                    }
                    treat(g, TREAT_LANES_X[lane], y, t.chicken & (1 << lane) != 0, 10);
                }
            }
            let mv = if t.swapping {
                1.0f32.min(now.wrapping_sub(t.swap_at) as f32 / TREAT_SWAP_MS as f32)
            } else {
                1.0
            };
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
                dress_cat(&mut pose, &ui.pet, id);
                pose.scale = 0.43;
                art::draw_cat_pose(
                    g,
                    x,
                    floor,
                    &pose,
                    0.0,
                    0.0,
                    hop * 0.45,
                    if lane != 0 { -1 } else { 1 },
                    mv * 2.0 * PI,
                    0.0,
                    false,
                );
                g.fill_round_rect(
                    x - 13,
                    floor + 2,
                    26,
                    16,
                    5,
                    if cat != 0 {
                        rgb(242, 209, 152)
                    } else {
                        rgb(192, 220, 232)
                    },
                );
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
                g.fill_round_rect(
                    x - 24,
                    96,
                    48,
                    20,
                    5,
                    if caught {
                        rgb(183, 222, 155)
                    } else {
                        rgb(236, 172, 159)
                    },
                );
                g.set_text_color(pal::INK);
                g.draw_string(if caught { "Yum!" } else { "Miss" }, x, 106);
            }

            if matches!(t.phase, DuoPhase::Won | DuoPhase::Lost) {
                ui.draw_result(g);
                return;
            }
            g.fill_round_rect(28, 2, W - 56, 39, 8, HEADER_BG);
            g.set_font(Font::SansBold9);
            g.set_text_color(CREAM);
            g.set_text_datum(Datum::MiddleCenter);
            let title = if t.endless {
                "Endless treats"
            } else {
                "Treat Team"
            };
            g.draw_string(title, W / 2, 14);
            g.set_font(Font::Font0);
            if t.phase == DuoPhase::Ready {
                g.draw_string("Tap right cat to switch", W / 2, 31);
                ui.draw_duo_difficulty(g);
            } else if t.phase == DuoPhase::Playing && t.wave == 0 && t.caught == 0 && t.missed == 0
            {
                g.draw_string("Tap to swap lanes", W / 2, 31);
            } else {
                let guide = if t.endless {
                    text!(
                        40,
                        "{}   Best {}   Misses {}/{}",
                        t.caught,
                        ui.pet.life().best[5].max(t.caught),
                        t.missed,
                        TREAT_MISS_LIMIT
                    )
                } else {
                    text!(
                        40,
                        "Caught {}/{}   Misses {}/{}",
                        t.caught,
                        TREAT_GOAL,
                        t.missed,
                        TREAT_MISS_LIMIT
                    )
                };
                g.draw_string(guide.as_str(), W / 2, 31);
            }
        });
    }

    pub(super) fn board_geometry(&self) -> BoardGeometry {
        if self.mode == Mode::Maze {
            return BoardGeometry {
                width: MAZE_W as i32,
                height: MAZE_H as i32,
                tile: maze::TILE,
                left: (W - MAZE_W as i32 * maze::TILE) / 2,
            };
        }
        BoardGeometry {
            width: BOARD_W,
            height: BOARD_H,
            tile: TILE,
            left: BOARD_X,
        }
    }

    pub(super) fn board_step_ms(&self) -> u32 {
        if self.mode == Mode::Maze {
            BOARD_STEP_MS
        } else {
            self.toys.step_ms()
        }
    }

    pub(super) fn reset_board(&mut self, now: u32) {
        self.board_move_at = now.wrapping_sub(1000); // nothing gliding
        self.board_complete_at = 0;
        self.board_blocked_until = 0;
        self.board_opened_at = now;
        self.queued_tile = -1;
    }

    /// A tap or hold in line with the cat walks one tile that way.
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
        let cat = if self.mode == Mode::Maze {
            self.maze.cat as i32
        } else {
            self.toys.board.now.cat as i32
        };
        let gap_x = tap_x - cat % grid.width;
        let gap_y = tap_y - cat / grid.width;
        if (gap_x != 0) == (gap_y != 0) {
            return;
        }
        if now.wrapping_sub(self.board_move_at) < self.board_step_ms() {
            self.queued_tile = (tap_y * grid.width + tap_x) as i16;
            return;
        }
        let step = gap_x.signum() + gap_y.signum() * grid.width;
        if self.mode == Mode::Maze {
            self.step_maze(step as i16, now);
        } else {
            self.step_toys(step as i8, now);
        }
    }

    /// Title and one line above a board.
    pub(super) fn draw_board_text(&self, g: &mut Gfx, title: &str, line: &str) {
        deck::center(g, Font::SansBold9, CREAM, title, W / 2, 12);
        deck::center(g, Font::Font0, CREAM, line, W / 2, 25);
    }

    /// The selected cat on a board, its feet at x, y.
    pub(super) fn draw_board_cat(
        &self,
        g: &mut Gfx,
        x: i32,
        y: i32,
        scale: f32,
        step: f32,
        left: bool,
    ) {
        let mut pose = CatPose {
            scale,
            ..CatPose::default()
        };
        dress_cat(&mut pose, &self.pet, self.pet.selected());
        art::draw_cat_pose(
            g,
            x,
            y,
            &pose,
            0.0,
            0.0,
            sinf(step * PI) * 0.7,
            if left { -1 } else { 1 },
            step * 2.0 * PI,
            0.0,
            false,
        );
    }

    fn draw_garden(&self, g: &mut Gfx, now: u32) {
        let mut y = 0;
        while y < 100 {
            g.fill_rect(
                0,
                y,
                W,
                2,
                blend(rgb(146, 206, 240), rgb(255, 240, 214), y as f32 / 100.0),
            );
            y += 2;
        }
        for (start, y, speed) in [(70, 54, 110), (190, 64, 160)] {
            let x = (start + (now / speed) as i32) % (W + 70) - 35;
            g.fill_ellipse(x, y, 22, 5, rgb(255, 252, 248));
            g.fill_circle(x - 7, y - 4, 6, rgb(255, 252, 248));
            g.fill_circle(x + 5, y - 5, 8, rgb(255, 252, 248));
        }
        g.fill_ellipse(56, 112, 110, 32, rgb(186, 222, 200));
        g.fill_ellipse(204, 114, 104, 38, rgb(168, 212, 184));
        let mut x = -4;
        while x < W + 8 {
            let r = 7 + (x * 7 + 40) % 6;
            g.fill_circle(x, 106, r, rgb(136, 194, 160));
            x += 11;
        }

        // A low cream fence.
        let (board, side) = (rgb(250, 238, 220), rgb(212, 194, 186));
        for y in [102, 111] {
            g.fill_rect(0, y, W, 3, board);
            g.draw_fast_hline(0, y + 3, W, side);
        }
        for i in 0..18 {
            let x = i * 14 - 3;
            g.fill_rect(x, 98, 7, 23, board);
            g.fill_rect(x + 6, 98, 1, 23, side);
            g.fill_triangle(x, 98, x + 6, 98, x + 3, 94, board);
        }

        let mut y = 119;
        while y < PLAY_H {
            let near = (y - 119) as f32 / (PLAY_H - 119) as f32;
            g.fill_rect(
                0,
                y,
                W,
                2,
                blend(rgb(172, 220, 136), rgb(128, 194, 112), near),
            );
            y += 2;
        }
        // Sun on the middle of the lawn.
        for (rx, ry) in [(112, 32), (90, 24)] {
            for row in -ry / 2..=ry / 2 {
                let half =
                    lround(rx as f32 * sqrtf(1.0 - (row * row * 4) as f32 / (ry * ry + 1) as f32));
                g.fill_rect_alpha(
                    W / 2 - half,
                    162 + row * 2,
                    half * 2,
                    2,
                    50,
                    rgb(236, 246, 160),
                );
            }
        }

        // An old tree on the left, its crown behind the score.
        g.fill_ellipse(12, 131, 34, 5, rgb(136, 194, 118));
        g.fill_triangle(-8, 132, 26, 132, 8, 104, rgb(134, 92, 80));
        g.fill_rect(-2, 40, 17, 91, rgb(134, 92, 80));
        g.fill_rect(9, 40, 6, 90, rgb(110, 72, 70));
        g.draw_line(3, 80, 3, 100, rgb(164, 118, 98));
        let sway = lround(sinf(now as f32 * 0.0011) * 1.5);
        for (grow, color) in [
            (0, rgb(74, 146, 106)),
            (-3, rgb(100, 176, 118)),
            (-9, rgb(142, 208, 136)),
        ] {
            for (x, y, r) in [
                (0, 58, 20),
                (22, 62, 17),
                (40, 46, 16),
                (12, 38, 22),
                (34, 24, 18),
                (4, 14, 18),
            ] {
                g.fill_circle(x + sway + grow / 3, y + grow / 2, r + grow, color);
            }
        }

        sprites::BUSHES[1].draw(g, 58, 126, false);
        sprites::BUSHES[0].draw(g, 186, 127, false);
        sprites::BUSHES[1].draw(g, 224, 130, true);
        for (x, y) in [
            (46, 140),
            (84, 134),
            (110, 146),
            (142, 133),
            (168, 143),
            (203, 150),
            (28, 162),
            (76, 164),
            (157, 160),
            (222, 172),
            (120, 190),
        ] {
            sprites::TUFT.draw(g, x, y, x % 4 == 0);
        }
        let nod = |i: i32| lround(sinf(now as f32 * 0.0016 + i as f32) * 0.8);
        sprites::MUSHROOM.draw(g, 34, 139, false);
        sprites::LAVENDER.draw(g, 8 + nod(0), 150, false);
        sprites::DAISY.draw(g, 21 + nod(1), 156, false);
        sprites::TULIPS[0].draw(g, 208 + nod(2), 149, false);
        sprites::TULIPS[1].draw(g, 220 + nod(3), 153, false);
        sprites::TULIPS[0].draw(g, 233 + nod(4), 149, true);
    }

    fn draw_bug(&self, g: &mut Gfx, bug: &Bug, target: bool, now: u32) {
        let age = now.wrapping_sub(bug.born);
        let (x, y) = if target {
            (bug.x, bug.y)
        } else {
            bug.position(now)
        };
        let bee = bug.kind == BugKind::Bee;
        // Shadow on the grass; the higher up, the smaller.
        let ground = if bee {
            FLOOR_Y + 2
        } else {
            y + if bug.kind == BugKind::Ladybug { 10 } else { 17 }
        };
        let half = if bee { 6 } else { 11 };
        for (row, inset) in [(-1, 2), (0, 0), (1, 2)] {
            g.fill_rect_alpha(
                x - half + inset,
                ground + row,
                2 * (half - inset),
                1,
                70,
                rgb(30, 74, 66),
            );
        }
        if target {
            g.draw_ellipse(x, y, 20, 16, pal::WHITE);
            g.draw_ellipse(x, y, 19, 15, deck::GOLD);
        }
        let left = bug.position(now.wrapping_add(40)).0 < bug.position(now).0;
        match bug.kind {
            BugKind::Ladybug => sprites::LADYBUG[(age / 110 % 2) as usize].draw(g, x, y + 10, left),
            BugKind::Bee => sprites::BEE[(now / 45 % 2) as usize].draw(g, x, y + 12, left),
            BugKind::Butterfly => {
                sprites::BUTTERFLY[[0, 1, 2, 1][(age / 70 % 4) as usize]].draw(g, x, y + 11, false)
            }
        }
    }

    pub(super) fn draw_bug_hunt(&mut self, now: u32) {
        let waiting = (now.wrapping_sub(self.hunt_start) as i32) < 0;
        let elapsed = if waiting {
            0
        } else {
            now.wrapping_sub(self.hunt_start)
        };
        let direction = if self.hunt_pounce.to < self.hunt_pounce.from {
            -1
        } else {
            1
        };
        let mut frame = PounceFrame {
            travel: 0.0,
            lift: 0.0,
            reach: 0.0,
        };
        if self.hunt_pounce.active() {
            let p = self.hunt_pounce;
            let progress = 1.0f32.min(now.wrapping_sub(p.start) as f32 / p.duration as f32);
            frame = pounce_frame(progress);
            self.hunt_cat_x = p.from + (p.to - p.from) * frame.travel;
            if progress >= 1.0 {
                self.hunt_pounce.duration = 0;
                self.land_on(self.hunt_target as usize, now);
                self.hunt_target = -1;
            }
        }
        if !waiting && elapsed < HUNT_MS {
            self.spawn_bugs(now);
        }
        let finished = elapsed >= HUNT_MS && !self.hunt_pounce.active();
        if finished {
            self.close_round();
        }
        self.present(PLAY_Y, PLAY_H, |ui, g| {
            ui.draw_garden(g, now);
            let mut cat = CatPose {
                scale: cat_scale(ui.pet.stage()) * 0.84,
                ..CatPose::default()
            };
            let selected = ui.pet.selected();
            dress_cat(&mut cat, &ui.pet, selected);
            cat.look = (direction * 3) as i8;
            if ui.dazed(now) {
                cat.mouth = art::Mouth::Frown;
            }
            let jump = lround(frame.lift * 26.0) + victory_hop(elapsed, HUNT_MS, ui.caught);
            g.fill_ellipse(
                lround(ui.hunt_cat_x),
                FLOOR_Y,
                18 - jump / 3,
                4,
                rgb(106, 172, 104),
            );
            if elapsed < HUNT_MS || ui.hunt_pounce.active() {
                for (i, bug) in ui.bugs[..3].iter().enumerate().filter(|(_, bug)| bug.live) {
                    ui.draw_bug(g, bug, i as i32 == ui.hunt_target, now);
                }
            }
            art::draw_cat_pose(
                g,
                lround(ui.hunt_cat_x),
                FLOOR_Y - jump,
                &cat,
                0.0,
                0.0,
                frame.lift * 0.7,
                direction,
                0.0,
                frame.reach,
                false,
            );
            if elapsed < HUNT_MS || ui.hunt_pounce.active() {
                for (i, bug) in ui
                    .bugs
                    .iter()
                    .enumerate()
                    .skip(3)
                    .filter(|(_, bug)| bug.live)
                {
                    ui.draw_bug(g, bug, i as i32 == ui.hunt_target, now);
                }
            }
            if ui.catch_at != 0 && now.wrapping_sub(ui.catch_at) < 280 {
                let radius = 3 + (now.wrapping_sub(ui.catch_at) / 21) as i32;
                for side in [-1, 1] {
                    g.draw_line(
                        ui.catch_x + side * radius,
                        ui.catch_y - radius,
                        ui.catch_x + side * (radius + 4),
                        ui.catch_y - radius - 4,
                        pal::WHITE,
                    );
                }
            }
            if ui.dazed(now) {
                for i in 0..3 {
                    let turn = now as f32 * 0.006 + i as f32 * 2.0 * PI / 3.0;
                    let (x, y) = (
                        lround(ui.hunt_cat_x + cosf(turn) * 18.0),
                        FLOOR_Y - 50 + lround(sinf(turn) * 5.0),
                    );
                    deck::star(g, x, y, 5.0, deck::GOLD_DARK);
                }
            }
            ui.draw_points(g, now);
            ui.draw_countdown(g, now);
            if finished {
                ui.draw_result(g);
                return;
            }
            let combo = text!(24, "Quick! x{}", ui.combo);
            let quick = ui.combo >= 2 && now.wrapping_sub(ui.catch_at) < COMBO_MS;
            let hint = if ui.dazed(now) {
                "Ouch, a bee!"
            } else if quick {
                combo.as_str()
            } else if elapsed < 5000 {
                "Catch bugs, not bees"
            } else {
                "Tap a bug to pounce"
            };
            let status = text!(
                32,
                "{} points   {} s",
                ui.caught,
                HUNT_MS.saturating_sub(elapsed).div_ceil(1000)
            );
            g.fill_round_rect(40, 4, W - 80, 36, 8, HEADER_BG);
            deck::center(
                g,
                Font::Font2,
                if quick { deck::GOLD } else { CREAM },
                hint,
                W / 2,
                13,
            );
            deck::center(g, Font::Font2, CREAM, status.as_str(), W / 2, 30);
        });
    }
}
