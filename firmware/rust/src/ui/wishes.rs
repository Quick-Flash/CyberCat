//! Whims (white, small, short) and gold wishes (saved, one at a time).

use super::scenes::{Leap, Scene};
use super::*;

const WHIM_MS: u32 = 5 * 60_000;
const WHIM_GAP_MS: u32 = 3 * 60_000;
const WISH_GAP_MS: u32 = 15 * 60_000;

/// What a tap on a white bubble says.
const LABELS: [&str; Wish::COUNT as usize] = [
    "",
    "Wants brushing",
    "Wants to play a game",
    "Wants the perch",
    "Wants a nap",
    "Wants pets",
    "Wants a visit",
    "Wants it brighter",
    "Wants it darker",
    "Wants the ball",
    "Wants the feather",
    "Wants the laser",
    "Wants a playmate",
    "Wants a snack",
    "Wants a toy",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
];

/// Only gold wishes; clothes have one label.
pub(crate) fn wish_label(wish: u8) -> &'static str {
    match LABELS[(wish as usize).min(LABELS.len() - 1)] {
        "" => "Wants to dress up",
        label => label,
    }
}

impl Wish {
    fn wearing(outfit: Outfit) -> Self {
        Self::from(Wish::Bandana as u8 + outfit as u8 - 1)
    }

    pub(super) fn outfit(self) -> Outfit {
        match (self as u8).checked_sub(Wish::Bandana as u8) {
            Some(index) => Outfit::from(index + 1),
            None => Outfit::None,
        }
    }
}

impl Ui<'_> {
    /// Lets the first whim and wish come soon after a start.
    pub(super) fn begin_wishes(&mut self, now: u32) {
        self.wish_at = [now.wrapping_sub(WHIM_GAP_MS - 20_000); N];
        self.gold_at = [now.wrapping_sub(WISH_GAP_MS - 45_000); N];
    }

    pub(super) fn update_wish(&mut self, now: u32) {
        let cat = self.pet.selected();
        let c = cat as usize;
        let life = self.pet.cat_life(cat);
        if life.wish != 0 && life.dream && now.wrapping_sub(self.gold_at[c]) >= WISH_GAP_MS {
            self.pet.make_wish(cat, 0, 0, false); // dreams make way for wishes that pay
            self.gold_at[c] = now;
        }
        if self.wishes[c] != Wish::None && now.wrapping_sub(self.wish_at[c]) >= WHIM_MS {
            self.wishes[c] = Wish::None;
            self.wish_at[c] = now;
        }
        if self.pet.sleeping() || self.pet.sick(cat) || self.pet.needs_profile() {
            return;
        }
        if self.wishes[c] == Wish::None && now.wrapping_sub(self.wish_at[c]) >= WHIM_GAP_MS {
            self.wishes[c] = self.pick_whim();
            self.wish_at[c] = now;
        }
        if self.pet.cat_life(cat).wish == 0
            && self.pet.wish_open(cat)
            && now.wrapping_sub(self.gold_at[c]) >= WISH_GAP_MS
        {
            self.pick_wish(cat);
            self.gold_at[c] = now;
        }
    }

    fn pick_whim(&self) -> Wish {
        let stats = self.pet.stats();
        if stats.energy < 330 {
            return Wish::Nap;
        }
        if stats.food < 700 && random(3) == 0 {
            return Wish::Eat;
        }
        if random(4) == 0 {
            let shade = self.room_shade[self.room_cat as usize] as u8 as f32;
            let darkness = self.room_darkness(daylight_darkness(false), shade);
            return if darkness <= BRIGHT_WISH_MAX {
                Wish::Dark
            } else if darkness >= DARK_WISH_MIN || random(2) != 0 {
                Wish::Bright
            } else {
                Wish::Dark
            };
        }
        [Wish::Pet, Wish::Brush, Wish::Play][random(3) as usize]
    }

    fn pick_wish(&mut self, cat: u8) {
        // A few tries, so most wishes are for something the household has.
        for attempt in 0..6 {
            let wish = [
                Wish::Ball,
                Wish::Feather,
                Wish::Laser,
                Wish::Perch,
                Wish::Visit,
                Wish::PlayWithCat,
                Wish::Toy,
                Wish::Bandana,
            ][random(8) as usize];
            let mut target = 0;
            let (wish, possible, owned) = match wish {
                Wish::Ball => (wish, true, self.pet.owns(Purchase::Ball)),
                Wish::Feather => (wish, true, self.pet.owns(Purchase::Feather)),
                Wish::Laser => (wish, true, self.pet.owns(Purchase::Laser)),
                Wish::Perch => (
                    wish,
                    true,
                    self.pet.decor_placed(self.room_cat, Decor::Perch),
                ),
                Wish::Visit => {
                    let hosts = (0..self.pet.count()).filter(|&other| {
                        other != cat
                            && self.pet.home_room(cat) == cat
                            && self.pet.home_room(other) == other
                    });
                    let count = hosts.clone().count() as i32;
                    if count != 0 {
                        target = hosts.clone().nth(random(count) as usize).unwrap();
                    }
                    (wish, count != 0, true)
                }
                Wish::PlayWithCat => (wish, self.pet.has_companion(), true),
                Wish::Toy => {
                    let known = self.pet.cat_life(cat).favourite_known;
                    (
                        wish,
                        known && self.pet.life().has_find(self.pet.favourite(cat)),
                        true,
                    )
                }
                _ => {
                    let outfit = Outfit::from(1 + random(Outfit::COUNT as i32 - 1) as u8);
                    let owned = self.pet.owns_outfit(outfit);
                    (
                        Wish::wearing(outfit),
                        !self.pet.wears(cat, outfit) && (owned || outfit != Outfit::Crown),
                        owned,
                    )
                }
            };
            if possible && (owned || attempt >= 3 || random(4) == 0) {
                self.pet.make_wish(cat, wish as u8, target, !owned);
                return;
            }
        }
    }

    pub(super) fn fulfill_wish(&mut self, wish: Wish) {
        self.grant(self.pet.selected(), wish);
    }

    pub(super) fn grant(&mut self, cat: u8, wish: Wish) {
        let c = cat as usize;
        let whim = self.wishes[c] == wish;
        let gold = self.pet.cat_life(cat).wish == wish as u8;
        if wish == Wish::None || !(whim || gold) {
            return;
        }
        let now = millis();
        let mut coins = 0;
        if whim {
            self.wishes[c] = Wish::None;
            self.wish_at[c] = now;
            coins += self.pet.grant_whim(cat);
        }
        if gold {
            self.gold_at[c] = now;
            coins += self.pet.grant_wish(cat);
        }
        if cat != self.pet.selected() {
            return;
        }
        self.wish_done_at = now.max(1);
        self.wish_paid = coins as u8;
        let label = if gold {
            "Wish granted"
        } else {
            "Just what I wanted"
        };
        self.toast(
            if coins != 0 {
                text!(40, "{}  +{}", label, coins)
            } else {
                text!(40, "{}", label)
            },
            gold,
        );
        if gold && self.pet.cat_life(cat).trick != 0 {
            self.leap = Leap {
                kind: self.pet.cat_life(cat).trick,
                at: now,
            };
        }
    }

    pub(super) fn fulfill_play_with_cat(&mut self, other: u8) {
        self.fulfill_wish(Wish::PlayWithCat);
        self.fulfill_wish(Wish::Play);
        self.grant(other, Wish::PlayWithCat);
    }

    pub(super) fn press_bubble(&mut self) {
        let Some(bubble) = self.bubble else { return };
        if bubble.gold {
            self.start_scene(Scene::Wish);
        } else {
            self.toast(text!(40, "{}", LABELS[bubble.wish as usize]), false);
        }
    }

    /// Title, button and whether the wish needs the shop first.
    pub(super) fn wish_card(&self) -> (Text<24>, Text<24>, Option<u16>) {
        let cat = self.pet.selected();
        let wish = Wish::from(self.pet.cat_life(cat).wish);
        let target = self.pet.name(self.pet.cat_life(cat).wish_cat);
        let outfit = wish.outfit();
        let price = match wish {
            Wish::Ball => (!self.pet.owns(Purchase::Ball)).then(|| Pet::price(Purchase::Ball)),
            Wish::Feather => {
                (!self.pet.owns(Purchase::Feather)).then(|| Pet::price(Purchase::Feather))
            }
            Wish::Laser => (!self.pet.owns(Purchase::Laser)).then(|| Pet::price(Purchase::Laser)),
            Wish::Perch if !self.pet.owns_decor(self.room_cat, Decor::Perch) => {
                Some(Pet::decor_price(Decor::Perch) as u16)
            }
            _ if outfit != Outfit::None && !self.pet.owns_outfit(outfit) => {
                Some(Pet::outfit_price(outfit) as u16)
            }
            _ => None,
        };
        let (title, action) = match wish {
            Wish::Ball => (text!(24, "Ball time"), "Pick up the ball"),
            Wish::Feather => (text!(24, "Feather time"), "Pick up feather"),
            Wish::Laser => (text!(24, "Laser chase"), "Pick up laser"),
            Wish::Perch => (text!(24, "A high seat"), "To the perch"),
            Wish::Visit => (text!(24, "Visit {}", target), "Visit now"),
            Wish::PlayWithCat => (text!(24, "A playmate"), "Play together"),
            Wish::Toy => (text!(24, "Favourite toy"), "Give the toy"),
            _ => (text!(24, "{}", CLOTHES_ITEMS[outfit as usize]), "Dress up"),
        };
        let action = match price {
            Some(price) => text!(24, "Shop  {}", price),
            None => text!(24, "{}", action),
        };
        (title, action, price)
    }

    /// The card's main button starts what the cat wished for.
    pub(super) fn start_wish(&mut self) {
        let cat = self.pet.selected();
        let life = *self.pet.cat_life(cat);
        let wish = Wish::from(life.wish);
        let (_, _, price) = self.wish_card();
        self.finish_scene();
        if wish.outfit() != Outfit::None {
            self.open_dress(wish.outfit());
            return;
        }
        if price.is_some()
            || (wish == Wish::Perch && !self.pet.decor_placed(self.room_cat, Decor::Perch))
        {
            self.mode = Mode::Shop;
            self.shop_tab = if wish == Wish::Perch {
                ShopTab::Furniture
            } else {
                ShopTab::Toys
            };
            self.shop_page = 0;
            self.draw_shop(None);
            return;
        }
        match wish {
            Wish::Ball => self.tool = Tool::Ball,
            Wish::Feather => self.tool = Tool::Feather,
            Wish::Laser => self.tool = Tool::Laser,
            Wish::Perch => self.go_to_perch(),
            Wish::Visit => {
                self.enter_room(cat, life.wish_cat as i32);
                self.redraw_all();
            }
            Wish::PlayWithCat => {
                self.mode = Mode::Games;
                self.draw_games(false);
            }
            Wish::Toy => self.give_toy(self.pet.favourite(cat)),
            _ => {}
        }
    }

    pub(super) fn give_toy(&mut self, toy: u8) {
        if self.sulking() || self.pet.sleeping() || self.pet.sick(self.pet.selected()) {
            self.mode = Mode::Play;
            self.redraw_all();
            self.toast(text!(40, "Not right now"), false);
            return;
        }
        let gift = self.pet.give_toy(toy);
        self.start_scene(Scene::Gift(toy, gift));
        if gift != crate::life::Gift::Ignored && toy == self.pet.favourite(self.pet.selected()) {
            self.fulfill_wish(Wish::Toy);
        }
    }
}
