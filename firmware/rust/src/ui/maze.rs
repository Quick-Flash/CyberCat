//! Mouse Maze: a dark maze, new every time, with a mouse that moves only when the cat does.

use super::games::{BoardGeometry, victory_hop};
use super::*;
use crate::math::sqrtf;

pub(super) const TILE: i32 = 17;
const COLS: i16 = MAZE_W as i16;
const TILES: usize = MAZE_W * MAZE_H;
/// The mouse notices a cat this many steps away.
const NOTICE: u8 = 5;
const GLOW_STEPS: u8 = 14;
const SQUEAK_MS: u32 = 1100;
const WALL: u8 = b'#';
const PATH: u8 = b' ';
const DOOR: u8 = b'D';
const FIREFLY: u8 = b'F';
const FAR: u8 = u8::MAX;
const NIGHT: u16 = rgb(15, 20, 46);

/// A soft round light: `color` over the picture, strongest in the middle.
fn glow(g: &mut Gfx, x: i32, y: i32, r: i32, color: u16) {
    for ring in 1..=3 {
        let r = r * ring / 3;
        for row in -r / 2..=r / 2 {
            let half = lround(sqrtf((r * r - 4 * row * row) as f32));
            g.fill_rect_alpha(x - half, y + row * 2, 2 * half + 1, 2, 46, color);
        }
    }
}

/// Night over the board except around the cat's lantern.
fn darken(g: &mut Gfx, area: (i32, i32, i32, i32), x: i32, y: i32, r: i32) {
    const BANDS: [(i32, u8); 4] = [(100, 172), (84, 122), (66, 74), (46, 34)];
    let (left, top, right, bottom) = area;
    let mut row = top;
    while row < bottom {
        if !g.misses(row, row + 2) {
            let mut inner = (left, right);
            let half = |percent: i32| {
                let (r, dy) = (r * percent / 100, row + 1 - y);
                if dy.abs() >= r {
                    0
                } else {
                    lround(sqrtf((r * r - dy * dy) as f32))
                }
            };
            for (percent, alpha) in BANDS {
                // From the last edge to this ring, on both sides.
                let half = half(percent);
                let (from, to) = if half == 0 {
                    (x, x)
                } else {
                    ((x - half).max(left), (x + half).min(right))
                };
                g.fill_rect_alpha(inner.0, row, from - inner.0, 2, alpha, NIGHT);
                g.fill_rect_alpha(to, row, inner.1 - to, 2, alpha, NIGHT);
                inner = (from, to);
                if half == 0 {
                    break;
                }
            }
        }
        row += 2;
    }
}

#[derive(Clone, Copy)]
pub(super) struct Maze {
    tiles: [u8; TILES],
    seen: [bool; TILES],
    pub cat: i16,
    cat_from: i16,
    mouse: i16,
    mouse_from: i16,
    /// Tiles the mouse left, newest first.
    prints: [i16; 7],
    doors: [i16; 2],
    steps: u16,
    /// Steps between cat and mouse at the start.
    distance: u8,
    run: u8,
    glow: u8,
    jumped: bool,
}

impl Maze {
    pub const EMPTY: Self = Self {
        tiles: [WALL; TILES],
        seen: [false; TILES],
        cat: 0,
        cat_from: 0,
        mouse: 0,
        mouse_from: 0,
        prints: [-1; 7],
        doors: [0; 2],
        steps: 0,
        distance: 0,
        run: 0,
        glow: 0,
        jumped: false,
    };

    fn tile(&self, at: i16) -> u8 {
        self.tiles[at as usize]
    }

    fn new() -> Self {
        loop {
            if let Some(maze) = Self::plan() {
                return maze;
            }
        }
    }

    /// None when there are no two dead ends for the cat doors.
    fn plan() -> Option<Self> {
        let mut maze = Self::EMPTY;
        maze.carve();
        maze.cat = Self::cell();
        let from_cat = maze.distances(maze.cat);
        let farthest = (0..TILES)
            .map(|i| from_cat[i])
            .filter(|&d| d != FAR)
            .max()
            .unwrap_or(0);
        maze.mouse = maze.free_cell(|at| from_cat[at as usize] >= farthest * 2 / 3);
        maze.distance = from_cat[maze.mouse as usize];
        let firefly = maze.free_cell(|at| from_cat[at as usize] >= 4);
        maze.tiles[firefly as usize] = FIREFLY;
        maze.doors = maze.door_places()?;
        for door in maze.doors {
            maze.tiles[door as usize] = DOOR;
        }
        maze.cat_from = maze.cat;
        maze.mouse_from = maze.mouse;
        maze.look();
        Some(maze)
    }

    /// The two free dead ends farthest apart, so a door never blocks a passage.
    fn door_places(&self) -> Option<[i16; 2]> {
        let dead_end = |&at: &i16| {
            self.tile(at) == PATH
                && at != self.cat
                && at != self.mouse
                && Self::DIRECTIONS
                    .iter()
                    .filter(|&&step| self.tile(at + step) != WALL)
                    .count()
                    == 1
        };
        let mut best = (0, None);
        for first in (0..TILES as i16).filter(dead_end) {
            let distance = self.distances(first);
            for second in (first + 1..TILES as i16).filter(dead_end) {
                if distance[second as usize] > best.0 {
                    best = (distance[second as usize], Some([first, second]));
                }
            }
        }
        best.1
    }

    /// A random crossing; walls stand between them.
    fn cell() -> i16 {
        (random(MAZE_H as i32 / 2) as i16 * 2 + 1) * COLS + random(MAZE_W as i32 / 2) as i16 * 2 + 1
    }

    fn free_cell(&self, fits: impl Fn(i16) -> bool) -> i16 {
        loop {
            let at = Self::cell();
            if self.tile(at) == PATH && at != self.cat && at != self.mouse && fits(at) {
                return at;
            }
        }
    }

    /// Digs passages to every crossing, then opens a few walls so there are ways around.
    fn carve(&mut self) {
        let mut trail = [0i16; TILES / 4 + 1];
        trail[0] = Self::cell();
        self.tiles[trail[0] as usize] = PATH;
        let mut length = 1;
        while length != 0 {
            let at = trail[length - 1];
            let first = random(4);
            let next = (0..4)
                .map(|i| Self::DIRECTIONS[((first + i) % 4) as usize])
                .find(|&step| Self::inside(at, step) && self.tile(at + 2 * step) == WALL);
            if let Some(step) = next {
                self.tiles[(at + step) as usize] = PATH;
                self.tiles[(at + 2 * step) as usize] = PATH;
                trail[length] = at + 2 * step;
                length += 1;
            } else {
                length -= 1;
            }
        }
        let mut openings = 0;
        while openings < 3 {
            let (at, step) = (Self::cell(), Self::DIRECTIONS[random(4) as usize]);
            if Self::inside(at, step) && self.tile(at + step) == WALL {
                self.tiles[(at + step) as usize] = PATH;
                openings += 1;
            }
        }
    }

    const DIRECTIONS: [i16; 4] = [1, COLS, -1, -COLS];

    /// Whether two tiles further is still within the outer wall.
    fn inside(at: i16, step: i16) -> bool {
        let (x, y) = (at % COLS, at / COLS);
        match step {
            1 => x + 2 < COLS - 1,
            -1 => x > 2,
            COLS => y + 2 < MAZE_H as i16 - 1,
            _ => y > 2,
        }
    }

    /// Steps from a tile to every other one, not counting the cat doors.
    fn distances(&self, from: i16) -> [u8; TILES] {
        let mut distance = [FAR; TILES];
        let mut queue = [0i16; TILES];
        queue[0] = from;
        distance[from as usize] = 0;
        let (mut head, mut tail) = (0, 1);
        while head < tail {
            let at = queue[head];
            head += 1;
            for step in Self::DIRECTIONS {
                let next = at + step;
                if self.tile(next) != WALL && distance[next as usize] == FAR {
                    distance[next as usize] = distance[at as usize] + 1;
                    queue[tail] = next;
                    tail += 1;
                }
            }
        }
        distance
    }

    fn caught(&self) -> bool {
        self.cat == self.mouse
    }

    /// One step of the cat, then the mouse. False at a wall.
    fn step(&mut self, step: i16) -> bool {
        let to = self.cat + step;
        if self.tile(to) == WALL {
            return false;
        }
        self.steps = self.steps.saturating_add(1);
        self.cat_from = self.cat;
        self.cat = to;
        self.mouse_from = self.mouse;
        self.glow = self.glow.saturating_sub(1);
        self.jumped = self.tile(to) == DOOR && !self.caught();
        if self.jumped {
            self.cat = self.doors[(to == self.doors[0]) as usize];
            self.cat_from = self.cat;
        }
        if self.tile(to) == FIREFLY {
            self.tiles[to as usize] = PATH;
            self.glow = GLOW_STEPS;
        }
        if !self.caught() {
            self.move_mouse();
        }
        self.look();
        true
    }

    /// A mouse that hears the cat runs away but rests every third step; otherwise it strolls.
    fn move_mouse(&mut self) {
        let distance = self.distances(self.cat);
        let here = distance[self.mouse as usize];
        if here <= NOTICE {
            self.run = (self.run + 1) % 3;
            if self.run == 0 {
                return;
            }
        }
        let first = random(4);
        let ways = (0..4)
            .map(|i| self.mouse + Self::DIRECTIONS[((first + i) % 4) as usize])
            .filter(|&at| self.tile(at) != WALL && at != self.cat);
        let next = if here <= NOTICE {
            ways.filter(|&at| distance[at as usize] > here)
                .max_by_key(|&at| distance[at as usize])
        } else if random(2) == 0 {
            ways.min_by_key(|&at| at == self.prints[0]) // turns back only in a dead end
        } else {
            None
        };
        if let Some(next) = next {
            self.prints.rotate_right(1);
            self.prints[0] = self.mouse;
            self.mouse = next;
        }
    }

    /// 0 dark to 3 bright, for a cat at `cat`.
    fn light(&self, x: i32, y: i32, cat: i16) -> u8 {
        let (cx, cy) = ((cat % COLS) as i32, (cat / COLS) as i32);
        let (dx, dy) = (x - cx, y - cy);
        let distance = dx.abs() + dy.abs();
        if self.glow != 0 && distance <= 6 {
            return 3 - (distance / 3).min(2) as u8;
        }
        if distance <= 1 {
            return (3 - distance) as u8;
        }
        if distance != 2 {
            return 0;
        }
        let open = |x: i32, y: i32| self.tile((y * COLS as i32 + x) as i16) != WALL;
        ((dx != 0 && open(cx + dx.signum(), cy)) || (dy != 0 && open(cx, cy + dy.signum()))) as u8
    }

    /// Lit tiles stay remembered.
    fn look(&mut self) {
        for at in 0..TILES as i16 {
            if self.light((at % COLS) as i32, (at / COLS) as i32, self.cat) != 0 {
                self.seen[at as usize] = true;
            }
        }
    }

    /// Most steps for three stars and for two.
    fn goals(&self) -> [u16; 2] {
        let distance = self.distance as u16;
        [distance * 3 / 2 + 10, distance * 5 / 2 + 20]
    }

    fn stars(&self) -> u8 {
        1 + self
            .goals()
            .iter()
            .filter(|&&goal| self.steps <= goal)
            .count() as u8
    }
}

impl Ui<'_> {
    pub(super) fn start_maze(&mut self, now: u32) {
        self.maze = Maze::new();
        self.squeak_at = now.max(1);
        self.squeak_tile = self.maze.mouse;
        self.reset_board(now);
        self.draw_game_header();
        self.draw_maze_buttons();
        self.draw_maze(now);
    }

    fn draw_maze_buttons(&mut self) {
        let done = self.board_complete_at != 0;
        self.present_band(PLAY_Y + PLAY_H, 320, |_, g| {
            g.fill_screen(BG);
            let (color, ink) = if done {
                (deck::GOLD, pal::INK)
            } else {
                (BUTTON, CREAM)
            };
            deck::button(
                g,
                14,
                BACK_ROW_Y,
                102,
                42,
                color,
                ink,
                if done { "Again" } else { "New maze" },
            );
            deck::button(g, 124, BACK_ROW_Y, 102, 42, BUTTON, CREAM, "Room");
        });
    }

    pub(super) fn press_maze_button(&mut self, x: i32, now: u32) {
        if x < W / 2 {
            self.start_game(Mode::Maze, now);
        } else {
            self.mode = Mode::Play;
            self.redraw_all();
        }
    }

    pub(super) fn step_maze(&mut self, step: i16, now: u32) {
        if !self.maze.step(step) {
            return;
        }
        self.queued_tile = -1;
        self.board_move_at = now;
        if self.maze.steps.is_multiple_of(4) {
            self.squeak_at = now.max(1);
            self.squeak_tile = self.maze.mouse;
        }
        if self.maze.caught() {
            self.board_complete_at = now;
            self.pet.reward_board_game();
            self.settle_play_reward(3);
            self.fulfill_wish(Wish::Play);
            self.first_play();
            self.keep_score("Mouse caught!", self.maze.stars(), 3);
            self.draw_maze_buttons();
        }
    }

    pub(super) fn draw_maze(&mut self, now: u32) {
        let grid = self.board_geometry();
        self.present(PLAY_Y, PLAY_H, |ui, g| ui.draw_maze_frame(g, grid, now));
    }

    fn draw_maze_frame(&self, g: &mut Gfx, grid: BoardGeometry, now: u32) {
        let maze = &self.maze;
        let glide =
            ease(1.0f32.min(now.wrapping_sub(self.board_move_at) as f32 / BOARD_STEP_MS as f32));
        let center = |at: i16| {
            (
                grid.left + (at % COLS) as i32 * TILE + TILE / 2,
                BOARD_Y + (at / COLS) as i32 * TILE + TILE / 2,
            )
        };
        let (fx, fy) = center(maze.cat_from);
        let (tx, ty) = center(maze.cat);
        let cat_x = lround(fx as f32 + (tx - fx) as f32 * glide);
        let cat_y = lround(fy as f32 + (ty - fy) as f32 * glide);
        let mut y = 0;
        while y < PLAY_H {
            g.fill_rect(
                0,
                y,
                W,
                10,
                blend(rgb(44, 54, 104), rgb(30, 66, 78), y as f32 / PLAY_H as f32),
            );
            y += 10;
        }
        g.fill_round_rect(19, 2, W - 38, 29, 8, HEADER_BG);
        let (right, bottom) = (grid.left + grid.width * TILE, BOARD_Y + grid.height * TILE);
        g.fill_round_rect(
            grid.left - 3,
            BOARD_Y - 3,
            right - grid.left + 6,
            bottom - BOARD_Y + 7,
            7,
            rgb(20, 40, 44),
        );
        for at in 0..TILES as i16 {
            self.draw_garden_tile(g, at, center(at));
        }
        let lantern = 38 + maze.glow.min(4) as i32 * 16 + lround(sinf(now as f32 * 0.004) * 1.5);
        darken(
            g,
            (grid.left, BOARD_Y, right, bottom),
            cat_x,
            cat_y,
            lantern,
        );
        for at in 0..TILES as i16 {
            self.draw_unseen(g, at, center(at));
        }
        for at in 0..TILES as i16 {
            if maze.tile(at) == FIREFLY {
                // Its glow shows in the dark.
                let (x, y) = center(at);
                let y = y + lround(sinf(now as f32 * 0.003) * 2.0);
                glow(
                    g,
                    x,
                    y,
                    13 + lround(sinf(now as f32 * 0.005) * 2.0),
                    rgb(214, 226, 96),
                );
                g.fill_circle(x, y, 2, rgb(255, 250, 176));
            }
        }
        if self.board_complete_at == 0 {
            self.draw_maze_mouse(g, now, glide, center);
        }
        let step = 1.0f32.min(now.wrapping_sub(self.board_move_at) as f32 / BOARD_STEP_MS as f32);
        let hop = if self.board_complete_at != 0 {
            victory_hop(now.wrapping_sub(self.board_complete_at), 0, 1) / 3
        } else {
            0
        };
        self.draw_board_cat(g, cat_x, cat_y + 8 - hop, 0.19, step, tx < fx);
        if self.board_complete_at != 0 {
            let score = text!(40, "{} steps", maze.steps);
            let line = match maze.goals().iter().rev().find(|&&goal| maze.steps > goal) {
                Some(goal) => text!(40, "+{} coins   Next star: {}", self.result.coins, goal),
                None => text!(40, "+{} coins   All stars!", self.result.coins),
            };
            self.draw_card(g, maze.stars(), score.as_str(), line.as_str());
            return;
        }
        let title = if maze.jumped {
            "Through the cat door!"
        } else if maze.glow != 0 {
            "Firefly light!"
        } else {
            "Find the mouse"
        };
        let line = if maze.steps < 4 {
            text!(40, "It moves only when you do")
        } else {
            text!(40, "Steps {}   3 stars: {}", maze.steps, maze.goals()[0])
        };
        self.draw_board_text(g, title, line.as_str());
    }

    /// Hedge, path or cat door in full light.
    fn draw_garden_tile(&self, g: &mut Gfx, at: i16, (cx, cy): (i32, i32)) {
        let maze = &self.maze;
        let (x, y) = ((at % COLS) as i32, (at / COLS) as i32);
        let (left, top) = (cx - TILE / 2, cy - TILE / 2);
        let edge = x == 0 || y == 0 || x == MAZE_W as i32 - 1 || y == MAZE_H as i32 - 1;
        if g.misses(top, top + TILE) || !(edge || maze.seen[at as usize]) {
            return;
        }
        let hedge = |dx: i32, dy: i32| {
            let (x, y) = (x + dx, y + dy);
            x < 0
                || y < 0
                || x >= MAZE_W as i32
                || y >= MAZE_H as i32
                || maze.tile((y * COLS as i32 + x) as i16) == WALL
        };
        let noise = (x * 31 + y * 17 + x * x * (3 + y * 5)) % 47;
        // Paving stones.
        g.fill_rect(left, top, TILE, TILE, rgb(150, 132, 112));
        let split = 5 + noise % 7;
        let tone = |n: i32| {
            [rgb(196, 176, 144), rgb(206, 188, 156), rgb(186, 164, 134)][((noise + n) % 3) as usize]
        };
        g.fill_round_rect(left, top, split, 8, 2, tone(0));
        g.fill_round_rect(left + split + 1, top, TILE - split - 1, 8, 2, tone(1));
        g.fill_round_rect(left, top + 9, TILE - split, 8, 2, tone(2));
        g.fill_round_rect(left + TILE - split + 1, top + 9, split - 1, 8, 2, tone(0));
        if maze.tile(at) != WALL {
            if noise % 5 == 0 {
                g.draw_line(left + 3, top + 16, left + 2, top + 12, rgb(84, 140, 84));
                g.draw_line(left + 4, top + 16, left + 6, top + 13, rgb(84, 140, 84));
            }
            if hedge(0, -1) {
                g.fill_rect_alpha(left, top, TILE, 5, 110, rgb(24, 40, 48)); // shade of the hedge above
            }
            if maze.tile(at) == DOOR {
                g.fill_round_rect(cx - 7, cy - 8, 15, 17, 6, rgb(96, 62, 50));
                g.fill_round_rect(cx - 5, cy - 6, 11, 15, 5, rgb(206, 130, 190));
                g.fill_round_rect(cx - 2, cy + 1, 5, 4, 1, CREAM);
                for (dx, dy) in [(-3, -2), (0, -3), (3, -2)] {
                    g.fill_rect(cx + dx, cy + dy, 2, 2, CREAM);
                }
            }
            if let Some(age) = maze.prints.iter().position(|&print| print == at) {
                let ink = blend(rgb(92, 62, 60), rgb(180, 160, 132), age as f32 * 0.11);
                for (dx, dy) in [(-4, -2), (-1, -4), (2, -2)] {
                    g.fill_rect(cx + dx, cy + dy, 2, 2, ink);
                }
                g.fill_round_rect(cx - 2, cy + 1, 5, 4, 1, ink);
            }
            return;
        }
        // The hedge reaches its neighbours and rounds off at open sides.
        let (dark, green, bright) = (rgb(28, 78, 62), rgb(52, 122, 82), rgb(104, 176, 104));
        let (west, east, north, south) = (hedge(-1, 0), hedge(1, 0), hedge(0, -1), hedge(0, 1));
        let shape = |g: &mut Gfx, grow: i32, color: u16| {
            g.fill_round_rect(
                left + 2 - grow,
                top + 1 - grow,
                TILE - 4 + 2 * grow,
                TILE - 3 + 2 * grow,
                5,
                color,
            );
            for (open, x, y, w, h) in [
                (west, left, top + 1 - grow, 7, TILE - 3 + 2 * grow),
                (
                    east,
                    left + TILE - 7,
                    top + 1 - grow,
                    7,
                    TILE - 3 + 2 * grow,
                ),
                (north, left + 2 - grow, top, TILE - 4 + 2 * grow, 7),
                (
                    south,
                    left + 2 - grow,
                    top + TILE - 7,
                    TILE - 4 + 2 * grow,
                    7,
                ),
            ] {
                if open {
                    g.fill_rect(x, y, w, h, color);
                }
            }
        };
        shape(g, 1, dark);
        shape(g, 0, green);
        if !south {
            g.fill_rect(
                left + if west { 0 } else { 3 },
                top + TILE - 5,
                TILE - if west { 0 } else { 3 } - if east { 0 } else { 3 },
                3,
                dark,
            );
        }
        if !north {
            g.fill_rect(
                left + if west { 0 } else { 4 },
                top + 1,
                TILE - if west { 0 } else { 4 } - if east { 0 } else { 4 },
                2,
                bright,
            );
        }
        for leaf in 0..5 {
            let (lx, ly) = (
                left + 3 + (noise * 5 + leaf * 7) % 11,
                top + 4 + (noise * 3 + leaf * 5) % 8,
            );
            let color = if leaf % 2 == 0 {
                blend(green, bright, 0.55)
            } else {
                blend(green, dark, 0.5)
            };
            g.fill_rect(lx, ly, 3, 1, color);
            g.fill_rect(lx + 1, ly - 1, 1, 3, color);
        }
        if noise % 6 == 0 {
            let petal = if noise % 4 == 0 {
                rgb(250, 176, 200)
            } else {
                rgb(250, 240, 224)
            };
            let (fx, fy) = (cx - 2 + noise % 5, cy - 1);
            for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
                g.fill_rect(fx + dx, fy + dy, 2, 2, petal);
            }
            g.fill_rect(fx, fy, 2, 2, deck::GOLD);
        }
    }

    /// Unexplored tiles, with their edges fading over the explored ones.
    fn draw_unseen(&self, g: &mut Gfx, at: i16, (cx, cy): (i32, i32)) {
        let maze = &self.maze;
        let (x, y) = ((at % COLS) as i32, (at / COLS) as i32);
        let (left, top) = (cx - TILE / 2, cy - TILE / 2);
        let hidden = |x: i32, y: i32| {
            x > 0
                && y > 0
                && x < MAZE_W as i32 - 1
                && y < MAZE_H as i32 - 1
                && !maze.seen[(y * COLS as i32 + x) as usize]
        };
        if g.misses(top - 6, top + TILE + 6) {
            return;
        }
        if hidden(x, y) {
            g.fill_rect(left, top, TILE, TILE, NIGHT);
            let noise = (x * 53 + y * 31 + x * y * 7) % 29;
            if noise % 4 == 0 {
                g.draw_pixel(left + noise % 15, top + noise * 3 % 15, rgb(70, 82, 130));
            }
            return;
        }
        for (depth, alpha) in [(3, 150), (6, 90)] {
            if hidden(x - 1, y) {
                g.fill_rect_alpha(left, top, depth, TILE, alpha, NIGHT);
            }
            if hidden(x + 1, y) {
                g.fill_rect_alpha(left + TILE - depth, top, depth, TILE, alpha, NIGHT);
            }
            if hidden(x, y - 1) {
                g.fill_rect_alpha(left, top, TILE, depth, alpha, NIGHT);
            }
            if hidden(x, y + 1) {
                g.fill_rect_alpha(left, top + TILE - depth, TILE, depth, alpha, NIGHT);
            }
        }
    }

    fn draw_maze_mouse(
        &self,
        g: &mut Gfx,
        now: u32,
        glide: f32,
        center: impl Fn(i16) -> (i32, i32),
    ) {
        let maze = &self.maze;
        let at = if glide < 0.5 {
            maze.mouse_from
        } else {
            maze.mouse
        };
        let light = maze.light((at % COLS) as i32, (at / COLS) as i32, maze.cat);
        let squeak = now.wrapping_sub(self.squeak_at);
        if light != 0 {
            let (fx, fy) = center(maze.mouse_from);
            let (tx, ty) = center(maze.mouse);
            let x = lround(fx as f32 + (tx - fx) as f32 * glide);
            let y = lround(fy as f32 + (ty - fy) as f32 * glide);
            let running = glide < 1.0 && maze.mouse != maze.mouse_from;
            let stride = if running {
                if !(now / 55).is_multiple_of(2) { 1 } else { -1 }
            } else {
                0
            };
            let (mut dx, dy) = ((tx - fx).signum(), (ty - fy).signum());
            if dx == 0 && dy == 0 {
                dx = if tx < center(maze.cat).0 { -1 } else { 1 };
            }
            art::draw_maze_mouse(g, x, y, dx, dy, 0.85 + light as f32 * 0.05, stride);
        } else if self.squeak_at != 0 && squeak < SQUEAK_MS {
            let (x, y) = center(self.squeak_tile);
            let ring = 3 + (squeak / 110) as i32;
            let color = blend(rgb(250, 214, 160), NIGHT, squeak as f32 / SQUEAK_MS as f32);
            g.draw_ellipse(x, y, ring, ring, color);
            deck::center(g, Font::Font0, color, "eek!", x.clamp(34, W - 34), y - 12);
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// Walks to where the mouse last squeaked, or to the mouse when it is in the light.
    fn play(maze: &mut Maze) -> u16 {
        let mut target = maze.mouse;
        while !maze.caught() && maze.steps < 1000 {
            let lit = maze.light(
                (maze.mouse % COLS) as i32,
                (maze.mouse / COLS) as i32,
                maze.cat,
            ) != 0;
            if lit || maze.steps.is_multiple_of(4) || target == maze.cat {
                target = maze.mouse;
            }
            let distance = maze.distances(target);
            let step = Maze::DIRECTIONS
                .into_iter()
                .min_by_key(|step| distance[(maze.cat + step) as usize])
                .unwrap();
            assert!(maze.step(step));
        }
        maze.steps
    }

    #[test]
    fn a_cat_door_leads_to_the_other() {
        crate::sys::seed(3);
        let mut maze = Maze::new();
        let [here, there] = maze.doors;
        let step = Maze::DIRECTIONS
            .into_iter()
            .find(|step| maze.tile(here + step) != WALL)
            .unwrap();
        maze.cat = here + step;
        maze.mouse = if maze.mouse == maze.cat {
            there + step
        } else {
            maze.mouse
        };
        assert!(maze.step(-step));
        assert_eq!((maze.cat, maze.jumped), (there, true));
    }

    #[test]
    fn every_maze_can_be_won() {
        for seed in 1..=300 {
            crate::sys::seed(seed);
            let mut maze = Maze::new();
            assert!(
                maze.distances(maze.cat)
                    .iter()
                    .zip(maze.tiles)
                    .all(|(&d, tile)| (d == FAR) == (tile == WALL))
            );
            assert_eq!(maze.tiles.iter().filter(|&&tile| tile == DOOR).count(), 2);
            assert!(maze.distance >= 6, "seed {seed}");
            assert!(play(&mut maze) < 300, "seed {seed}");
        }
    }
}
