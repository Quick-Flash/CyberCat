//! Toy Tidy: push every toy onto a mat. Rules, levels and pages.

use super::games::{BoardGeometry, victory_hop};
use super::*;

pub(super) const WIDTH: i8 = 9;
const TILES: usize = (BOARD_W * BOARD_H) as usize;
const MAX_TOYS: usize = 3;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub(super) enum Toy {
    #[default]
    None,
    /// Moves one tile.
    Box,
    /// Rolls until something stops it.
    Yarn,
    /// Runs one tile away from a cat beside it.
    Mouse,
}

/// Where everything stands; undo keeps these.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub(super) struct Places {
    pub cat: i8,
    pub toys: [i8; MAX_TOYS],
}

#[derive(Clone, Copy)]
pub(super) struct ToyBoard {
    pub tiles: [u8; TILES],
    pub kinds: [Toy; MAX_TOYS],
    pub now: Places,
}

impl ToyBoard {
    /// '#' wall, '.' mat, 'r' slippery rug, 'c' cushion, 'd' cat door, '@' cat, 'b' box, 'y' yarn, 'm' mouse.
    pub fn new(level: &[&str; BOARD_H as usize]) -> Self {
        let mut board = Self {
            tiles: [b' '; TILES],
            kinds: [Toy::None; MAX_TOYS],
            now: Places::default(),
        };
        let mut count = 0;
        for (i, tile) in level.iter().flat_map(|row| row.bytes()).enumerate() {
            let toy = match tile {
                b'b' => Toy::Box,
                b'y' => Toy::Yarn,
                b'm' => Toy::Mouse,
                b'@' => {
                    board.now.cat = i as i8;
                    continue;
                }
                _ => {
                    board.tiles[i] = tile;
                    continue;
                }
            };
            board.kinds[count] = toy;
            board.now.toys[count] = i as i8;
            count += 1;
        }
        board
    }

    pub fn tile(&self, at: i8) -> u8 {
        self.tiles[at as usize]
    }

    fn toy_at(&self, at: i8) -> Option<usize> {
        (0..MAX_TOYS).find(|&i| self.kinds[i] != Toy::None && self.now.toys[i] == at)
    }

    /// Toys on mats, and all toys.
    pub fn parked(&self) -> (i32, i32) {
        let toys = (0..MAX_TOYS).filter(|&i| self.kinds[i] != Toy::None);
        (
            toys.clone()
                .filter(|&i| self.tile(self.now.toys[i]) == b'.')
                .count() as i32,
            toys.count() as i32,
        )
    }

    pub fn tidy(&self) -> bool {
        let (parked, all) = self.parked();
        parked == all
    }

    /// Moves a toy one tile, on across rugs, and yarn until something stops it.
    fn slide(&mut self, toy: usize, step: i8) -> bool {
        let start = self.now.toys[toy];
        loop {
            let next = self.now.toys[toy] + step;
            if matches!(self.tile(next), b'#' | b'd')
                || self.toy_at(next).is_some()
                || next == self.now.cat
            {
                break;
            }
            self.now.toys[toy] = next;
            let rolls = self.kinds[toy] == Toy::Yarn && self.tile(next) != b'c';
            if !rolls && self.tile(next) != b'r' {
                break;
            }
        }
        self.now.toys[toy] != start
    }

    /// Whether some toy can never reach a mat again. Yarn and rugs may stop anywhere along the way here,
    /// so a board that still has a solution never counts as stuck.
    pub fn stuck(&self) -> bool {
        let wall = |at: i8| matches!(self.tile(at), b'#' | b'd');
        (0..MAX_TOYS)
            .filter(|&i| self.kinds[i] != Toy::None)
            .any(|i| {
                let mut seen = 1u64 << self.now.toys[i];
                let mut left = seen;
                while left != 0 {
                    let at = left.trailing_zeros() as i8;
                    left &= left - 1;
                    if self.tile(at) == b'.' {
                        return false;
                    }
                    for step in [-WIDTH, -1, 1, WIDTH] {
                        // The cat has to stand on the other side.
                        if self.tile(at - step) == b'#' {
                            continue;
                        }
                        let mut next = at + step;
                        while !wall(next) {
                            if seen & 1 << next == 0 {
                                seen |= 1 << next;
                                left |= 1 << next;
                            }
                            if self.kinds[i] != Toy::Yarn && self.tile(next) != b'r' {
                                break;
                            }
                            next += step;
                        }
                    }
                }
                true
            })
    }

    /// One step of the cat with everything it sets off. False when the way is blocked.
    pub fn step(&mut self, step: i8) -> bool {
        let to = self.now.cat + step;
        if self.tile(to) == b'#' {
            return false;
        }
        if let Some(toy) = self.toy_at(to)
            && (self.kinds[toy] == Toy::Mouse || !self.slide(toy, step))
        {
            return false;
        }
        self.now.cat = to;
        for away in [-WIDTH, -1, 1, WIDTH] {
            if let Some(toy) = self.toy_at(to + away)
                && self.kinds[toy] == Toy::Mouse
            {
                self.slide(toy, away);
            }
        }
        true
    }
}

pub(super) struct Level {
    /// The shortest way to tidy it: up, down, left, right. A test checks this.
    way: &'static str,
    rows: [&'static str; BOARD_H as usize],
}

impl Level {
    /// Most moves for three stars and for two.
    fn goals(&self) -> [u8; 2] {
        let fewest = self.way.len() as u16;
        [(fewest + fewest / 5 + 1) as u8, (fewest * 8 / 5 + 2) as u8]
    }
}

const ROOMS: [&str; 4] = ["Living room", "Bedroom", "Hallway", "Attic"];
const PER_ROOM: i32 = 6;

/// What a level shows for the first time.
const HINTS: [(u8, &str); 7] = [
    (0, "Push the box onto the mat"),
    (1, "Tap in line with the cat to walk"),
    (2, "Yarn rolls until it bumps"),
    (6, "A cushion stops yarn"),
    (8, "Only the cat fits the cat door"),
    (12, "Toys slide across the rug"),
    (18, "The toy mouse runs from the cat"),
];

const LEVELS: [Level; crate::life::TOY_LEVELS as usize] = [
    Level {
        // 1
        way: "urululd",
        rows: [
            "#########",
            "#       #",
            "#       #",
            "#       #",
            "# .b    #",
            "#  @#   #",
            "#########",
        ],
    },
    Level {
        // 2
        way: "rdrulurrurd",
        rows: [
            "#########",
            "#       #",
            "#       #",
            "#       #",
            "# @b #. #",
            "#       #",
            "#########",
        ],
    },
    Level {
        // 3
        way: "ulluldrdl",
        rows: [
            "#########",
            "#       #",
            "#       #",
            "#     # #",
            "# ##  y #",
            "#.     @#",
            "#########",
        ],
    },
    Level {
        // 4
        way: "ldrrdruddruululur",
        rows: [
            "#########",
            "#      .#",
            "#   @  .#",
            "#   b   #",
            "#     b #",
            "#   #   #",
            "#########",
        ],
    },
    Level {
        // 5
        way: "ururdrurdllldrurrd",
        rows: [
            "#########",
            "#       #",
            "# y b   #",
            "#@  .   #",
            "#  # .  #",
            "#       #",
            "#########",
        ],
    },
    Level {
        // 6
        way: "rdlrdldlurullullddrurul",
        rows: [
            "#########",
            "#.  #@  #",
            "#    y  #",
            "#  # y  #",
            "#  #    #",
            "#. #    #",
            "#########",
        ],
    },
    Level {
        // 7
        way: "uururdlddr",
        rows: [
            "#########",
            "#       #",
            "#c yc   #",
            "#       #",
            "# @    .#",
            "#   #   #",
            "#########",
        ],
    },
    Level {
        // 8
        way: "ddrurllurrrrdrrulddl",
        rows: [
            "#########",
            "#       #",
            "#@   .  #",
            "# by c  #",
            "#.      #",
            "#    #  #",
            "#########",
        ],
    },
    Level {
        // 9
        way: "rddrdrulurrdru",
        rows: [
            "#########",
            "#@   #. #",
            "#       #",
            "#  b d  #",
            "#    #  #",
            "#    #  #",
            "#########",
        ],
    },
    Level {
        // 10
        way: "ulurluurddrdlurrrdru",
        rows: [
            "#########",
            "#   #   #",
            "#  b#  .#",
            "#       #",
            "# .bd   #",
            "#  @#   #",
            "#########",
        ],
    },
    Level {
        // 11
        way: "ldrrrdrulllururddruddl",
        rows: [
            "#########",
            "#      .#",
            "#   @y c#",
            "#  cy   #",
            "#.      #",
            "#     # #",
            "#########",
        ],
    },
    Level {
        // 12
        way: "lllurdrulllururrdrdlludl",
        rows: [
            "#########",
            "#  # .  #",
            "#  dc   #",
            "#  .yb  #",
            "#  #   @#",
            "#  #    #",
            "#########",
        ],
    },
    Level {
        // 13
        way: "lldldr",
        rows: [
            "#########",
            "#   @   #",
            "# b     #",
            "#  rrrr.#",
            "#       #",
            "#   #   #",
            "#########",
        ],
    },
    Level {
        // 14
        way: "dddrdrurlulurrr",
        rows: [
            "#########",
            "#@      #",
            "#     . #",
            "#    rr #",
            "# b brr.#",
            "#    r# #",
            "#########",
        ],
    },
    Level {
        // 15
        way: "rrrdrruurulllrddldr",
        rows: [
            "#########",
            "# rr    #",
            "#.rr    #",
            "# rr    #",
            "#@y   b #",
            "##    .##",
            "#########",
        ],
    },
    Level {
        // 16
        way: "rdrrrurrddluulluldldrrrrdru",
        rows: [
            "#########",
            "#    #..#",
            "#    #rr#",
            "#@b  drr#",
            "#  b    #",
            "#    #  #",
            "#########",
        ],
    },
    Level {
        // 17
        way: "rurldllurrdrruuurulldddrdl",
        rows: [
            "#########",
            "#.rrrr  #",
            "# rrrr  #",
            "####d ###",
            "# y b   #",
            "#.@     #",
            "#########",
        ],
    },
    Level {
        // 18
        way: "uuurdurrdlddlulurulllldrurrrdurd",
        rows: [
            "#########",
            "#       #",
            "#  rrrr #",
            "#b   by #",
            "#.    .##",
            "#   @.  #",
            "#########",
        ],
    },
    Level {
        // 19
        way: "rrddldlruul",
        rows: [
            "#########",
            "#   @   #",
            "# .  m  #",
            "#  #    #",
            "##      #",
            "#       #",
            "#########",
        ],
    },
    Level {
        // 20
        way: "ullllddrurdurdrurddru",
        rows: [
            "#########",
            "#   #   #",
            "#    . .#",
            "#  b @  #",
            "# m     #",
            "#       #",
            "#########",
        ],
    },
    Level {
        // 21
        way: "uululllddrruuurrdrdduldl",
        rows: [
            "#########",
            "#      ##",
            "#    y  #",
            "#.  m   #",
            "# .     #",
            "#    @  #",
            "#########",
        ],
    },
    Level {
        // 22
        way: "uuulllddrururrdldlddrru",
        rows: [
            "#########",
            "#       #",
            "#  m .  #",
            "#  m    #",
            "### @   #",
            "#      .#",
            "#########",
        ],
    },
    Level {
        // 23
        way: "lldldlluuurrlddldrurrr",
        rows: [
            "#########",
            "#   #   #",
            "#   ##  #",
            "#  m  @##",
            "#  b   .#",
            "#  rrrr.#",
            "#########",
        ],
    },
    Level {
        // 24
        way: "lluurlllldrrddlurrrruululldlldrdruu",
        rows: [
            "#########",
            "### .  .#",
            "#     y #",
            "## m  # #",
            "# #b  .@#",
            "#       #",
            "#########",
        ],
    },
];

#[derive(Clone, Copy)]
pub(super) struct ToyGame {
    pub board: ToyBoard,
    /// Before the last step, for gliding.
    before: Places,
    level: u8,
    moves: u8,
    undo: [Places; 64],
    undo_count: u8,
    stuck: bool,
}

impl ToyGame {
    pub fn new(level: u8) -> Self {
        let board = ToyBoard::new(&LEVELS[level as usize].rows);
        Self {
            board,
            before: board.now,
            level,
            moves: 0,
            undo: [Places::default(); 64],
            undo_count: 0,
            stuck: false,
        }
    }

    fn goals(&self) -> [u8; 2] {
        LEVELS[self.level as usize].goals()
    }

    fn stars(&self) -> u8 {
        1 + self
            .goals()
            .iter()
            .filter(|&&goal| self.moves <= goal)
            .count() as u8
    }

    /// Long rolls take longer.
    pub fn step_ms(&self) -> u32 {
        let far = (0..MAX_TOYS)
            .map(|i| {
                let gap = (self.board.now.toys[i] - self.before.toys[i]).unsigned_abs() as u32;
                if gap >= WIDTH as u32 {
                    gap / WIDTH as u32
                } else {
                    gap
                }
            })
            .max()
            .unwrap_or(0);
        BOARD_STEP_MS + far.saturating_sub(1) * 55
    }
}

/// Colors of a room: wallpaper, its pattern, floor and floor lines.
struct RoomLook {
    paper: u16,
    pattern: u16,
    floor: u16,
    line: u16,
}

const LOOKS: [RoomLook; 4] = [
    RoomLook {
        paper: rgb(244, 214, 200),
        pattern: rgb(250, 230, 218),
        floor: rgb(238, 210, 174),
        line: rgb(222, 188, 152),
    },
    RoomLook {
        paper: rgb(212, 204, 238),
        pattern: rgb(228, 222, 246),
        floor: rgb(240, 226, 232),
        line: rgb(228, 208, 220),
    },
    RoomLook {
        paper: rgb(194, 220, 218),
        pattern: rgb(214, 234, 230),
        floor: rgb(242, 234, 220),
        line: rgb(226, 214, 200),
    },
    RoomLook {
        paper: rgb(224, 200, 186),
        pattern: rgb(234, 214, 200),
        floor: rgb(222, 190, 162),
        line: rgb(204, 168, 142),
    },
];
const WOOD: u16 = rgb(178, 128, 108);

/// The room around the board: papered walls, a window, pictures and a skirting board.
fn draw_room(g: &mut Gfx, room: usize, grid: BoardGeometry) {
    let look = &LOOKS[room];
    g.fill_rect(0, 0, W, PLAY_H, look.paper);
    for row in 0..14 {
        for column in 0..13 {
            let (x, y) = (column * 20 + row % 2 * 10, row * 15 + 4);
            match room {
                0 => g.fill_rect(x, y, 2, 2, look.pattern),
                1 => {
                    g.fill_rect(x - 1, y, 5, 1, look.pattern);
                    g.fill_rect(x + 1, y - 2, 1, 5, look.pattern);
                }
                2 => g.draw_line(x - 5, y + 4, x + 5, y - 4, look.pattern),
                _ => g.draw_fast_vline(x, y - 4, 9, look.pattern),
            }
        }
    }
    let (left, top) = (grid.left + TILE, BOARD_Y + TILE);
    let (width, height) = ((grid.width - 2) * TILE, (grid.height - 2) * TILE);
    // Window and pictures peek out below the title.
    g.fill_rect(left + 14, 28, 40, 26, WOOD);
    g.fill_rect(
        left + 16,
        28,
        36,
        23,
        if room == 1 {
            rgb(84, 88, 150)
        } else {
            rgb(176, 220, 242)
        },
    );
    g.fill_rect(left + 33, 28, 2, 23, WOOD);
    g.fill_rect(left + 11, 52, 46, 3, blend(WOOD, pal::WHITE, 0.3));
    for (x, color) in [
        (left + 84, rgb(246, 170, 160)),
        (left + 108, rgb(150, 196, 176)),
        (left + 144, rgb(246, 206, 130)),
    ] {
        g.fill_round_rect(x, 35, 18, 17, 2, WOOD);
        g.fill_rect(x + 2, 37, 14, 13, CREAM);
        g.fill_circle(x + 8, 43, 4, color);
    }
    // Frame of the floor: the back wall ends in a skirting board, the rest is a low rim.
    g.fill_round_rect(left - 5, top - 5, width + 10, height + 11, 4, shade(WOOD));
    g.fill_round_rect(left - 5, top - 5, width + 10, height + 9, 4, WOOD);
    g.fill_rect(left - 3, top - 5, width + 6, 3, CREAM);
    g.fill_round_rect(19, 2, W - 38, 29, 8, HEADER_BG);
}

fn draw_floor(g: &mut Gfx, room: usize, x: i32, y: i32, left: i32, top: i32) {
    let look = &LOOKS[room];
    g.fill_rect(left, top, TILE, TILE, look.floor);
    match room {
        1 => {
            g.fill_rect(left + 12, top + 12, 3, 1, look.line);
            g.fill_rect(left + 13, top + 11, 1, 3, look.line);
        }
        2 => {
            if (x + y) % 2 == 0 {
                g.fill_rect(left, top, TILE, TILE, blend(look.floor, look.line, 0.55));
            }
        }
        _ => {
            g.draw_fast_hline(left, top + 12, TILE, look.line);
            g.draw_fast_hline(left, top + 25, TILE, look.line);
            // Long planks: an end every fourth tile.
            for row in 0..2 {
                if (x + y * 2 + row * 3) % 4 == 0 {
                    g.draw_fast_vline(left + 9 + row * 6, top + row * 13, 12, look.line);
                }
            }
        }
    }
}

fn draw_mat(g: &mut Gfx, left: i32, top: i32, occupied: bool) {
    let cloth = if occupied {
        rgb(126, 200, 132)
    } else {
        rgb(112, 178, 186)
    };
    // Fringe, cloth, stitches and a paw.
    for i in 0..6 {
        g.fill_rect(
            left + 4 + i * 3,
            top + 1,
            2,
            24,
            blend(cloth, pal::WHITE, 0.5),
        );
    }
    g.fill_round_rect(left + 1, top + 3, 24, 20, 4, shade(cloth));
    g.fill_round_rect(left + 2, top + 3, 22, 18, 4, cloth);
    let stitch = blend(cloth, pal::WHITE, 0.6);
    for i in 0..4 {
        g.fill_rect(left + 5 + i * 5, top + 5, 2, 1, stitch);
        g.fill_rect(left + 5 + i * 5, top + 19, 2, 1, stitch);
    }
    g.fill_ellipse(left + 12, top + 14, 3, 2, CREAM);
    for (dx, dy) in [(7, 10), (11, 8), (15, 10)] {
        g.fill_rect(left + dx, top + dy, 3, 3, CREAM);
    }
}

fn draw_toy(g: &mut Gfx, kind: Toy, x: i32, y: i32, turn: f32, facing: i32) {
    if kind == Toy::None {
        return;
    }
    for (inset, row) in [(2, 9), (0, 10), (0, 11), (2, 12)] {
        g.fill_rect_alpha(
            x - 11 + inset,
            y + row,
            22 - 2 * inset,
            1,
            60,
            rgb(70, 44, 60),
        );
    }
    match kind {
        Toy::Yarn => sprites::YARN[(turn * 1.3) as usize % 3].draw(g, x, y + 11, facing < 0),
        Toy::Mouse => sprites::MOUSE[(turn * 2.0) as usize % 2].draw(g, x, y + 11, facing < 0),
        _ => sprites::BOX.draw(g, x, y + 11, false),
    }
}

impl Ui<'_> {
    // ---- levels --------------------------------------------------------

    pub(super) fn open_levels(&mut self) {
        self.mode = Mode::Levels;
        self.levels_page = (self.pet.life().toy_open as i32 / PER_ROOM) as u8;
        self.draw_levels();
    }

    fn draw_levels(&mut self) {
        self.present(0, 320, |ui, g| {
            deck::heading(g, "Toy Tidy");
            deck::purse(g, &ui.pet);
            let room = ui.levels_page as i32;
            deck::left(g, Font::Font2, pal::INK, ROOMS[room as usize], 10, 46);
            let done = text!(16, "{} of {} done", ui.pet.toys_done(), LEVELS.len());
            deck::right(g, Font::Font2, deck::MUTED, done.as_str(), 230, 46);
            for i in 0..PER_ROOM {
                let level = (room * PER_ROOM + i) as u8;
                let (x, y) = (5 + i % 3 * 78, 60 + i / 3 * 85);
                let open = level <= ui.pet.life().toy_open;
                let stars = ui.pet.toy_stars(level);
                let next = open && stars == 0;
                g.fill_round_rect(
                    x,
                    y,
                    74,
                    80,
                    10,
                    if next {
                        deck::GOLD
                    } else if open {
                        deck::TILE
                    } else {
                        deck::EMPTY
                    },
                );
                if next {
                    g.fill_round_rect(x + 2, y + 2, 70, 76, 9, deck::TILE);
                }
                let number = text!(4, "{}", level + 1);
                deck::center(
                    g,
                    Font::SansBold12,
                    if open { pal::INK } else { deck::MUTED },
                    number.as_str(),
                    x + 37,
                    y + 28,
                );
                if open {
                    for star in 0..3 {
                        let color = if star < stars as i32 {
                            deck::GOLD_DARK
                        } else {
                            deck::EMPTY
                        };
                        deck::star(g, x + 17 + star * 20, y + 59, 8.0, color);
                    }
                } else if level == ui.pet.life().toy_open + 1 {
                    deck::center(g, Font::Font2, deck::MUTED, "Skip to", x + 37, y + 58);
                }
            }
            deck::pager(g, ROOMS.len() as i32, room);
            deck::button(g, 14, 270, 212, 40, BUTTON, CREAM, "Back to games");
        });
    }

    pub(super) fn press_levels(&mut self, x: i32, y: i32) {
        if y >= 266 {
            self.mode = Mode::Games;
            self.draw_games(false);
            return;
        }
        if let Some(page) = deck::pager_hit(x, y, ROOMS.len() as i32, self.levels_page as i32) {
            self.levels_page = page;
            self.draw_levels();
            return;
        }
        if !(60..226).contains(&y) {
            return;
        }
        let level =
            self.levels_page as i32 * PER_ROOM + (y - 60) / 85 * 3 + ((x - 5) / 78).clamp(0, 2);
        if level as u8 <= self.pet.life().toy_open + 1 {
            self.pet.open_toy_level(level as u8);
            self.play_level(level as u8);
        }
    }

    // ---- playing -------------------------------------------------------

    fn play_level(&mut self, level: u8) {
        self.mode = Mode::ToyPuzzle;
        self.pet.start_game(self.pet.selected());
        self.reset_level(level);
    }

    fn reset_level(&mut self, level: u8) {
        let now = millis();
        self.toys = ToyGame::new(level);
        self.toy_hold_stopped = true; // the finger that picked the level does not walk the cat
        self.reset_board(now);
        self.draw_game_header();
        self.draw_toy_buttons();
        self.draw_toys(now);
    }

    fn draw_toy_buttons(&mut self) {
        let done = self.board_complete_at != 0;
        self.present_band(PLAY_Y + PLAY_H, 320, |_, g| {
            g.fill_screen(BG);
            if done {
                deck::button(g, 5, BACK_ROW_Y, 70, 42, BUTTON, CREAM, "Again");
                deck::button(g, 83, BACK_ROW_Y, 74, 42, deck::GOLD, pal::INK, "Next");
                deck::button(g, 165, BACK_ROW_Y, 70, 42, BUTTON, CREAM, "Levels");
                return;
            }
            for (i, label) in ["Undo", "Restart", "Levels"].into_iter().enumerate() {
                deck::button(g, BTN_X[i], BACK_ROW_Y, BTN_W, 42, BUTTON, CREAM, label);
            }
        });
    }

    pub(super) fn press_toy_button(&mut self, x: i32, now: u32) {
        let level = self.toys.level;
        if self.board_complete_at != 0 {
            match (x / 80).clamp(0, 2) {
                0 => self.play_level(level),
                1 if level + 1 < LEVELS.len() as u8 => self.play_level(level + 1),
                _ => self.open_levels(),
            }
            return;
        }
        match (x / 80).clamp(0, 2) {
            0 if self.toys.undo_count != 0 => {
                let game = &mut self.toys;
                game.undo_count -= 1;
                game.moves -= 1;
                game.board.now = game.undo[game.undo_count as usize];
                game.before = game.board.now;
                game.stuck = game.board.stuck();
                self.queued_tile = -1;
                self.board_blocked_until = 0;
                self.draw_toys(now);
            }
            0 => {}
            1 => self.reset_level(level),
            _ => self.open_levels(),
        }
    }

    pub(super) fn step_toys(&mut self, step: i8, now: u32) {
        let game = &mut self.toys;
        let before = game.board.now;
        let parked = game.board.parked().0;
        if game.board.tile(before.cat + step) == b'#' {
            return;
        }
        if !game.board.step(step) {
            if self.board_blocked_until == 0 {
                self.board_blocked_until = now.wrapping_add(1000).max(1);
            }
            return;
        }
        game.before = before;
        if game.undo_count as usize == game.undo.len() {
            game.undo.copy_within(1.., 0);
            game.undo_count -= 1;
        }
        game.undo[game.undo_count as usize] = before;
        game.undo_count += 1;
        game.moves = game.moves.saturating_add(1);
        self.toy_hold_stopped = game.board.parked().0 > parked;
        self.queued_tile = -1;
        self.board_blocked_until = 0;
        self.board_move_at = now;
        game.stuck = game.board.stuck();
        if game.board.tidy() {
            let (level, stars) = (game.level, game.stars());
            self.board_complete_at = now;
            let coins = self.pet.finish_toy_level(level, stars);
            self.result = RoundResult {
                title: "All tidy!",
                score: stars,
                coins,
                record: false,
            };
            self.settle_play_reward(3);
            self.fulfill_wish(Wish::Play);
            self.first_play();
            self.draw_game_header();
            self.draw_toy_buttons();
        }
    }

    pub(super) fn draw_toys(&mut self, now: u32) {
        self.present(PLAY_Y, PLAY_H, |ui, g| ui.draw_toy_frame(g, now));
    }

    fn draw_toy_frame(&self, g: &mut Gfx, now: u32) {
        let grid = self.board_geometry();
        let game = &self.toys;
        let board = &game.board;
        let room = game.level as usize / PER_ROOM as usize;
        draw_room(g, room, grid);
        let age = now.wrapping_sub(self.board_move_at) as f32;
        let slide = 1.0f32.min(age / self.board_step_ms() as f32);
        let step = 1.0f32.min(age / BOARD_STEP_MS as f32);
        // Walls inside the room are furniture.
        let tile_at = |x: i32, y: i32| {
            let inside = x > 0 && y > 0 && x < grid.width - 1 && y < grid.height - 1;
            if inside {
                board.tile((y * BOARD_W + x) as i8)
            } else {
                b' '
            }
        };
        let solid = |x: i32, y: i32| matches!(tile_at(x, y), b'#' | b'd');
        for y in 1..grid.height - 1 {
            for x in 1..grid.width - 1 {
                let left = grid.left + x * TILE;
                let top = BOARD_Y + y * TILE;
                if g.misses(top - 6, top + TILE) {
                    continue;
                }
                let tile = tile_at(x, y);
                let (west, east, north, south) = (
                    solid(x - 1, y),
                    solid(x + 1, y),
                    solid(x, y - 1),
                    solid(x, y + 1),
                );
                if !solid(x, y) {
                    draw_floor(g, room, x, y, left, top);
                    if north {
                        g.fill_rect_alpha(left, top, TILE, 3, 50, rgb(70, 44, 60));
                    }
                }
                match tile {
                    b'#' if !(west || east || north || south) => {
                        draw_floor(g, room, x, y, left, top);
                        for (inset, row) in [(2, 23), (0, 24), (2, 25)] {
                            g.fill_rect_alpha(
                                left + 4 + inset,
                                top + row,
                                18 - 2 * inset,
                                1,
                                60,
                                rgb(70, 44, 60),
                            );
                        }
                        sprites::PLANT.draw(g, left + 13, top + 25, false);
                    }
                    b'#' | b'd' => {
                        let (wood, light, dark) =
                            (rgb(206, 156, 128), rgb(234, 194, 162), rgb(150, 100, 92));
                        g.fill_rect(left, top, TILE, TILE, wood);
                        if !north {
                            g.fill_rect(left, top, TILE, 2, light);
                        }
                        if !west {
                            g.fill_rect(left, top, 1, TILE, light);
                        }
                        if !east {
                            g.fill_rect(left + TILE - 1, top, 1, TILE, dark);
                        }
                        if !south {
                            // Its front: a shelf of books.
                            g.fill_rect(left, top + 10, TILE, 2, light);
                            g.fill_rect(left, top + 12, TILE, 14, dark);
                            if tile == b'#' {
                                let books = [
                                    rgb(236, 132, 132),
                                    rgb(246, 200, 116),
                                    rgb(126, 186, 174),
                                    rgb(160, 144, 212),
                                ];
                                for i in 0..5 {
                                    let tall = 8 + (i * 3 + x) % 3;
                                    g.fill_rect(
                                        left + 3 + i * 4,
                                        top + 24 - tall,
                                        3,
                                        tall,
                                        books[((i + x * 2 + y) % 4) as usize],
                                    );
                                }
                            }
                            g.fill_rect(left, top + 24, TILE, 2, wood);
                        }
                        if tile == b'd' {
                            g.fill_round_rect(left + 4, top + 4, 18, 22, 8, dark);
                            g.fill_round_rect(left + 6, top + 6, 14, 20, 6, rgb(250, 190, 206));
                            g.fill_ellipse(left + 12, top + 18, 3, 2, CREAM);
                            for (dx, dy) in [(7, 14), (11, 12), (15, 14)] {
                                g.fill_rect(left + dx, top + dy, 3, 3, CREAM);
                            }
                        }
                    }
                    b'.' => {
                        let at = (y * BOARD_W + x) as i8;
                        let occupied = slide >= 1.0
                            && (0..MAX_TOYS)
                                .any(|i| board.kinds[i] != Toy::None && board.now.toys[i] == at);
                        draw_mat(g, left, top, occupied);
                    }
                    b'r' => {
                        // One slippery rug over all its tiles.
                        let (blue, hem) = (rgb(150, 186, 232), rgb(232, 240, 252));
                        g.fill_rect(left, top, TILE, TILE, blue);
                        let rug = |x, y| tile_at(x, y) == b'r';
                        for (edge, x, y, w, h) in [
                            (!rug(x, y - 1), left, top + 2, TILE, 2),
                            (!rug(x, y + 1), left, top + TILE - 4, TILE, 2),
                            (!rug(x - 1, y), left + 2, top, 2, TILE),
                            (!rug(x + 1, y), left + TILE - 4, top, 2, TILE),
                        ] {
                            if edge {
                                g.fill_rect(x, y, w, h, hem);
                            }
                        }
                        for (dx, dy) in [
                            (13, 8),
                            (12, 9),
                            (11, 10),
                            (10, 11),
                            (9, 12),
                            (16, 13),
                            (15, 14),
                            (14, 15),
                        ] {
                            g.fill_rect(left + dx, top + dy, 2, 1, rgb(206, 224, 248));
                        }
                    }
                    b'c' => sprites::CUSHION.draw(g, left + 13, top + 24, false),
                    _ => {}
                }
            }
        }
        let place = |from: i8, to: i8, glide: f32| {
            let point = |at: i8| {
                (
                    grid.left + (at % WIDTH) as i32 * TILE + TILE / 2,
                    BOARD_Y + (at / WIDTH) as i32 * TILE + TILE / 2,
                )
            };
            let ((fx, fy), (tx, ty)) = (point(from), point(to));
            (
                lround(fx as f32 + (tx - fx) as f32 * glide),
                lround(fy as f32 + (ty - fy) as f32 * glide),
            )
        };
        for i in 0..MAX_TOYS {
            let (from, to) = (game.before.toys[i], board.now.toys[i]);
            let (x, y) = place(from, to, ease(slide));
            let turn = if from == to || slide >= 1.0 {
                0.0
            } else {
                slide * 7.0
            };
            draw_toy(
                g,
                board.kinds[i],
                x,
                y,
                turn,
                if to < from { -1 } else { 1 },
            );
        }
        let (from, to) = (game.before.cat, board.now.cat);
        let (x, y) = place(from, to, ease(step));
        let hop = if self.board_complete_at != 0 {
            victory_hop(now.wrapping_sub(self.board_complete_at), 0, 1) / 2
        } else {
            0
        };
        self.draw_board_cat(
            g,
            x,
            y + TILE / 2 - 1 - hop,
            0.265,
            step,
            to % WIDTH < from % WIDTH,
        );
        if self.board_complete_at != 0 && slide >= 1.0 {
            let stars = self.result.score;
            let score = text!(40, "{} moves", game.moves);
            let line = match game.goals().iter().rev().find(|&&goal| game.moves > goal) {
                Some(goal) => text!(40, "+{} coins   Next star: {}", self.result.coins, goal),
                None => text!(40, "+{} coins   All stars!", self.result.coins),
            };
            self.draw_card(g, stars, score.as_str(), line.as_str());
            return;
        }
        if game.stuck {
            self.draw_board_text(g, "A toy is stuck!", "Tap Undo or Restart");
            return;
        }
        let title = if self.board_blocked_until != 0 {
            text!(24, "Blocked!")
        } else {
            text!(24, "Level {}", game.level + 1)
        };
        let hint = HINTS
            .iter()
            .find(|hint| hint.0 == game.level && game.moves < 3);
        let line = match hint {
            Some((_, hint)) => text!(40, "{}", hint),
            None => text!(40, "Moves {}   3 stars: {}", game.moves, game.goals()[0]),
        };
        self.draw_board_text(g, title.as_str(), line.as_str());
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::{collections::HashMap, vec, vec::Vec};

    /// Fewest steps that tidy a board, with the steps.
    fn solve(board: &ToyBoard, limit: usize) -> Option<Vec<i8>> {
        let mut from: HashMap<Places, (Places, i8)> = HashMap::new();
        let mut layer = vec![board.now];
        from.insert(board.now, (board.now, 0));
        while !layer.is_empty() && from.len() < limit {
            let mut next = Vec::new();
            for places in layer {
                for step in [-WIDTH, -1, 1, WIDTH] {
                    let mut board = ToyBoard {
                        now: places,
                        ..*board
                    };
                    if !board.step(step) || from.contains_key(&board.now) {
                        continue;
                    }
                    from.insert(board.now, (places, step));
                    if board.tidy() {
                        let (mut at, mut steps) = (board.now, Vec::new());
                        while from[&at].1 != 0 {
                            steps.push(from[&at].1);
                            at = from[&at].0;
                        }
                        steps.reverse();
                        return Some(steps);
                    }
                    next.push(board.now);
                }
            }
            layer = next;
        }
        None
    }

    #[test]
    fn every_level_can_be_tidied() {
        for (i, level) in LEVELS.iter().enumerate() {
            let board = ToyBoard::new(&level.rows);
            assert_eq!(
                board.tiles.iter().filter(|&&tile| tile == b'.').count() as i32,
                board.parked().1,
                "level {}",
                i + 1
            );
            let mut played = board;
            for step in level.way.bytes() {
                assert!(!played.stuck() && !played.tidy(), "level {}", i + 1);
                assert!(played.step(match step {
                    b'u' => -WIDTH,
                    b'd' => WIDTH,
                    b'l' => -1,
                    _ => 1,
                }));
            }
            assert!(played.tidy(), "level {}", i + 1);
            assert_eq!(
                solve(&board, 200_000).map(|steps| steps.len()),
                Some(level.way.len()),
                "level {}",
                i + 1
            );
        }
    }
}
