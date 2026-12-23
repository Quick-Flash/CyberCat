//! Daily life around the household: days, streaks, wishes, boxes, finds, clothes, parties and sick days.
//! Everything here is zero in saves written before it existed.

use crate::pet::{Household, Io, MAX_CATS, MEDICINE_PRICE, Outfit, Pet, VET_PRICE};
use crate::sys::{random, time};
use crate::tz::{self, CLOCK_SET};

const N: usize = MAX_CATS as usize;
/// The board's day starts at 5:00 local time.
const DAY_START_MIN: u32 = 5 * 60;
pub const SHELF_PRICE: u16 = 60;
pub const WHIM_LIMIT: u8 = 5;
pub const WISH_LIMIT: u8 = 5;
const WHIM_COINS: u16 = 1;
const WISH_COINS: u16 = 3;
const FIRST_PLAY_COINS: u16 = 3;
const DUPLICATE_COINS: u16 = 2;
const PARTY_COINS: u16 = 10;
const BAD_DAY_DROP: u8 = 5;
const STREAK_COINS: [u8; 14] = [2, 4, 5, 6, 7, 7, 8, 8, 8, 9, 9, 9, 9, 10];

pub const FIND_COUNT: u8 = 24;
pub const TOY_COUNT: u8 = 8;
pub const RARE_FIRST: u8 = 20;
pub const CROWN: u8 = 20;
pub const GLOBE: u8 = 21;
pub const STAR: u8 = 22;
pub const GOLDIE: u8 = 23;
/// Finds from outside, which can bring a visitor to the window.
pub const OUTSIDE: core::ops::Range<u8> = 8..14;

const DOSE_GAP_MIN: u32 = 4 * 60;
const REST_ONLY_MIN: u32 = 4 * 24 * 60;
const TRICK_DAYS: u32 = 30;

pub const COLD: u8 = 1;
pub const TUMMY: u8 = 2;
pub const PAW: u8 = 3;

/// Per-cat extras.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct CatLife {
    /// Calendar days since 1970; 0 until the clock is first set.
    pub born: u16,
    pub met: u16,
    pub birthdays: u8,
    pub meet_days: u8,
    /// Bit per [`Outfit`].
    pub worn: u16,
    /// The gold wish: a `ui::Wish`, 0 for none.
    pub wish: u8,
    pub wish_cat: u8,
    /// The wish was for something not owned, so it pays nothing.
    pub dream: bool,
    pub swapped: bool,
    pub wishes_paid: u8,
    pub gifted: bool,
    pub favourite_known: bool,
    pub trick: u8,
    pub illness: u8,
    pub doses: u8,
    /// Care minute when the next dose is due, or when the cat is well again.
    pub care_at: u32,
    pub cone_until: u16,
}

pub const GAMES: usize = 6;
pub const TOY_LEVELS: u8 = 24;
const TOY_ROOM: u8 = 6;
const THREE_STAR_COINS: u8 = 5;
/// Scores for one, two and three stars. The maze scores stars; Toy Tidy keeps them per level.
const STAR_GOALS: [[u8; 3]; GAMES] = [
    [6, 12, 20],
    [12, 28, 45],
    [1, 2, 3],
    [0; 3],
    [8, 14, 24],
    [10, 25, 50],
];

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Life {
    /// UTC offset in quarter hours + 100; 0 keeps Mountain time.
    pub offset: u8,
    pub day: u16,
    pub greeted: bool,
    pub box_opened: bool,
    pub knocked: bool,
    pub visited: bool,
    pub bedded: bool,
    pub in_bed: bool,
    pub streak: u8,
    pub report_day: u16,
    /// Morning card: 0 none, 1 good day, 2 fresh start.
    pub card: u8,
    pub pending: u8,
    pub played: u8,
    pub whims_paid: u8,
    pub wishes_today: u8,
    pub wins_today: u8,
    pub coins_today: u16,
    pub finds: u32,
    pub meals: u8,
    /// Room + 1.
    pub shelf_room: u8,
    /// Find + 1 per place.
    pub shelf: [u8; 3],
    /// Place + 1 of the find on the floor.
    pub fallen: u8,
    /// Bit per [`Outfit`] beyond the old wardrobe byte.
    pub clothes: u16,
    pub cats: [CatLife; N],
    /// Best score per game, in the order of the games page.
    pub best: [u8; GAMES],
    /// Last Toy Tidy level that is open, and two bits of stars per level.
    pub toy_open: u8,
    pub toy_stars: [u8; TOY_LEVELS as usize / 4],
}

fn io_bool(io: &mut dyn Io, value: &mut bool) {
    let mut byte = *value as u8;
    io.u8(&mut byte);
    *value = byte != 0;
}

impl Life {
    pub fn io(&mut self, io: &mut dyn Io) {
        io.u8(&mut self.offset);
        io.u16(&mut self.day);
        for flag in [
            &mut self.greeted,
            &mut self.box_opened,
            &mut self.knocked,
            &mut self.visited,
            &mut self.bedded,
            &mut self.in_bed,
        ] {
            io_bool(io, flag);
        }
        io.u8(&mut self.streak);
        io.u16(&mut self.report_day);
        io.u8(&mut self.card);
        io.u8(&mut self.pending);
        io.u8(&mut self.played);
        io.u8(&mut self.whims_paid);
        io.u8(&mut self.wishes_today);
        io.u8(&mut self.wins_today);
        io.u16(&mut self.coins_today);
        io.u32(&mut self.finds);
        io.u8(&mut self.meals);
        io.u8(&mut self.shelf_room);
        io.bytes(&mut self.shelf);
        io.u8(&mut self.fallen);
        io.u16(&mut self.clothes);
        for cat in &mut self.cats {
            io.u16(&mut cat.born);
            io.u16(&mut cat.met);
            io.u8(&mut cat.birthdays);
            io.u8(&mut cat.meet_days);
            io.u16(&mut cat.worn);
            io.u8(&mut cat.wish);
            io.u8(&mut cat.wish_cat);
            for flag in [
                &mut cat.dream,
                &mut cat.swapped,
                &mut cat.gifted,
                &mut cat.favourite_known,
            ] {
                io_bool(io, flag);
            }
            io.u8(&mut cat.wishes_paid);
            io.u8(&mut cat.trick);
            io.u8(&mut cat.illness);
            io.u8(&mut cat.doses);
            io.u32(&mut cat.care_at);
            io.u16(&mut cat.cone_until);
        }
        io.bytes(&mut self.best);
        io.u8(&mut self.toy_open);
        io.bytes(&mut self.toy_stars);
    }

    pub fn has_find(&self, find: u8) -> bool {
        self.finds & (1 << find) != 0
    }
}

pub const HEAD: u16 = 1 << Outfit::Cap as u16
    | 1 << Outfit::Crown as u16
    | 1 << Outfit::Flower as u16
    | 1 << Outfit::PartyHat as u16;
pub const NECK: u16 = 1 << Outfit::Bandana as u16
    | 1 << Outfit::Bow as u16
    | 1 << Outfit::Scarf as u16
    | 1 << Outfit::Bell as u16;
pub const BODY: u16 =
    1 << Outfit::Vest as u16 | 1 << Outfit::Raincoat as u16 | 1 << Outfit::Sweater as u16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoxPrize {
    Coins(u8),
    Meal,
    Find(u8),
    Duplicate(u8),
    Cat(u8),
    Butterfly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gift {
    Ignored,
    Played,
    Revealed,
    Favourite,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Party {
    Birthday(u8),
    MeetDay(u8),
}

/// Year, month and day of month for days since 1970.
pub fn civil(day: u32) -> (u32, u32, u32) {
    let z = day + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        yoe + era * 400 + (month <= 2) as u32,
        month,
        doy - (153 * mp + 2) / 5 + 1,
    )
}

/// Whole years between two calendar days.
fn years(from: u16, to: u16) -> u8 {
    if from == 0 || to <= from {
        return 0;
    }
    let ((y0, m0, d0), (y1, m1, d1)) = (civil(from as u32), civil(to as u32));
    (y1 - y0 - ((m1, d1) < (m0, d0)) as u32) as u8
}

/// Birthdays so far: one month, half a year, then every year.
fn birthdays(born: u16, today: u16) -> u8 {
    if born == 0 || today <= born {
        return 0;
    }
    match years(born, today) {
        0 => {
            let age = today - born;
            (age >= 30) as u8 + (age >= 182) as u8
        }
        years => 2 + years,
    }
}

impl Pet {
    pub fn life(&self) -> &Life {
        &self.house.life
    }

    pub fn cat_life(&self, cat: u8) -> &CatLife {
        &self.house.life.cats[cat as usize]
    }

    /// Fills in what a save from before these fields could not hold.
    pub(crate) fn begin_life(&mut self) {
        for i in 0..self.count() as usize {
            let outfit = self.house.outfits[i];
            if self.house.life.cats[i].worn == 0 && outfit != Outfit::None {
                self.house.life.cats[i].worn = 1 << outfit as u16;
            }
        }
        tz::set_offset(self.house.life.offset);
        self.update_day();
    }

    pub fn set_offset_minutes(&mut self, minutes: i32) {
        if !(-14 * 60..=14 * 60).contains(&minutes) {
            return;
        }
        let offset = (minutes.div_euclid(15) + 100) as u8;
        if offset != self.house.life.offset {
            self.house.life.offset = offset;
            tz::set_offset(offset);
            self.changed();
        }
    }

    // ---- days ----------------------------------------------------------

    /// Calendar day in local time that started at 5:00.
    fn day_now(&self) -> u32 {
        let stamp = time();
        if stamp >= CLOCK_SET {
            return ((tz::local_seconds(stamp) / 60).saturating_sub(DAY_START_MIN as u64) / 1440)
                as u32;
        }
        self.shelter_day()
    }

    /// Resets the daily limits when a new day has started.
    pub fn update_day(&mut self) {
        let day = self.day_now() as u16;
        let last = self.house.life.day;
        // A day back is a time zone change, not a new day; further back is a corrected clock.
        if day != last && (day > last || day + 1 < last) {
            let life = &mut self.house.life;
            life.day = day;
            life.greeted = false;
            life.box_opened = false;
            life.knocked = false;
            life.visited = false;
            life.bedded = false;
            life.played = 0;
            life.whims_paid = 0;
            life.wishes_today = 0;
            life.wins_today = 0;
            life.coins_today = 0;
            life.fallen = 0;
            for cat in &mut life.cats {
                cat.wish = 0;
                cat.wishes_paid = 0;
                cat.swapped = false;
                cat.gifted = false;
            }
            self.changed();
        }
        if time() < CLOCK_SET {
            return;
        }
        let day = self.house.life.day;
        for i in 0..self.count() as usize {
            if self.house.life.cats[i].born == 0 {
                let age = (self.house.cats[i].age_minutes / 1440).min(day as u32 - 1) as u16;
                // Shelter adults arrive two weeks old, so their meeting day is later than their birth.
                let together = if self.house.mothers[i] == 0 && self.house.life.cats[i].met != 0 {
                    self.house.life.cats[i].met
                } else {
                    day - age
                };
                let cat = &mut self.house.life.cats[i];
                cat.born = day - age;
                cat.met = together;
                self.changed();
            }
        }
    }

    /// A cat that just joined; its birth day follows from its age at the next clock check.
    pub(crate) fn meet_cat(&mut self, cat: usize) {
        self.house.life.cats[cat] = CatLife {
            met: if time() >= CLOCK_SET {
                self.house.life.day
            } else {
                0
            },
            ..CatLife::default()
        };
        self.update_day();
    }

    pub fn age_days(&self, cat: u8) -> u32 {
        let born = self.cat_life(cat).born;
        if born != 0 && time() >= CLOCK_SET {
            return self.house.life.day.saturating_sub(born) as u32;
        }
        self.age_of(cat) / 1440
    }

    /// Setup's night hours, whether or not dimming is on.
    pub fn night_time(&self) -> bool {
        let now = time();
        let [start, end] = self.night.map(|half| half as i32 * 30);
        if now < CLOCK_SET || start == end {
            return false;
        }
        let local = tz::local(now);
        let minute = (local.hour * 60 + local.minute) as i32;
        (minute - start).rem_euclid(1440) < (end - start).rem_euclid(1440)
    }

    /// The part of the night before the board's day starts at 5:00.
    pub fn evening(&self, early: i32) -> bool {
        let now = time();
        let [start, end] = self.night.map(|half| half as i32 * 30);
        if now < CLOCK_SET || start == end {
            return false;
        }
        let local = tz::local(now);
        let since = ((local.hour * 60 + local.minute) as i32 - start + early).rem_euclid(1440);
        let length = (end - start).rem_euclid(1440);
        let to_day_start = (DAY_START_MIN as i32 - start).rem_euclid(1440);
        since
            < early
                + if to_day_start == 0 {
                    length
                } else {
                    length.min(to_day_start)
                }
    }

    /// Sleep turns into Bed one hour before the night hours.
    pub fn bed_time(&self) -> bool {
        self.evening(60) && !self.house.life.in_bed
    }

    pub fn go_to_bed(&mut self) {
        for i in 0..self.count() as usize {
            self.house.cats[i].sleeping = crate::pet::TUCKED_IN;
        }
        self.house.life.in_bed = true;
        self.house.life.bedded = true;
        for cat in &mut self.house.life.cats {
            cat.wish = 0;
        }
        self.changed();
    }

    pub fn wake_all(&mut self) {
        for i in 0..self.count() as usize {
            self.house.cats[i].sleeping = 0;
        }
        self.house.life.in_bed = false;
        self.changed();
    }

    /// First touch of the day: true when the greeting should play.
    pub fn greet(&mut self) -> bool {
        if self.house.life.greeted || self.needs_profile() || self.evening(0) {
            return false;
        }
        self.wake_all();
        self.house.life.greeted = true;
        true
    }

    // ---- coins and streak ----------------------------------------------

    pub(crate) fn earn(&mut self, coins: u16) {
        self.house.coins = (self.house.coins + coins).min(9999);
        self.house.life.coins_today = self.house.life.coins_today.saturating_add(coins);
        self.changed();
    }

    pub fn streak_coins(streak: u8) -> u8 {
        match streak {
            0 => 0,
            n => STREAK_COINS[(n as usize).min(STREAK_COINS.len()) - 1],
        }
    }

    /// One finished phone day. Repeats, older days and days still to come are ignored.
    pub fn report_day(&mut self, day: u16, ok: bool) {
        let life = &mut self.house.life;
        if day <= life.report_day || time() >= CLOCK_SET && day > life.day + 1 {
            return;
        }
        life.report_day = day;
        if ok {
            life.streak = life.streak.saturating_add(1);
            life.pending = life.pending.saturating_add(Self::streak_coins(life.streak));
            life.card = 1;
        } else {
            life.streak = life
                .streak
                .min(STREAK_COINS.len() as u8)
                .saturating_sub(BAD_DAY_DROP);
            life.card = 2;
        }
        self.changed();
    }

    pub fn collect(&mut self) {
        let coins = core::mem::take(&mut self.house.life.pending);
        self.house.life.card = 0;
        self.earn(coins as u16);
    }

    /// Stars a score earns; games without goals have none.
    pub fn stars(game: u8, score: u8) -> u8 {
        STAR_GOALS[game as usize]
            .iter()
            .filter(|&&goal| goal != 0 && score >= goal)
            .count() as u8
    }

    pub fn next_star(game: u8, score: u8) -> Option<u8> {
        STAR_GOALS[game as usize]
            .into_iter()
            .find(|&goal| score < goal)
    }

    /// Keeps a best score. Returns whether it is new, and the coins for reaching three stars the first time.
    pub fn record_score(&mut self, game: u8, score: u8) -> (bool, u8) {
        let best = self.house.life.best[game as usize];
        if score <= best {
            return (false, 0);
        }
        self.house.life.best[game as usize] = score;
        let coins = if Self::stars(game, score) == 3 && Self::stars(game, best) < 3 {
            THREE_STAR_COINS
        } else {
            0
        };
        self.earn(coins as u16);
        (true, coins)
    }

    pub fn toy_stars(&self, level: u8) -> u8 {
        self.house.life.toy_stars[level as usize / 4] >> (level % 4 * 2) & 3
    }

    pub fn toys_done(&self) -> usize {
        (0..TOY_LEVELS)
            .filter(|&level| self.toy_stars(level) != 0)
            .count()
    }

    /// Opens a Toy Tidy level, also one the player skipped to.
    pub fn open_toy_level(&mut self, level: u8) {
        let open = self.house.life.toy_open.max(level).min(TOY_LEVELS - 1);
        if open != self.house.life.toy_open {
            self.house.life.toy_open = open;
            self.changed();
        }
    }

    /// Pays a finished level: 4 coins the first time, then 1, and 5 more when a whole room has three stars.
    pub fn finish_toy_level(&mut self, level: u8, stars: u8) -> u8 {
        let before = self.toy_stars(level);
        let mut coins = if before == 0 { 4 } else { 1 };
        if stars > before {
            let shift = level % 4 * 2;
            let packed = &mut self.house.life.toy_stars[level as usize / 4];
            *packed = *packed & !(3 << shift) | stars << shift;
            let room = level / TOY_ROOM * TOY_ROOM;
            if (room..room + TOY_ROOM).all(|level| self.toy_stars(level) == 3) {
                coins += THREE_STAR_COINS;
            }
        }
        self.open_toy_level(level + 1);
        self.reward_game(coins);
        coins
    }

    /// Pays the first play of each game today.
    pub fn first_play(&mut self, game: u8) -> bool {
        let bit = 1 << game;
        if self.house.life.played & bit != 0 {
            return false;
        }
        self.house.life.played |= bit;
        self.earn(FIRST_PLAY_COINS);
        true
    }

    // ---- whims and wishes ----------------------------------------------

    pub fn grant_whim(&mut self, cat: u8) -> u16 {
        self.fulfill_wish(cat);
        if self.house.life.whims_paid >= WHIM_LIMIT {
            return 0;
        }
        self.house.life.whims_paid += 1;
        self.earn(WHIM_COINS);
        WHIM_COINS
    }

    pub fn wish_open(&self, cat: u8) -> bool {
        self.cat_life(cat).wishes_paid < WISH_LIMIT
    }

    pub fn make_wish(&mut self, cat: u8, wish: u8, target: u8, dream: bool) {
        let life = &mut self.house.life.cats[cat as usize];
        life.wish = wish;
        life.wish_cat = target;
        life.dream = dream;
        self.changed();
    }

    pub fn swap_wish(&mut self, cat: u8) {
        let life = &mut self.house.life.cats[cat as usize];
        life.wish = 0;
        life.swapped = true;
        self.changed();
    }

    pub fn grant_wish(&mut self, cat: u8) -> u16 {
        self.fulfill_wish(cat);
        let life = &mut self.house.life.cats[cat as usize];
        life.wish = 0;
        if life.dream {
            return 0;
        }
        life.wishes_paid += 1;
        self.house.life.wishes_today = self.house.life.wishes_today.saturating_add(1);
        self.earn(WISH_COINS);
        WISH_COINS
    }

    // ---- box and finds -------------------------------------------------

    pub fn box_ready(&self) -> bool {
        !self.house.life.box_opened && !self.needs_profile()
    }

    /// `roll` is 0..100.
    pub fn open_box(&mut self, roll: i32) -> BoxPrize {
        self.house.life.box_opened = true;
        let prize = match roll {
            0..34 => BoxPrize::Coins(3 + random(4) as u8),
            34..50 => BoxPrize::Meal,
            50..85 => self.draw_find(0, RARE_FIRST),
            85..95 if self.count() > 1 => {
                let mut other = random(self.count() as i32 - 1) as u8;
                other += (other >= self.selected()) as u8;
                BoxPrize::Cat(other)
            }
            85..95 => BoxPrize::Butterfly,
            _ => self.draw_find(RARE_FIRST, FIND_COUNT),
        };
        match prize {
            BoxPrize::Coins(coins) => self.earn(coins as u16),
            BoxPrize::Duplicate(_) => self.earn(DUPLICATE_COINS),
            BoxPrize::Meal => self.house.life.meals = self.house.life.meals.saturating_add(1),
            BoxPrize::Find(find) => self.house.life.finds |= 1 << find,
            BoxPrize::Cat(_) | BoxPrize::Butterfly => self.toy_play(),
        }
        self.changed();
        prize
    }

    /// Something new from the group, or a duplicate once the group is complete.
    fn draw_find(&self, first: u8, end: u8) -> BoxPrize {
        let missing = (first..end).filter(|&i| !self.life().has_find(i));
        let count = missing.clone().count() as i32;
        if count == 0 {
            return BoxPrize::Duplicate(first + random((end - first) as i32) as u8);
        }
        BoxPrize::Find(missing.clone().nth(random(count) as usize).unwrap())
    }

    pub fn favourite(&self, cat: u8) -> u8 {
        (self.cat_id(cat).wrapping_mul(2_654_435_761) >> 29) as u8
    }

    pub fn give_toy(&mut self, toy: u8) -> Gift {
        let cat = self.selected();
        let favourite = toy == self.favourite(cat);
        if !favourite && random(5) == 0 {
            return Gift::Ignored;
        }
        self.toy_gift_play(if favourite { 2 } else { 1 });
        let life = &mut self.house.life.cats[cat as usize];
        let first_today = !core::mem::replace(&mut life.gifted, true);
        let gift = if !favourite {
            Gift::Played
        } else if core::mem::replace(&mut life.favourite_known, true) {
            Gift::Favourite
        } else {
            Gift::Revealed
        };
        if first_today {
            self.cheer(1);
        }
        self.changed();
        gift
    }

    // ---- shelf ---------------------------------------------------------

    pub fn shelf_in(&self, room: u8) -> bool {
        self.life().shelf_room == room + 1
    }

    pub fn shelf_find(&self, place: usize) -> Option<u8> {
        self.life().shelf[place].checked_sub(1)
    }

    pub fn shelf_shows(&self, room: u8, find: u8) -> bool {
        self.shelf_in(room)
            && (0..3).any(|place| {
                self.shelf_find(place) == Some(find) && self.life().fallen != place as u8 + 1
            })
    }

    /// Buys the shelf, or moves it to another room.
    pub fn hang_shelf(&mut self, room: u8) -> bool {
        let previous = self.house;
        if self.life().shelf_room == 0 {
            if self.coins() < SHELF_PRICE {
                return false;
            }
            self.spend_coins(SHELF_PRICE);
        }
        self.house.life.shelf_room = room + 1;
        self.commit(previous)
    }

    /// Puts a find in a place; the same find twice takes it off.
    pub fn arrange_shelf(&mut self, place: usize, find: u8) {
        let life = &mut self.house.life;
        if !life.has_find(find) {
            return;
        }
        let same = life.shelf[place] == find + 1;
        for slot in &mut life.shelf {
            if *slot == find + 1 {
                *slot = 0;
            }
        }
        if !same {
            life.shelf[place] = find + 1;
        }
        life.fallen = 0;
        self.changed();
    }

    /// The cat pushes something off, at most once a day.
    pub fn knock(&mut self) -> bool {
        let life = &self.house.life;
        let filled = (0..3).filter(|&place| life.shelf[place] != 0);
        let count = filled.clone().count() as i32;
        if life.knocked || count == 0 {
            return false;
        }
        let place = filled.clone().nth(random(count) as usize).unwrap() as u8;
        self.house.life.fallen = place + 1;
        self.house.life.knocked = true;
        self.changed();
        true
    }

    pub fn put_back(&mut self) {
        if self.house.life.fallen != 0 {
            self.house.life.fallen = 0;
            self.cheer(1);
        }
    }

    /// Something from outside on the shelf brings one visitor a day.
    pub fn visitor(&mut self) -> Option<u8> {
        if self.house.life.visited {
            return None;
        }
        let find = (0..3)
            .filter_map(|place| self.shelf_find(place))
            .find(|find| OUTSIDE.contains(find))?;
        self.house.life.visited = true;
        self.changed();
        Some(find)
    }

    // ---- clothes -------------------------------------------------------

    pub fn worn(&self, cat: u8) -> u16 {
        self.cat_life(cat).worn
    }

    pub fn wears(&self, cat: u8, item: Outfit) -> bool {
        self.worn(cat) & (1 << item as u16) != 0
    }

    /// Wears one item, replacing whatever is in the same place, or takes it off again.
    pub fn toggle_outfit(&mut self, item: Outfit) -> bool {
        let previous = self.house;
        if !self.owns_outfit(item) {
            let price = Self::outfit_price(item) as u16;
            if item == Outfit::Crown || self.coins() < price {
                return false;
            }
            self.spend_coins(price);
            self.gain_outfit(item);
        }
        let bit = 1u16 << item as u16;
        let place = [HEAD, NECK, BODY]
            .into_iter()
            .find(|place| place & bit != 0)
            .unwrap_or(0);
        let cat = self.selected() as usize;
        let worn = self.house.life.cats[cat].worn;
        let worn = if worn & bit != 0 {
            worn & !bit
        } else {
            worn & !place | bit
        };
        self.house.life.cats[cat].worn = worn;
        // Older firmware shows one of its own six items.
        self.house.outfits[cat] = (1..=Outfit::Cap as u8)
            .rev()
            .map(Outfit::from)
            .find(|&o| worn & (1 << o as u16) != 0)
            .unwrap_or(Outfit::None);
        self.commit(previous)
    }

    fn gain_outfit(&mut self, item: Outfit) {
        if item as u8 <= Outfit::Cap as u8 {
            self.house.wardrobe |= 1 << item as u8;
        } else {
            self.house.life.clothes |= 1 << item as u16;
        }
    }

    // ---- parties and tricks --------------------------------------------

    pub fn party_due(&self, cat: u8) -> Option<Party> {
        let life = self.cat_life(cat);
        let today = self.house.life.day;
        let age = birthdays(life.born, today);
        if age > life.birthdays {
            return Some(Party::Birthday(age));
        }
        let met = years(life.met, today);
        (life.met != life.born && met > life.meet_days).then_some(Party::MeetDay(met))
    }

    /// Marks the party as held. True when its present was the party hat, otherwise coins.
    pub fn celebrate(&mut self, party: Party) -> bool {
        let cat = self.selected();
        let life = &mut self.house.life.cats[cat as usize];
        match party {
            Party::Birthday(n) => life.birthdays = n,
            Party::MeetDay(n) => life.meet_days = n,
        }
        let hat = !self.owns_outfit(Outfit::PartyHat);
        if hat {
            self.gain_outfit(Outfit::PartyHat);
        } else {
            self.earn(PARTY_COINS);
        }
        self.cheer(5);
        hat
    }

    /// Thirty days of time together, counted while the board is on.
    pub fn can_learn(&self, cat: u8) -> bool {
        self.cat_life(cat).trick == 0 && self.days_together(cat) >= TRICK_DAYS
    }

    /// Powered days since the cat came home; shelter adults arrive with some age already.
    pub fn days_together(&self, cat: u8) -> u32 {
        let life = self.cat_life(cat);
        (self.age_of(cat) / 1440).saturating_sub(life.met.saturating_sub(life.born) as u32)
    }

    pub fn learn(&mut self, cat: u8, trick: u8) {
        self.house.life.cats[cat as usize].trick = trick;
        self.cheer(3);
    }

    // ---- sick days -----------------------------------------------------

    pub fn illness(&self, cat: u8) -> u8 {
        if self.sick(cat) {
            self.cat_life(cat).illness.max(COLD)
        } else {
            0
        }
    }

    pub fn in_treatment(&self, cat: u8) -> bool {
        self.sick(cat) && self.cat_life(cat).care_at != 0
    }

    pub fn dose_due(&self, cat: u8) -> bool {
        self.in_treatment(cat)
            && self.cat_life(cat).doses == 1
            && self.house.care_minute >= self.cat_life(cat).care_at
    }

    /// Percent recovered and powered minutes until the next step.
    pub fn recovery(&self, cat: u8) -> (u32, u32) {
        let life = self.cat_life(cat);
        let left = life.care_at.saturating_sub(self.house.care_minute);
        let percent = match life.doses {
            0 => 100 - left * 100 / REST_ONLY_MIN,
            doses => (doses as u32 * DOSE_GAP_MIN - left) * 50 / DOSE_GAP_MIN,
        };
        (percent, left)
    }

    pub fn wears_cone(&self, cat: u8) -> bool {
        self.cat_life(cat).cone_until > self.house.life.day
    }

    /// Two to three weeks away; neglect brings it closer in update_illness.
    pub(crate) fn illness_after(&self) -> u32 {
        self.house.care_minute + 14 * 1440 + random(7 * 1440) as u32
    }

    fn get_well(&mut self, cat: usize) {
        let next = self.illness_after();
        self.house.sick_since[cat] = 0;
        self.house.next_illness[cat] = next;
        let life = &mut self.house.life.cats[cat];
        life.illness = 0;
        life.doses = 0;
        life.care_at = 0;
    }

    /// Pays for both doses and gives the first.
    pub fn give_medicine(&mut self) -> bool {
        let cat = self.selected();
        if !self.sick(cat)
            || self.in_treatment(cat)
            || self.needs_vet(cat)
            || self.coins() < MEDICINE_PRICE
        {
            return false;
        }
        let previous = self.house;
        self.spend_coins(MEDICINE_PRICE);
        let due = self.house.care_minute + DOSE_GAP_MIN;
        let life = &mut self.house.life.cats[cat as usize];
        life.doses = 1;
        life.care_at = due;
        self.commit(previous)
    }

    pub fn second_dose(&mut self) -> bool {
        let cat = self.selected();
        if !self.dose_due(cat) {
            return false;
        }
        let previous = self.house;
        let well = self.house.care_minute + DOSE_GAP_MIN;
        let life = &mut self.house.life.cats[cat as usize];
        life.doses = 2;
        life.care_at = well;
        self.commit(previous)
    }

    pub fn rest_only(&mut self) -> bool {
        let cat = self.selected();
        if !self.sick(cat) || self.in_treatment(cat) || self.needs_vet(cat) {
            return false;
        }
        let previous = self.house;
        self.house.life.cats[cat as usize].care_at = self.house.care_minute + REST_ONLY_MIN;
        self.commit(previous)
    }

    /// Only a sore paw left too long needs this. The cone stays on until the next day.
    pub fn visit_vet(&mut self) -> bool {
        let cat = self.selected();
        if !self.needs_vet(cat) || self.coins() < VET_PRICE {
            return false;
        }
        let previous = self.house;
        self.spend_coins(VET_PRICE);
        self.get_well(cat as usize);
        self.house.life.cats[cat as usize].cone_until = self.house.life.day + 1;
        self.add_health(cat, 450);
        self.commit(previous)
    }

    /// Once per simulated minute.
    pub(crate) fn update_illness(&mut self) {
        let now = self.house.care_minute;
        for cat in 0..self.count() {
            let c = cat as usize;
            if self.sick(cat) {
                if self.house.life.cats[c].illness == 0 {
                    self.house.life.cats[c].illness = 1 + random(3) as u8;
                }
                let life = self.house.life.cats[c];
                if life.care_at != 0 && life.doses != 1 && now >= life.care_at {
                    self.get_well(c);
                    self.add_health(cat, 250);
                    self.changed();
                }
                continue;
            }
            let stats = self.stats_of(cat);
            let neglected = stats.food < 250 || stats.fun < 200 || self.affection_of(cat) < 25;
            if self.house.next_illness[c] == 0 {
                continue;
            }
            if neglected {
                self.house.next_illness[c] = self.house.next_illness[c].saturating_sub(2).max(1);
            }
            if now >= self.house.next_illness[c] {
                if (0..self.count()).any(|other| self.sick(other)) {
                    self.house.next_illness[c] = now + 1440; // one sick cat at a time
                } else {
                    self.house.sick_since[c] = now;
                    self.house.life.cats[c].illness = 1 + random(3) as u8;
                    self.changed();
                }
            }
        }
    }
}

/// Follows a cat leaving: `old` gives each remaining cat's previous index.
pub(crate) fn rehome(
    house: &mut Household,
    previous: &Household,
    gone: u8,
    old: impl Fn(u8) -> u8,
) {
    for i in 0..MAX_CATS {
        house.life.cats[i as usize] = if i < house.count {
            previous.life.cats[old(i) as usize]
        } else {
            CatLife::default()
        };
        // Wishes that name another cat may now point at the wrong one.
        house.life.cats[i as usize].wish = 0;
    }
    let room = previous.life.shelf_room;
    house.life.shelf_room = if room == gone + 1 {
        1
    } else {
        room - (room > gone + 1) as u8
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys;

    /// Wednesday 2026-12-23 at `hour`:`minute` in Mountain time (UTC-7), `days` later.
    fn at(days: i64, hour: i64, minute: i64) {
        sys::set_clock(1_797_984_000 + 7 * 3600 + ((days * 24 + hour) * 60 + minute) * 60);
    }

    fn pet() -> Pet {
        tz::set_offset(0);
        at(0, 12, 0);
        let mut pet = Pet::new();
        pet.begin(None);
        pet.house.profile_ready = true;
        pet.night = [44, 14];
        pet
    }

    #[test]
    fn streak_rises_quickly_then_tapers_and_drops_five_on_a_bad_day() {
        let coins: Vec<u8> = (0..=20).map(Pet::streak_coins).collect();
        assert_eq!(coins[..15], [0, 2, 4, 5, 6, 7, 7, 8, 8, 8, 9, 9, 9, 9, 10]);
        assert!(coins[14..].iter().all(|&c| c == 10));

        let mut pet = pet();
        let today = pet.life().day;
        let before = pet.coins();
        for n in 1..=7 {
            pet.report_day(today - 10 + n, true);
        }
        assert_eq!((pet.life().streak, pet.life().card), (7, 1));
        pet.collect();
        assert_eq!(pet.coins() - before, 2 + 4 + 5 + 6 + 7 + 7 + 8);
        assert_eq!((pet.life().pending, pet.life().card), (0, 0));

        pet.report_day(today - 2, false);
        assert_eq!(
            (pet.life().streak, pet.life().pending, pet.life().card),
            (2, 0, 2)
        );
        pet.report_day(today - 2, true); // same day again
        pet.report_day(today - 5, true); // older day
        pet.report_day(today + 2, true); // not over yet
        assert_eq!((pet.life().streak, pet.life().pending), (2, 0));
        pet.report_day(today - 1, false);
        assert_eq!(pet.life().streak, 0);
    }

    #[test]
    fn toy_levels_open_in_order_and_pay_once() {
        let mut pet = pet();
        assert_eq!((pet.finish_toy_level(0, 2), pet.life().toy_open), (4, 1));
        assert_eq!((pet.finish_toy_level(0, 1), pet.toy_stars(0)), (1, 2));
        for level in 1..5 {
            assert_eq!(pet.finish_toy_level(level, 3), 4);
        }
        assert_eq!(pet.finish_toy_level(5, 3), 4);
        assert_eq!(pet.finish_toy_level(0, 3), 6);
        assert_eq!(pet.finish_toy_level(0, 3), 1);
        assert_eq!((pet.toys_done(), pet.life().toy_open), (6, 6));
        pet.finish_toy_level(TOY_LEVELS - 1, 3);
        assert_eq!(
            (pet.toy_stars(TOY_LEVELS - 1), pet.life().toy_open),
            (3, TOY_LEVELS - 1)
        );
    }

    #[test]
    fn best_scores_pay_three_stars_once() {
        let mut pet = pet();
        let coins = pet.coins();
        assert_eq!(pet.record_score(0, 12), (true, 0));
        assert_eq!(pet.record_score(0, 12), (false, 0));
        assert_eq!((Pet::stars(0, 12), Pet::next_star(0, 12)), (2, Some(20)));
        assert_eq!(pet.record_score(0, 20), (true, THREE_STAR_COINS));
        assert_eq!(pet.record_score(0, 25), (true, 0));
        assert_eq!(pet.coins(), coins + THREE_STAR_COINS as u16);
    }

    #[test]
    fn day_starts_at_five_and_resets_limits_once() {
        let mut pet = pet();
        let day = pet.life().day;
        assert_eq!(civil(day as u32), (2026, 12, 23));
        assert!(pet.first_play(2) && !pet.first_play(2));
        for _ in 0..WHIM_LIMIT {
            assert_eq!(pet.grant_whim(0), 1);
        }
        assert_eq!(pet.grant_whim(0), 0);
        for _ in 0..WISH_LIMIT {
            assert!(pet.wish_open(0));
            pet.make_wish(0, 1, 0, false);
            assert_eq!(pet.grant_wish(0), 3);
        }
        assert!(!pet.wish_open(0));
        pet.open_box(0);
        assert!(!pet.box_ready());

        at(1, 4, 59);
        pet.update_day();
        assert_eq!(pet.life().day, day);
        assert!(!pet.box_ready());
        at(1, 5, 0);
        pet.update_day();
        assert_eq!(pet.life().day, day + 1);
        assert!(pet.box_ready() && pet.wish_open(0) && pet.first_play(2));

        // The phone's clock moving west puts 5:00 back in the same day: no second box.
        pet.open_box(0);
        pet.set_offset_minutes(-8 * 60);
        pet.update_day();
        assert!(!pet.box_ready());
        tz::set_offset(0);
    }

    #[test]
    fn day_start_follows_daylight_saving_without_a_phone() {
        tz::set_offset(0);
        let mut pet = pet();
        // 2027-03-14, when clocks go forward: 10:59 and 11:00 UTC are 4:59 and 5:00 MDT.
        sys::set_clock(1_805_021_940);
        pet.update_day();
        let day = pet.life().day;
        assert_eq!(civil(day as u32), (2027, 3, 13));
        sys::set_clock(1_805_022_000);
        pet.update_day();
        assert_eq!(pet.life().day, day + 1);
    }

    #[test]
    fn dream_wishes_pay_nothing_and_use_no_paid_wish() {
        let mut pet = pet();
        let coins = pet.coins();
        pet.make_wish(0, 1, 0, true);
        assert_eq!(pet.grant_wish(0), 0);
        assert_eq!((pet.coins(), pet.cat_life(0).wishes_paid), (coins, 0));
    }

    #[test]
    fn bed_comes_an_hour_before_night_even_past_midnight() {
        let mut pet = pet();
        let mut check = |night, hour, minute, bed: bool| {
            pet.night = night;
            at(0, hour, minute);
            assert_eq!(pet.bed_time(), bed, "{night:?} {hour}:{minute}");
        };
        check([44, 14], 20, 59, false);
        check([44, 14], 21, 0, true);
        check([44, 14], 23, 30, true);
        check([44, 14], 4, 59, true);
        check([44, 14], 5, 0, false);
        check([1, 14], 23, 29, false); // night from 0:30
        check([1, 14], 23, 30, true);
        check([1, 14], 0, 10, true);
        check([1, 14], 12, 0, false);

        at(0, 12, 0);
        assert!(pet.greet() && !pet.greet());
        at(0, 21, 30);
        pet.night = [44, 14];
        pet.go_to_bed();
        assert!(!pet.bed_time() && pet.life().in_bed && !pet.greet());
        at(1, 6, 0);
        pet.update_day();
        assert!(pet.greet() && !pet.life().in_bed && !pet.greet());
    }

    #[test]
    fn box_repeats_nothing_until_a_group_is_complete() {
        let mut pet = pet();
        for n in 1..=RARE_FIRST as u32 {
            assert!(matches!(pet.open_box(60), BoxPrize::Find(find) if find < RARE_FIRST));
            assert_eq!(pet.life().finds.count_ones(), n);
        }
        let coins = pet.coins();
        assert!(matches!(pet.open_box(60), BoxPrize::Duplicate(find) if find < RARE_FIRST));
        assert_eq!(pet.coins(), coins + DUPLICATE_COINS);
        for _ in RARE_FIRST..FIND_COUNT {
            assert!(matches!(pet.open_box(99), BoxPrize::Find(find) if find >= RARE_FIRST));
        }
        assert!(matches!(pet.open_box(99), BoxPrize::Duplicate(_)));
        assert!(pet.owns_outfit(Outfit::Crown));
        assert_eq!(pet.open_box(90), BoxPrize::Butterfly);
    }

    #[test]
    fn favourite_toy_is_never_ignored_and_is_revealed_once() {
        let mut pet = pet();
        let toy = pet.favourite(0);
        assert_eq!(pet.give_toy(toy), Gift::Revealed);
        for _ in 0..50 {
            assert_eq!(pet.give_toy(toy), Gift::Favourite);
        }
        assert!((0..100).any(|_| pet.give_toy((toy + 1) % TOY_COUNT) == Gift::Ignored));
    }

    #[test]
    fn clothes_stack_by_place_and_undressing_sticks() {
        let mut pet = pet();
        pet.house.coins = 500;
        for item in [Outfit::Sweater, Outfit::Scarf, Outfit::Cap] {
            assert!(pet.toggle_outfit(item));
        }
        assert_eq!(pet.worn(0).count_ones(), 3);
        assert_eq!(pet.house.outfits[0], Outfit::Cap);
        assert!(pet.toggle_outfit(Outfit::Flower)); // same place as the cap
        assert!(!pet.wears(0, Outfit::Cap) && pet.wears(0, Outfit::Flower));
        assert_eq!(pet.house.outfits[0], Outfit::Scarf);
        let coins = pet.coins();
        for item in [Outfit::Sweater, Outfit::Scarf, Outfit::Flower] {
            assert!(pet.toggle_outfit(item));
        }
        assert_eq!(
            (pet.worn(0), pet.house.outfits[0], pet.coins()),
            (0, Outfit::None, coins)
        );
        let house = pet.house;
        let mut again = Pet::new();
        again.begin(Some(house));
        assert_eq!(again.worn(0), 0);
        assert!(
            !again.toggle_outfit(Outfit::Crown),
            "the crown is only found"
        );

        // Saved before clothes could stack.
        let mut old = house;
        old.outfits[0] = Outfit::Bell;
        old.life = Life::default();
        let mut again = Pet::new();
        again.begin(Some(old));
        assert_eq!(again.worn(0), 1 << Outfit::Bell as u16);
    }

    #[test]
    fn birthdays_wait_until_held() {
        let mut pet = pet();
        let day = pet.life().day;
        for (age, party) in [
            (29, None),
            (30, Some(1)),
            (181, Some(1)),
            (182, Some(2)),
            (364, Some(2)),
            (365, Some(3)),
            (731, Some(4)),
        ] {
            let cat = &mut pet.house.life.cats[0];
            (cat.born, cat.met) = (day - age, day - age);
            assert_eq!(pet.party_due(0), party.map(Party::Birthday), "age {age}");
        }
        assert!(pet.celebrate(Party::Birthday(4)) && pet.owns_outfit(Outfit::PartyHat));
        assert_eq!(pet.party_due(0), None);
        // Adopted later than born: both dates count.
        pet.house.life.cats[0].met = day - 370;
        assert_eq!(pet.party_due(0), Some(Party::MeetDay(1)));
        assert!(!pet.celebrate(Party::MeetDay(1)));
        assert_eq!(pet.party_due(0), None);
    }

    #[test]
    fn tricks_need_time_together() {
        let mut pet = pet();
        let day = pet.life().day;
        pet.house.life.cats[0].born = day - 200;
        pet.house.life.cats[0].met = day - 186;
        pet.house.cats[0].age_minutes = 43 * 1440;
        assert!(!pet.can_learn(0));
        pet.house.cats[0].age_minutes = 44 * 1440;
        assert!(pet.can_learn(0));
        pet.learn(0, 1);
        assert!(!pet.can_learn(0));
    }

    fn pass(pet: &mut Pet, minutes: u32) {
        pet.house.care_minute += minutes;
        pet.update_illness();
    }

    #[test]
    fn medicine_takes_two_doses_and_rest_takes_four_days() {
        let mut pet = pet();
        pet.house.coins = 100;
        pet.house.care_minute = 5000;
        pet.house.next_illness[0] = 5000;
        pass(&mut pet, 0);
        assert!(pet.sick(0) && (COLD..=PAW).contains(&pet.illness(0)));
        assert!(pet.give_medicine() && !pet.give_medicine() && !pet.second_dose());
        pass(&mut pet, DOSE_GAP_MIN);
        assert!(pet.dose_due(0) && pet.second_dose());
        assert_eq!(pet.recovery(0), (50, DOSE_GAP_MIN));
        pass(&mut pet, DOSE_GAP_MIN - 1);
        assert!(pet.sick(0));
        pass(&mut pet, 1);
        assert!(!pet.sick(0));
        assert_eq!(pet.coins(), 100 - MEDICINE_PRICE);

        let next = pet.house.next_illness[0];
        assert!((14 * 1440..=21 * 1440).contains(&(next - pet.house.care_minute)));
        let wait = next - pet.house.care_minute;
        pass(&mut pet, wait);
        assert!(pet.sick(0) && pet.rest_only());
        pass(&mut pet, REST_ONLY_MIN - 1);
        assert!(pet.sick(0));
        pass(&mut pet, 1);
        assert!(!pet.sick(0));
    }

    #[test]
    fn rehoming_moves_each_cats_life_and_the_shelf() {
        let mut previous = Household {
            count: 3,
            ..Household::default()
        };
        for (i, cat) in previous.life.cats.iter_mut().enumerate() {
            cat.trick = i as u8 + 1;
            cat.wish = 3;
        }
        previous.life.shelf_room = 3;
        let mut house = previous;
        house.count = 2;
        rehome(&mut house, &previous, 1, |i| i + (i >= 1) as u8);
        assert_eq!(house.life.cats.map(|cat| cat.trick)[..3], [1, 3, 0]);
        assert!(house.life.cats.iter().all(|cat| cat.wish == 0));
        assert_eq!(house.life.shelf_room, 2);
    }

    /// Prints days until a second room and cat are paid for. Run with --nocapture.
    /// Casual: 3 games, 3 whims and 2 wishes a day, 4 of 5 phone days good, 2 meals.
    #[test]
    fn coins_take_about_a_month_casually_and_two_weeks_devoted() {
        let days = |good: i32, games: u8, wins: u32, whims: u32, wishes: u32| {
            let mut pet = pet();
            pet.house.coins = 0;
            for day in 1..200 {
                at(day, 12, 0);
                pet.update_day();
                pet.report_day(pet.life().day - 1, random(100) < good);
                pet.collect();
                pet.open_box(random(100));
                for game in 0..games {
                    pet.first_play(game);
                }
                (0..wins).for_each(|_| pet.earn(3));
                for _ in 0..whims {
                    pet.grant_whim(0);
                }
                for _ in 0..wishes {
                    pet.make_wish(0, 1, 0, false);
                    pet.grant_wish(0);
                }
                let meals = 2 * crate::pet::MEAL_PRICE;
                pet.house.coins = pet.house.coins.saturating_sub(meals);
                if pet.coins() >= 240 + 450 {
                    return day;
                }
            }
            200
        };
        sys::seed(7);
        let average = |run: &dyn Fn() -> i64| (0..40).map(|_| run()).sum::<i64>() as f32 / 40.0;
        let casual = average(&|| days(80, 3, 3, 3, 2));
        let devoted = average(&|| days(95, 6, 6, 5, 4));
        println!("casual {casual:.1} days, devoted {devoted:.1} days");
        assert!(
            (24.0..38.0).contains(&casual) && (9.0..16.0).contains(&devoted),
            "{casual} {devoted}"
        );
    }
}
