//! Pages behind the tabs: cats, a cat's profile, toys, finds, the shelf, clothes, shop and games.
//! Each page has its drawing and its touch handling together.

use super::deck::{
    EMPTY, GOLD, Kitty, MUTED, NAV, PAGER_Y, QUIET, TILE, WINE, button, center, coin, dots,
    heading, left, left_fit, need_label, pager, pager_hit, purse, right, wall,
};
use super::finds::{FIND_NAMES, TOY_LOVES, draw_find, draw_find_tile, draw_shelf, garment};
use super::*;
use crate::life;
use crate::pet::{Attention, RENAME_PRICE, ROOM_PRICE};

const TILE_W: i32 = 112;
const CAT_TOP: i32 = 36;
const CAT_H: i32 = 94;
const SHOP_TOP: i32 = 72;
const SHOP_H: i32 = 76;
const GAME_TOP: i32 = 36;
const GAME_H: i32 = 72;
const TOY_TOP: i32 = 158;
const FINDS_TOP: i32 = 89;
const SHELF_PICKS_TOP: i32 = 154;
const OUTFIT_TOP: i32 = 190;
const PLACES_TOP: i32 = 157;
const PER_PAGE: i32 = 4;

pub(super) const GAMES: [Mode; 6] = [
    Mode::BugHunt,
    Mode::FishCatch,
    Mode::Maze,
    Mode::ToyPuzzle,
    Mode::YarnRally,
    Mode::TreatTeam,
];
pub(super) const GAME_NAMES: [&str; 6] = [
    "Bug Hunt",
    "Fish Catch",
    "Mouse Maze",
    "Toy Tidy",
    "Yarn Rally",
    "Treat Team",
];

const WARDROBE: [&[Outfit]; 3] = [
    &[Outfit::Cap, Outfit::Flower, Outfit::PartyHat, Outfit::Crown],
    &[Outfit::Bandana, Outfit::Scarf, Outfit::Bow, Outfit::Bell],
    &[Outfit::Vest, Outfit::Sweater, Outfit::Raincoat],
];

const FIND_GROUPS: [(&str, core::ops::Range<u8>); 4] = [
    ("Toys: give one to a cat", 0..life::TOY_COUNT),
    ("From outside, for the shelf", life::OUTSIDE),
    (
        "Keepsakes, for the shelf",
        life::OUTSIDE.end..life::RARE_FIRST,
    ),
    ("Rare finds", life::RARE_FIRST..life::FIND_COUNT),
];

/// Label, left edge and width.
const SHOP_TABS: [(&str, i32, i32); 5] = [
    ("Toys", 3, 42),
    ("Room", 47, 44),
    ("Clothes", 93, 56),
    ("Cats", 151, 40),
    ("Finds", 193, 44),
];

/// Shop entries. The room tab starts with the shelf and ends with paint.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Toy(usize),
    Shelf,
    Decor(Decor),
    Paint,
    Service(i32),
}

/// Index of the 2-wide tile under a tap.
fn tile_hit(x: i32, y: i32, top: i32, height: i32, gap: i32) -> Option<i32> {
    if y < top || !(6..234).contains(&x) || (y - top) % (height + gap) >= height {
        return None;
    }
    Some((y - top) / (height + gap) * 2 + (x >= W / 2) as i32)
}

fn tile_at(i: i32, top: i32, height: i32, gap: i32) -> (i32, i32) {
    (6 + i % 2 * 116, top + i / 2 * (height + gap))
}

/// Index of the 4-wide tile under a tap.
fn small_tile_hit(x: i32, y: i32, top: i32, height: i32) -> Option<i32> {
    if y < top || !(5..235).contains(&x) {
        return None;
    }
    Some((y - top) / height * 4 + (x - 5) / 58)
}

/// Title or message, coins and tabs, the same on every shop page.
fn shop_head(g: &mut Gfx, pet: &Pet, on: ShopTab, message: Option<&str>) {
    heading(g, if message.is_some() { "" } else { "Shop" });
    if let Some(message) = message {
        left_fit(g, &[Font::Font2, Font::Font0], WINE, message, 10, 18, 150);
    }
    purse(g, pet);
    for (i, (label, x, width)) in SHOP_TABS.into_iter().enumerate() {
        let on = i == on as usize;
        g.fill_round_rect(x, 36, width, 30, 9, if on { BUTTON } else { EMPTY });
        center(
            g,
            Font::Font2,
            if on { CREAM } else { MUTED },
            label,
            x + width / 2,
            51,
        );
    }
}

impl Ui<'_> {
    // ---- cats ----------------------------------------------------------

    pub(super) fn draw_rooms(&mut self) {
        let hosts = self.mode == Mode::Invite;
        let guests = self.mode == Mode::InviteGuest;
        let mut entries = [0i8; N + 2];
        let size = self.room_entries(&mut entries) as i32;
        let pages = 1.max((size + PER_PAGE - 1) / PER_PAGE);
        self.rooms_page = (self.rooms_page as i32).min(pages - 1) as u8;
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            heading(
                g,
                if hosts {
                    "Who hosts?"
                } else if guests {
                    "Who visits?"
                } else {
                    "Cats"
                },
            );
            if !hosts && !guests {
                right(
                    g,
                    Font::Font2,
                    MUTED,
                    text!(24, "{} of {} rooms", pet.occupied_rooms(), MAX_CATS).as_str(),
                    230,
                    18,
                );
            }
            for i in 0..PER_PAGE {
                let index = ui.rooms_page as i32 * PER_PAGE + i;
                if index >= size {
                    break;
                }
                let (x, y) = tile_at(i, CAT_TOP, CAT_H, 4);
                match entries[index as usize] {
                    SPARE_ENTRY => {
                        g.fill_round_rect(x, y, TILE_W, CAT_H, 10, EMPTY);
                        g.fill_rect(x + 46, y + 30, 20, 4, MUTED);
                        g.fill_rect(x + 54, y + 22, 4, 20, MUTED);
                        if pet.room_ready() {
                            center(g, Font::Font2, pal::INK, "Adopt a cat", x + 56, y + 64);
                            center(g, Font::Font2, MUTED, "Room is ready", x + 56, y + 80);
                        } else {
                            center(g, Font::Font2, pal::INK, "Add a room", x + 56, y + 64);
                            coin(g, x + 40, y + 80);
                            left(
                                g,
                                Font::Font2,
                                pal::INK,
                                text!(8, "{}", ROOM_PRICE).as_str(),
                                x + 51,
                                y + 80,
                            );
                        }
                    }
                    INVITE_ENTRY => {
                        g.fill_round_rect(x, y, TILE_W, CAT_H, 10, EMPTY);
                        art::draw_heart(g, x + 56, y + 34, 11, theme::LOVE);
                        center(
                            g,
                            Font::Font2,
                            pal::INK,
                            if ui.family_room {
                                "Arrange a visit"
                            } else {
                                "End the visit"
                            },
                            x + 56,
                            y + 72,
                        );
                    }
                    cat => ui.draw_cat_tile(g, cat as u8, x, y),
                }
            }
            pager(g, pages, ui.rooms_page as i32);
            ui.page_nav(g, 0);
        });
    }

    fn draw_cat_tile(&self, g: &mut Gfx, cat: u8, x: i32, y: i32) {
        let pet = &self.pet;
        let need = pet.attention(cat);
        let asleep = pet.sleeping_cat(cat);
        g.fill_round_rect(
            x,
            y,
            TILE_W,
            CAT_H,
            10,
            if cat == pet.selected() { GOLD } else { TILE },
        );
        g.fill_round_rect(x + 2, y + 2, TILE_W - 4, CAT_H - 4, 8, TILE);
        g.fill_round_rect(
            x + 2,
            y + 2,
            TILE_W - 4,
            52,
            8,
            wall(ROOM_PAINTS[pet.room_color(pet.home_room(cat)) as usize]),
        );
        g.fill_rect(x + 2, y + 44, TILE_W - 4, 12, wall(FLOOR_DAY));
        Kitty {
            x: x + 56,
            y: y + 52,
            scale: 0.8,
            settle: asleep as u8 as f32,
            shut: asleep,
            ..Kitty::new(pet, cat)
        }
        .draw(g, pet);
        left(g, Font::SansBold9, pal::INK, pet.name(cat), x + 9, y + 66);
        if need != Attention::None {
            let label = &need_label(need)[3..];
            g.set_font(Font::Font2);
            let width = g.text_width(label) + 12;
            g.fill_round_rect(x + 7, y + 74, width, 17, 6, WINE);
            left(g, Font::Font2, CREAM, label, x + 13, y + 82);
        } else {
            let party = pet.party_due(cat).is_some();
            left(
                g,
                Font::Font2,
                MUTED,
                if asleep {
                    "asleep"
                } else if party {
                    "has a present"
                } else {
                    "happy"
                },
                x + 9,
                y + 82,
            );
        }
    }

    pub(super) fn press_rooms(&mut self, x: i32, y: i32) {
        if self.press_nav(x, y, 0) {
            return;
        }
        let mut entries = [0i8; N + 2];
        let size = self.room_entries(&mut entries) as i32;
        if let Some(page) = pager_hit(
            x,
            y,
            (size + PER_PAGE - 1) / PER_PAGE,
            self.rooms_page as i32,
        ) {
            self.rooms_page = page;
            self.draw_rooms();
            return;
        }
        let Some(i) = tile_hit(x, y, CAT_TOP, CAT_H, 4) else {
            return;
        };
        let index = self.rooms_page as i32 * PER_PAGE + i;
        if i >= PER_PAGE || index >= size {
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
                self.open_shelter();
            } else {
                self.mode = Mode::Shop;
                self.shop_page = 0;
                self.draw_shop(None);
            }
        } else if self.family_room {
            self.rooms_page = 0;
            self.mode = Mode::Invite;
            self.draw_rooms();
        } else {
            self.enter_room(self.room_cat, -1);
            self.mode = Mode::Play;
            self.redraw_all();
        }
    }

    // ---- profile -------------------------------------------------------

    pub(super) fn draw_cat_stats(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            let cat = pet.selected();
            g.fill_screen(BG);
            g.fill_rect(
                0,
                0,
                W,
                84,
                wall(ROOM_PAINTS[pet.room_color(ui.room_cat) as usize]),
            );
            g.fill_rect(0, 79, W, 9, wall(FLOOR_DAY));
            Kitty {
                x: 54,
                y: 85,
                scale: 1.25,
                ..Kitty::new(pet, cat)
            }
            .draw(g, pet);
            const NAME: [Font; 4] = [Font::SansBold12, Font::SansBold9, Font::Font2, Font::Font0];
            const SMALL: [Font; 2] = [Font::Font2, Font::Font0];
            left_fit(g, &NAME, pal::INK, pet.name(cat), 104, 15, 130);
            let sex = if pet.gender(cat) == Gender::Female {
                "Female"
            } else {
                "Male"
            };
            let about = text!(
                40,
                "{} {}",
                sex,
                ["kitten", "young cat", "adult"][pet.stage() as usize]
            );
            left_fit(
                g,
                &SMALL,
                pal::INK,
                message.unwrap_or(about.as_str()),
                104,
                33,
                130,
            );
            let days = pet.age_days(cat);
            left(
                g,
                Font::Font2,
                pal::INK,
                text!(20, "{} day{} old", days, if days == 1 { "" } else { "s" }).as_str(),
                104,
                46,
            );
            let life = pet.cat_life(cat);
            let loves = if life.favourite_known {
                text!(
                    40,
                    "Loves {}",
                    TOY_LOVES[pet.favourite(cat) as usize].trim_end_matches('!')
                )
            } else {
                text!(40, "Favourite toy: ?")
            };
            left_fit(g, &SMALL, pal::INK, loves.as_str(), 104, 59, 130);
            let trick = ["Trick: not yet", "Trick: high five", "Trick: backflip"]
                [life.trick.min(2) as usize];
            left_fit(g, &SMALL, pal::INK, trick, 104, 72, 130);

            let stats = pet.stats();
            let values = [
                stats.food / 10,
                stats.fun / 10,
                stats.energy / 10,
                pet.affection() as i16,
                stats.health / 10,
            ];
            let icons: [(&[icons::Layer], u16, &str); 5] = [
                (&icons::FOOD, theme::FOOD, "Food"),
                (&icons::PLAY, theme::PLAY, "Play"),
                (&icons::ENERGY, theme::ENERGY, "Energy"),
                (&icons::LOVE, theme::LOVE, "Love"),
                (&icons::HEALTH, theme::HEALTH, "Health"),
            ];
            g.fill_round_rect(6, 93, 228, 109, 10, TILE);
            for (i, (icon, color, label)) in icons.into_iter().enumerate() {
                let y = 105 + i as i32 * 21;
                let value = values[i] as i32;
                draw_stat_icon(g, 21, y, icon, color, TILE);
                left(g, Font::Font2, pal::INK, label, 35, y);
                g.fill_round_rect(82, y - 7, 109, 14, 7, HEADER_BG);
                g.fill_round_rect(84, y - 5, 105, 10, 5, BAR_BG);
                g.fill_round_rect(
                    84,
                    y - 5,
                    (105 * value / 100).max(10),
                    10,
                    5,
                    theme::level(value),
                );
                right(
                    g,
                    Font::Font2,
                    pal::INK,
                    text!(6, "{}%", value).as_str(),
                    229,
                    y,
                );
            }
            let others = pet.count() as i32 - 1;
            if others == 0 {
                g.fill_round_rect(6, 208, 228, 54, 9, EMPTY);
                center(g, Font::Font2, MUTED, "No friends here yet", W / 2, 235);
            }
            let first = ui.profile_page as i32 * 2;
            for (i, other) in (0..pet.count())
                .filter(|&other| other != cat)
                .skip(first as usize)
                .take(2)
                .enumerate()
            {
                let x = 6 + i as i32 * 116;
                g.fill_round_rect(x, 208, TILE_W, 54, 9, TILE);
                Kitty {
                    x: x + 20,
                    y: 254,
                    scale: 0.5,
                    ..Kitty::new(pet, other)
                }
                .draw(g, pet);
                left_fit(g, &NAME[1..], pal::INK, pet.name(other), x + 41, 225, 68);
                left_fit(
                    g,
                    &SMALL,
                    MUTED,
                    pet.relationship_label(cat, other),
                    x + 41,
                    245,
                    68,
                );
            }
            if others > 2 {
                dots(g, (others + 1) / 2, ui.profile_page as i32, 265);
            }
            g.fill_rect(0, NAV_Y, W, 320 - NAV_Y, NAV);
            for (i, label) in ["Room", "Dress up", "Vet"].into_iter().enumerate() {
                let x = 5 + i as i32 * 78;
                g.fill_round_rect(
                    x,
                    273,
                    74,
                    42,
                    9,
                    if i == 2 && pet.sick(cat) {
                        WINE
                    } else {
                        BUTTON
                    },
                );
                if i == 0 {
                    deck::room_label(g, x + 37);
                } else {
                    center(g, Font::Font2, CREAM, label, x + 37, 294);
                }
            }
        });
    }

    pub(super) fn press_cat_stats(&mut self, x: i32, y: i32) {
        if (204..NAV_Y).contains(&y) {
            let pages = self.pet.count() as i32 / 2;
            if pages > 1 {
                self.profile_page = ((self.profile_page as i32 + 1) % pages) as u8;
                self.draw_cat_stats(None);
            }
            return;
        }
        if y < NAV_Y {
            return;
        }
        match x / 80 {
            0 => {
                self.mode = Mode::Play;
                self.redraw_all();
            }
            1 => self.open_dress(Outfit::None),
            _ if self.pet.sick(self.pet.selected()) => self.open_checkup(),
            _ => self.draw_cat_stats(Some("No vet needed")),
        }
    }

    // ---- toys and finds ------------------------------------------------

    fn owns_tool(&self, tool: Tool) -> bool {
        match tool {
            Tool::Hands | Tool::Brush => true,
            Tool::Laser => self.pet.owns(Purchase::Laser),
            Tool::Feather => self.pet.owns(Purchase::Feather),
            Tool::Ball => self.pet.owns(Purchase::Ball),
        }
    }

    pub(super) fn draw_items(&mut self) {
        self.present(0, 320, |ui, g| {
            heading(g, "Toys");
            let placed = ui.balls[ui.room_cat as usize].placed;
            for (i, tool) in TOOLS.into_iter().enumerate() {
                let x = 5 + i as i32 * 46;
                let owned = ui.owns_tool(tool);
                if tool == ui.tool {
                    g.fill_round_rect(x - 2, 34, 48, 66, 10, GOLD);
                }
                g.fill_round_rect(x, 36, 44, 62, 9, if owned { TILE } else { EMPTY });
                deck::draw_tool(g, tool, x + 22, 59);
                center(
                    g,
                    Font::Font2,
                    if owned { pal::INK } else { MUTED },
                    if owned { TOOL_NAMES[i] } else { "Shop" },
                    x + 22,
                    86,
                );
            }
            if placed {
                g.fill_round_rect(6, 106, 228, 24, 8, QUIET);
                center(g, Font::Font2, CREAM, "Put the ball away", W / 2, 118);
            } else {
                center(
                    g,
                    Font::Font2,
                    MUTED,
                    "Pick one, then use it in the room",
                    W / 2,
                    118,
                );
            }
            left(g, Font::SansBold9, pal::INK, "Give a box toy", 10, 146);
            let label = text!(
                16,
                "Finds {}/{}",
                ui.pet.life().finds.count_ones(),
                life::FIND_COUNT
            );
            g.fill_round_rect(146, 135, 88, 21, 8, BUTTON);
            center(g, Font::Font2, CREAM, label.as_str(), 190, 145);
            for toy in 0..life::TOY_COUNT {
                let (x, y) = (5 + toy as i32 % 4 * 58, TOY_TOP + 2 + toy as i32 / 4 * 54);
                let owned = ui.pet.life().has_find(toy);
                g.fill_round_rect(x, y, 56, 50, 9, if owned { TILE } else { EMPTY });
                if owned {
                    draw_find(g, toy, x + 28, y + 25);
                    let cat = ui.pet.selected();
                    if ui.pet.cat_life(cat).favourite_known && ui.pet.favourite(cat) == toy {
                        art::draw_heart(g, x + 46, y + 9, 4, theme::PLAY);
                    }
                } else {
                    center(g, Font::SansBold12, rgb(134, 120, 152), "?", x + 28, y + 25);
                }
            }
            ui.page_nav(g, 1);
        });
    }

    pub(super) fn press_items(&mut self, x: i32, y: i32) {
        if self.press_nav(x, y, 1) {
            return;
        }
        let room = self.room_cat as usize;
        if (34..102).contains(&y) {
            let index = ((x - 5).max(0) / 46).min(4) as usize;
            let tool = TOOLS[index];
            if !self.owns_tool(tool) {
                self.mode = Mode::Shop;
                self.shop_tab = ShopTab::Toys;
                self.shop_page = 0;
                self.draw_shop(None);
                return;
            }
            self.tool = tool;
            self.mode = Mode::Play;
            self.redraw_all();
        } else if (102..132).contains(&y) && self.balls[room].placed {
            self.balls[room] = RoomBall::default();
            if self.tool == Tool::Ball {
                self.tool = Tool::Hands;
            }
            if self.walk_target != self.perch_x() || !self.perch_goal {
                self.walk_start = self.cat_x;
                self.walk_target = lround(self.cat_x);
            }
            self.draw_items();
        } else if (132..TOY_TOP).contains(&y) && x >= 140 {
            self.open_finds();
        } else if let Some(toy) = small_tile_hit(x, y, TOY_TOP, 54)
            && toy < life::TOY_COUNT as i32
            && self.pet.life().has_find(toy as u8)
        {
            self.give_toy(toy as u8);
        }
    }

    pub(super) fn open_finds(&mut self) {
        self.mode = Mode::Finds;
        self.finds_page = 0;
        self.draw_finds(None);
    }

    /// Everything a box can hold, one kind a page.
    pub(super) fn draw_finds(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let life = ui.pet.life();
            shop_head(g, &ui.pet, ShopTab::Finds, message);
            let (name, finds) = &FIND_GROUPS[ui.finds_page as usize];
            left(g, Font::Font2, pal::INK, name, 10, 79);
            let owned = finds.clone().filter(|&find| life.has_find(find)).count();
            right(
                g,
                Font::Font2,
                MUTED,
                text!(8, "{}/{}", owned, finds.len()).as_str(),
                230,
                79,
            );
            for (i, find) in finds.clone().enumerate() {
                let i = i as i32;
                draw_find_tile(g, &ui.pet, find, 5 + i % 4 * 58, FINDS_TOP + i / 4 * 71);
            }
            pager(g, FIND_GROUPS.len() as i32, ui.finds_page as i32);
            g.fill_rect(68, PAGER_Y, 104, 28, BG);
            let all = text!(
                16,
                "{} of {} found",
                life.finds.count_ones(),
                life::FIND_COUNT
            );
            center(g, Font::Font2, MUTED, all.as_str(), W / 2, PAGER_Y + 6);
            dots(
                g,
                FIND_GROUPS.len() as i32,
                ui.finds_page as i32,
                PAGER_Y + 22,
            );
            ui.page_nav(g, 2);
        });
    }

    pub(super) fn press_finds(&mut self, x: i32, y: i32) {
        if self.press_nav(x, y, 2) || self.press_shop_tabs(x, y) {
            return;
        }
        if let Some(page) = pager_hit(x, y, FIND_GROUPS.len() as i32, self.finds_page as i32) {
            self.finds_page = page;
            self.draw_finds(None);
            return;
        }
        let Some(i) = small_tile_hit(x, y, FINDS_TOP, 71) else {
            return;
        };
        let Some(find) = FIND_GROUPS[self.finds_page as usize]
            .1
            .clone()
            .nth(i as usize)
        else {
            return;
        };
        if !self.pet.life().has_find(find) {
            self.draw_finds(Some("Hides in the daily box"));
        } else if find < life::TOY_COUNT {
            self.give_toy(find);
        } else if find == life::CROWN {
            self.open_dress(Outfit::Crown);
        } else if self.pet.life().shelf_room != 0 {
            self.open_shelf();
        } else {
            self.draw_finds(Some("Buy the shelf under Room"));
        }
    }

    // ---- shelf ---------------------------------------------------------

    pub(super) fn open_shelf(&mut self) {
        self.mode = Mode::Shelf;
        self.finds_page = 0;
        self.shelf_place = (0..3)
            .find(|&place| self.pet.shelf_find(place).is_none())
            .unwrap_or(0) as u8;
        self.draw_shelf_page();
    }

    fn owned_find(&self, index: i32) -> Option<u8> {
        (0..life::FIND_COUNT)
            .filter(|&find| self.pet.life().has_find(find))
            .nth(index as usize)
    }

    pub(super) fn draw_shelf_page(&mut self) {
        let now = millis();
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            g.fill_screen(wall(ROOM_PAINTS[pet.room_color(ui.room_cat) as usize]));
            button(g, 5, 4, 72, 26, BUTTON, CREAM, "Done");
            let pages = (pet.life().finds.count_ones() as i32 + 7) / 8;
            if pages > 1 {
                button(g, 163, 4, 72, 26, BUTTON, CREAM, "More");
            }
            g.enlarged(26, 34, 94, 46, 2, |g| {
                draw_shelf(g, 6, 32, pet, now as f32 / 1000.0)
            });
            let x = 40 + ui.shelf_place as i32 * 52;
            for inset in 0..2 {
                g.draw_round_rect(
                    x + inset,
                    46 + inset,
                    52 - 2 * inset,
                    50 - 2 * inset,
                    8,
                    GOLD,
                );
            }
            if pet.shelf_find(ui.shelf_place as usize).is_none() {
                center(g, Font::SansBold18, CREAM, "+", x + 26, 71);
            }
            g.fill_round_rect(0, 128, W, 212, 14, BG);
            if pages == 0 {
                center(
                    g,
                    Font::Font2,
                    pal::INK,
                    "Open boxes to find things for it",
                    W / 2,
                    180,
                );
                return;
            }
            center(
                g,
                Font::Font2,
                pal::INK,
                "Tap a place, then a find",
                W / 2,
                142,
            );
            for i in 0..8 {
                let Some(find) = ui.owned_find(ui.finds_page as i32 * 8 + i) else {
                    break;
                };
                let (x, y) = (5 + i % 4 * 58, SHELF_PICKS_TOP + i / 4 * 78);
                let here = pet.shelf_find(ui.shelf_place as usize) == Some(find);
                g.fill_round_rect(x, y, 56, 74, 9, if here { GOLD } else { TILE });
                if here {
                    g.fill_round_rect(x + 2, y + 2, 52, 70, 8, TILE);
                }
                draw_find(g, find, x + 28, y + 29);
                let name = FIND_NAMES[find as usize];
                g.set_font(Font::Font2);
                let font = if g.text_width(name) > 54 {
                    Font::Font0
                } else {
                    Font::Font2
                };
                center(g, font, pal::INK, name, x + 28, y + 60);
            }
        });
    }

    pub(super) fn press_shelf_page(&mut self, x: i32, y: i32) {
        if y < 36 {
            if x < 90 {
                self.mode = Mode::Play;
                self.redraw_all();
            } else if x >= 150 {
                let pages = 1.max(self.pet.life().finds.count_ones().div_ceil(8));
                self.finds_page = ((self.finds_page as u32 + 1) % pages) as u8;
                self.draw_shelf_page();
            }
            return;
        }
        if y < 128 {
            self.shelf_place = ((x - 40) / 52).clamp(0, 2) as u8;
        } else if let Some(i) = small_tile_hit(x, y, SHELF_PICKS_TOP, 78).filter(|&i| i < 8)
            && let Some(find) = self.owned_find(self.finds_page as i32 * 8 + i)
        {
            self.pet.arrange_shelf(self.shelf_place as usize, find);
        }
        self.draw_shelf_page();
    }

    // ---- clothes -------------------------------------------------------

    /// Opens the wardrobe at the place this item belongs.
    pub(super) fn open_dress(&mut self, item: Outfit) {
        self.dress_tab = WARDROBE
            .iter()
            .position(|items| items.contains(&item))
            .unwrap_or(1) as u8;
        self.mode = Mode::Dress;
        self.draw_dress(None);
    }

    pub(super) fn draw_dress(&mut self, message: Option<&str>) {
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            let cat = pet.selected();
            shop_head(g, pet, ShopTab::Clothes, message);
            g.fill_rect(
                0,
                70,
                W,
                82,
                wall(ROOM_PAINTS[pet.room_color(ui.room_cat) as usize]),
            );
            g.fill_rect(0, 132, W, 20, wall(FLOOR_DAY));
            g.fill_ellipse(W / 2, 144, 50, 6, wall(rgb(86, 152, 186)));
            Kitty {
                y: 146,
                scale: 1.1,
                joy: true,
                ..Kitty::new(pet, cat)
            }
            .draw(g, pet);
            for (i, label) in ["Head", "Neck", "Body"].into_iter().enumerate() {
                let x = 5 + i as i32 * 78;
                let on = i == ui.dress_tab as usize;
                g.fill_round_rect(x, PLACES_TOP, 74, 28, 9, if on { BUTTON } else { EMPTY });
                center(
                    g,
                    Font::SansBold9,
                    if on { CREAM } else { MUTED },
                    label,
                    x + 31,
                    PLACES_TOP + 14,
                );
                if pet.worn(cat) & [life::HEAD, life::NECK, life::BODY][i] != 0 {
                    g.fill_circle(x + 63, PLACES_TOP + 14, 4, GOLD);
                } else {
                    g.draw_ellipse(x + 63, PLACES_TOP + 14, 4, 4, MUTED);
                }
            }
            for (i, &item) in WARDROBE[ui.dress_tab as usize].iter().enumerate() {
                let x = 5 + i as i32 * 58;
                let on = pet.wears(cat, item);
                let owned = pet.owns_outfit(item);
                g.fill_round_rect(x, OUTFIT_TOP, 56, 74, 9, if on { GOLD } else { TILE });
                if on {
                    g.fill_round_rect(x + 2, OUTFIT_TOP + 2, 52, 70, 8, TILE);
                }
                if owned || item != Outfit::Crown {
                    garment(g, item, x + 28, 210);
                } else {
                    g.silhouette(x + 8, 192, 40, 36, rgb(150, 136, 166), |g| {
                        garment(g, item, 20, 18)
                    });
                }
                center(
                    g,
                    Font::Font2,
                    pal::INK,
                    OUTFIT_SHORT[item as usize],
                    x + 28,
                    236,
                );
                if on {
                    center(g, Font::Font2, rgb(128, 82, 0), "On", x + 28, 252);
                } else if !owned && item == Outfit::Crown {
                    center(g, Font::Font0, MUTED, "Rare", x + 28, 252);
                } else if !owned {
                    coin(g, x + 18, 252);
                    left(
                        g,
                        Font::Font2,
                        pal::INK,
                        text!(4, "{}", Pet::outfit_price(item)).as_str(),
                        x + 28,
                        252,
                    );
                }
            }
            ui.page_nav(g, 2);
        });
    }

    pub(super) fn press_dress(&mut self, x: i32, y: i32) {
        if self.press_nav(x, y, 2) || self.press_shop_tabs(x, y) {
            return;
        }
        if (PLACES_TOP - 3..OUTFIT_TOP - 3).contains(&y) {
            self.dress_tab = (x / 80).clamp(0, 2) as u8;
            self.draw_dress(None);
        } else if (OUTFIT_TOP..OUTFIT_TOP + 76).contains(&y) && x >= 5 {
            let Some(&item) = WARDROBE[self.dress_tab as usize].get(((x - 5) / 58) as usize) else {
                return;
            };
            if !self.pet.toggle_outfit(item) {
                let message = if item == Outfit::Crown {
                    "The crown hides in a box"
                } else if self.pet.coins() < Pet::outfit_price(item) as u16
                    && !self.pet.owns_outfit(item)
                {
                    "Not enough coins yet"
                } else {
                    "Could not save"
                };
                self.draw_dress(Some(message));
                return;
            }
            let cat = self.pet.selected();
            if self.pet.wears(cat, item) && Wish::from(self.pet.cat_life(cat).wish).outfit() == item
            {
                self.fulfill_wish(Wish::from(self.pet.cat_life(cat).wish));
            }
            self.draw_dress(None);
        }
    }

    // ---- shop ----------------------------------------------------------

    fn shop_items(&self) -> i32 {
        match self.shop_tab {
            ShopTab::Toys | ShopTab::Services => 3,
            _ => Decor::COUNT as i32 + 2,
        }
    }

    fn shop_item(&self, index: i32) -> Item {
        match self.shop_tab {
            ShopTab::Toys => Item::Toy(index as usize),
            ShopTab::Services => Item::Service(index),
            _ if index == 0 => Item::Shelf,
            _ if index <= Decor::COUNT as i32 => Item::Decor(Decor::from(index as u8 - 1)),
            _ => Item::Paint,
        }
    }

    pub(super) fn draw_shop(&mut self, message: Option<&str>) {
        let count = self.shop_items();
        self.present(0, 320, |ui, g| {
            let pet = &ui.pet;
            shop_head(g, pet, ui.shop_tab, message);
            for i in 0..PER_PAGE {
                let index = ui.shop_page as i32 * PER_PAGE + i;
                if index >= count {
                    break;
                }
                let (x, y) = tile_at(i, SHOP_TOP, SHOP_H, 4);
                ui.draw_shop_tile(g, ui.shop_item(index), x, y);
            }
            pager(g, (count + PER_PAGE - 1) / PER_PAGE, ui.shop_page as i32);
            if ui.shop_tab == ShopTab::Furniture {
                g.fill_rect(68, PAGER_Y, 104, 28, BG);
                let room = text!(24, "{}'s room", pet.name(ui.room_cat));
                g.set_font(Font::Font2);
                let room = if g.text_width(room.as_str()) > 100 {
                    pet.name(ui.room_cat)
                } else {
                    room.as_str()
                };
                center(g, Font::Font2, MUTED, room, W / 2, PAGER_Y + 6);
                dots(
                    g,
                    (count + PER_PAGE - 1) / PER_PAGE,
                    ui.shop_page as i32,
                    PAGER_Y + 22,
                );
            }
            ui.page_nav(g, 2);
        });
    }

    fn draw_shop_tile(&self, g: &mut Gfx, item: Item, x: i32, y: i32) {
        let pet = &self.pet;
        g.fill_round_rect(x, y, TILE_W, SHOP_H, 10, TILE);
        let preview = |g: &mut Gfx, item: i32, furniture: bool| {
            g.enlarged(x + 28, y, 28, 24, 2, |g| {
                draw_shop_preview(g, 14, 12, item, furniture)
            });
        };
        let full = pet.count() >= MAX_CATS;
        // Name, price, and what to say instead of a price.
        let (name, price, status) = match item {
            Item::Toy(i) => {
                preview(g, i as i32, false);
                (
                    TOY_ITEMS[i],
                    Pet::price(TOY_PURCHASES[i]),
                    if pet.owns(TOY_PURCHASES[i]) {
                        "Yours"
                    } else {
                        ""
                    },
                )
            }
            Item::Shelf => {
                let shelf = |g: &mut Gfx| {
                    g.fill_round_rect(x + 16, y + 32, 80, 6, 2, rgb(199, 153, 108));
                    draw_find(g, 14, x + 30, y + 20);
                    draw_find(g, 16, x + 56, y + 20);
                    draw_find(g, 10, x + 82, y + 20);
                };
                shelf(g);
                let status = if pet.shelf_in(self.room_cat) {
                    "Here"
                } else if pet.life().shelf_room != 0 {
                    "Move it here"
                } else {
                    ""
                };
                ("Show-off shelf", life::SHELF_PRICE, status)
            }
            Item::Decor(decor) => {
                preview(g, decor as i32, true);
                let status = if pet.decor_placed(self.room_cat, decor) {
                    "Placed"
                } else if pet.owns_decor(self.room_cat, decor) {
                    "Stored"
                } else {
                    ""
                };
                (
                    DECOR_ITEMS[decor as usize],
                    Pet::decor_price(decor) as u16,
                    status,
                )
            }
            Item::Paint => {
                for (i, paint) in ROOM_PAINTS.into_iter().enumerate() {
                    g.fill_circle(
                        x + 30 + i as i32 % 3 * 26,
                        y + 14 + i as i32 / 3 * 22,
                        9,
                        shade(paint),
                    );
                    g.fill_circle(
                        x + 30 + i as i32 % 3 * 26,
                        y + 14 + i as i32 / 3 * 22,
                        8,
                        paint,
                    );
                }
                ("Wall color", 0, "Free")
            }
            Item::Service(0) => {
                g.fill_round_rect(x + 8, y + 12, 96, 24, 7, BUTTON);
                center(
                    g,
                    Font::Font2,
                    CREAM,
                    pet.name(pet.selected()),
                    x + 56,
                    y + 24,
                );
                ("Rename cat", RENAME_PRICE, "")
            }
            Item::Service(1) => {
                art::draw_cat_sitting(
                    g,
                    x + 56,
                    y + 43,
                    &CatPose {
                        scale: 0.42,
                        ..CatPose::default()
                    },
                );
                (
                    "Cat shelter",
                    Pet::price(Purchase::Adopt),
                    if full { "House full" } else { "" },
                )
            }
            Item::Service(_) => {
                preview(g, 4, false);
                (
                    "Spare room",
                    ROOM_PRICE,
                    if pet.room_ready() {
                        "Empty and ready"
                    } else if full {
                        "House full"
                    } else {
                        ""
                    },
                )
            }
        };
        left(g, Font::Font2, pal::INK, name, x + 8, y + 51);
        if !status.is_empty() {
            left(g, Font::Font2, rgb(28, 100, 62), status, x + 8, y + 66);
            return;
        }
        coin(g, x + 14, y + 66);
        let coins = pet.coins();
        let label = if price <= coins {
            text!(20, "{}", price)
        } else {
            text!(20, "{}/{}", coins, price)
        };
        left(
            g,
            Font::Font2,
            if price <= coins { pal::INK } else { MUTED },
            label.as_str(),
            x + 25,
            y + 66,
        );
    }

    fn press_shop_tabs(&mut self, x: i32, y: i32) -> bool {
        if !(32..70).contains(&y) {
            return false;
        }
        match SHOP_TABS
            .iter()
            .rposition(|&(_, left, _)| x >= left - 1)
            .unwrap_or(0)
        {
            0 => self.shop_tab = ShopTab::Toys,
            1 => self.shop_tab = ShopTab::Furniture,
            2 => {
                self.open_dress(Outfit::None);
                return true;
            }
            3 => self.shop_tab = ShopTab::Services,
            _ => {
                self.open_finds();
                return true;
            }
        }
        self.mode = Mode::Shop;
        self.shop_page = 0;
        self.draw_shop(None);
        true
    }

    pub(super) fn press_shop(&mut self, x: i32, y: i32) {
        if self.press_nav(x, y, 2) || self.press_shop_tabs(x, y) {
            return;
        }
        let count = self.shop_items();
        if let Some(page) = pager_hit(
            x,
            y,
            (count + PER_PAGE - 1) / PER_PAGE,
            self.shop_page as i32,
        ) {
            self.shop_page = page;
            self.draw_shop(None);
            return;
        }
        let Some(i) = tile_hit(x, y, SHOP_TOP, SHOP_H, 4).filter(|&i| i < PER_PAGE) else {
            return;
        };
        let index = self.shop_page as i32 * PER_PAGE + i;
        if index >= count {
            return;
        }
        const POOR: &str = "Not enough coins yet";
        match self.shop_item(index) {
            Item::Toy(i) => {
                if !self.pet.owns(TOY_PURCHASES[i]) {
                    let bought = self.pet.buy(TOY_PURCHASES[i]);
                    self.draw_shop(Some(if bought { "Now under Toys" } else { POOR }));
                }
            }
            Item::Shelf => {
                if self.pet.shelf_in(self.room_cat) {
                    self.open_shelf();
                } else if self.pet.hang_shelf(self.room_cat) {
                    // The picture makes room left of the window.
                    let picture = self.pet.decor_position(self.room_cat, Decor::Picture) as i32;
                    if self.pet.decor_placed(self.room_cat, Decor::Picture)
                        && self.window_x() >= 40
                        && (self.shelf_x() - 16..self.shelf_x() + finds::SHELF_W + 16)
                            .contains(&picture)
                    {
                        self.pet.set_decor(self.room_cat, Decor::Picture, 18, true);
                    }
                    self.open_shelf();
                } else {
                    self.draw_shop(Some(POOR));
                }
            }
            Item::Decor(decor) => {
                self.placing_decor = decor;
                self.decor_preview_x = self.pet.decor_position(self.room_cat, decor) as i32;
                self.mode = Mode::PlaceDecor;
                self.draw_placement(None);
            }
            Item::Paint => {
                self.mode = Mode::Paint;
                self.draw_paint(None);
            }
            Item::Service(0) => {
                if self.pet.coins() >= RENAME_PRICE {
                    self.open_name(Mode::Shop);
                } else {
                    self.draw_shop(Some(POOR));
                }
            }
            Item::Service(1) => self.open_shelter(),
            Item::Service(_) => {
                if !self.pet.room_ready() && self.pet.count() < MAX_CATS {
                    let bought = self.pet.buy_room();
                    self.draw_shop(Some(if bought { "Ready for a new cat" } else { POOR }));
                }
            }
        }
    }

    pub(super) fn open_shelter(&mut self) {
        self.shelter_day = self.pet.shelter_day();
        self.shelter_selection = -1;
        self.mode = Mode::Shelter;
        self.draw_shelter(None);
    }

    // ---- games ---------------------------------------------------------

    pub(super) fn draw_games(&mut self, refused: bool) {
        self.present(0, 320, |ui, g| {
            if refused {
                let left_ms = ui.grudge_until.wrapping_sub(millis()).wrapping_add(999) / 1000;
                heading(g, "");
                left(
                    g,
                    Font::Font2,
                    WINE,
                    text!(
                        40,
                        "Sulking, no games for {}:{:02}",
                        left_ms / 60,
                        left_ms % 60
                    )
                    .as_str(),
                    10,
                    18,
                );
            } else {
                heading(g, "Play a game");
            }
            for i in 0..6 {
                let (x, y) = tile_at(i, GAME_TOP, GAME_H, 4);
                let open = i < 4 || ui.pet.has_companion();
                g.fill_round_rect(x, y, TILE_W, GAME_H, 10, if open { TILE } else { EMPTY });
                let (cx, cy) = (x + 56, y + 26);
                match i {
                    0 => sprites::LADYBUG[0].draw(g, cx, cy + 11, false),
                    1 => games::draw_lake_fish(g, cx, cy, games::FishLook::Clown, 0),
                    2 => {
                        g.fill_round_rect(x + 28, y + 9, 56, 34, 6, rgb(52, 122, 82));
                        g.fill_round_rect(x + 32, y + 21, 48, 10, 3, rgb(206, 188, 156));
                        art::draw_maze_mouse(g, cx + 6, cy, 1, 0, 1.0, 0);
                    }
                    3 => {
                        sprites::BOX.draw(g, cx - 15, cy + 13, false);
                        sprites::YARN[0].draw(g, cx + 14, cy + 13, false);
                    }
                    4 => {
                        art::draw_ball(g, cx, cy, 13, rgb(211, 94, 123));
                        for side in [-1, 1] {
                            g.draw_wide_line(
                                cx + side * 20,
                                cy - 6,
                                cx + side * 28,
                                cy + 4,
                                2.0,
                                MUTED,
                            );
                        }
                    }
                    _ => {
                        art::draw_fish(g, cx - 18, cy, 12, rgb(50, 127, 176));
                        g.fill_ellipse(cx + 18, cy, 12, 8, rgb(232, 154, 74));
                    }
                }
                center(
                    g,
                    Font::SansBold9,
                    if open { pal::INK } else { MUTED },
                    if open {
                        GAME_NAMES[i as usize]
                    } else {
                        "Needs 2 cats"
                    },
                    cx,
                    y + 58,
                );
                let best = ui.pet.life().best[i as usize];
                if open && best != 0 {
                    for star in 0..3 {
                        let earned = star < Pet::stars(i as u8, best) as i32;
                        deck::star(
                            g,
                            x + 12,
                            y + 37 - star * 13,
                            6.0,
                            if earned { deck::GOLD_DARK } else { EMPTY },
                        );
                    }
                }
                if i == 3 && ui.pet.toys_done() != 0 {
                    left(
                        g,
                        Font::Font2,
                        MUTED,
                        text!(8, "{}/{}", ui.pet.toys_done(), life::TOY_LEVELS).as_str(),
                        x + 7,
                        y + 11,
                    );
                }
                if open && ui.pet.life().played & (1 << i) == 0 {
                    coin(g, x + 88, y + 11);
                    left(g, Font::Font2, pal::INK, "+3", x + 96, y + 11);
                }
            }
            button(g, 14, 270, 212, 40, BUTTON, CREAM, "Back to the room");
        });
    }

    pub(super) fn press_games(&mut self, x: i32, y: i32) {
        if y >= NAV_Y {
            self.mode = Mode::Play;
            self.redraw_all();
            return;
        }
        let Some(i) = tile_hit(x, y, GAME_TOP, GAME_H, 4) else {
            return;
        };
        if i < 6 && (i < 4 || self.pet.has_companion()) {
            if self.sulking() {
                self.draw_games(true); // won't play while sulking
            } else {
                self.start_game(GAMES[i as usize], millis());
            }
        }
    }
}
