//! The household simulation from Arduino pet.cpp: cats, care, money, rooms and families.
//! No drawing here. Saving hands bytes to the caller through [`Pet::take_save`].

use crate::sys::{millis, random, time};
use crate::tz::{self, CLOCK_SET};

pub const TEST_BUILD: bool = cfg!(feature = "test-build");

const K_MAX: i16 = 1000;
// Saved::sleeping values.
const AWAKE: u8 = 0;
const TUCKED_IN: u8 = 1;
const DOZED: u8 = 2;
const WHIM: u8 = 3;

const WEEK_MINUTES: u32 = 7 * 24 * 60;
const VET_AFTER_MINUTES: u32 = 24 * 60;
const STARTER_DECOR: u8 =
    (1 << Decor::Lamp as u8) | (1 << Decor::Picture as u8) | (1 << Decor::PottedPlant as u8);

pub const SIM_MINUTE_MS: u32 = 60_000;
const FOOD_DECAY_AWAKE: i32 = 100;
const FOOD_DECAY_ASLEEP: i32 = 67;
const FUN_DECAY_AWAKE: i32 = 100;
const FUN_DECAY_ASLEEP: i32 = 67;
const ENERGY_DECAY_AWAKE: i32 = 100;
const ENERGY_GAIN_ASLEEP: i32 = 2000;
const ENERGY_GAIN_NAP: i32 = 300;
const NAP_WAKE_ENERGY: i16 = 250;
const ENERGY_GAIN_WHIM: i32 = 100;
const WHIM_NAP_CHANCE: i32 = 180;
const WHIM_WAKE_CHANCE: i32 = 40;
const NIGHT_START_HOUR: u32 = 21;
const NIGHT_END_HOUR: u32 = 7;
const LOVE_DECAY_AWAKE: i32 = 6;
const LOVE_DECAY_ASLEEP: i32 = 4;
const HEALTH_LOSS: i32 = 200;
const HEALTH_GAIN: i32 = 300;
const ILLNESS_HEALTH_LOSS: i32 = 200;
const FEED_FOOD: i32 = 250;
const FEED_ENERGY: i32 = 30;
const PLAY_FUN: i32 = 200;
const PLAY_ENERGY: i32 = 120;
const PLAY_FOOD: i32 = 60;
const TOY_FUN: i32 = 40;
const TOY_ENERGY: i32 = 8;
const PET_COOLDOWN_MS: u32 = 2000;
const SULK_LOVE: u32 = 1;
const SULK_FOOD: u32 = 5;
const SULK_FUN: u32 = 5;
pub const AGE_YOUNG_MIN: u32 = 7 * 24 * 60;
pub const AGE_ADULT_MIN: u32 = 14 * 24 * 60;
const SAVE_INTERVAL_MS: u32 = 5 * 60 * 1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attention {
    None,
    Sick,
    LowHealth,
    Hungry,
    Bored,
    Tired,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Kitten,
    Young,
    Adult,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Happy,
    Ok,
    Sad,
    Sick,
    Sleeping,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reaction {
    None,
    Eat,
    NotHungry,
    Play,
    TooTired,
    Purr,
    Snore,
    FellAsleep,
    WokeUp,
    NoCoins,
    SaveFailed,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct PetStats {
    pub food: i16,
    pub fun: i16,
    pub energy: i16,
    pub health: i16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purchase {
    Laser,
    Perch,
    Adopt,
    Feather,
    Ball,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gender {
    #[default]
    Female,
    Male,
}

macro_rules! byte_enum {
    ($name:ident { $($variant:ident),* $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        #[repr(u8)]
        pub enum $name {
            #[default]
            $($variant),*
        }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),*];
            pub const COUNT: u8 = Self::ALL.len() as u8;
            pub fn from(value: u8) -> Self {
                Self::ALL[(value as usize).min(Self::ALL.len() - 1)]
            }
        }
    };
}

byte_enum!(Coat {
    Ginger,
    Lilac,
    Gray,
    Cream,
    Tuxedo,
    Calico,
    SealPoint,
    Black,
    Snow,
    Chocolate,
    Silver,
    Blue
});
byte_enum!(BodyType {
    Classic,
    Slim,
    Stocky,
    Fluffy
});
byte_enum!(EarType {
    Pointed,
    Tall,
    Round,
    Folded
});
byte_enum!(BellyType {
    Natural,
    Solid,
    Bib,
    Spotted,
    Round
});
byte_enum!(Decor {
    Perch,
    Rug,
    Plant,
    Bed,
    Post,
    Lamp,
    Picture,
    PottedPlant,
    Drawers,
    Fern,
    Succulent,
    Flowers
});
byte_enum!(Outfit {
    None,
    Bandana,
    Bow,
    Scarf,
    Bell,
    Vest,
    Cap
});

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CatFeatures {
    pub body: BodyType,
    pub ears: EarType,
    pub belly: BellyType,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Social {
    None,
    Play,
    Squabble,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TestStat {
    Food,
    Fun,
    Energy,
    Health,
    Love,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TestRelationship {
    Friends,
    Pair,
    Kitten,
}

pub struct ShelterCat {
    pub name: &'static str,
    pub coat: Coat,
    pub gender: Gender,
    pub adult: bool,
}

pub const NAME_CAPACITY: usize = 11;
pub const MEAL_PRICE: u16 = 8;
pub const RENAME_PRICE: u16 = 35;
pub const MAX_CATS: u8 = 8;
const N: usize = MAX_CATS as usize;
pub const ROOM_PRICE: u16 = 240;
pub const MEDICINE_PRICE: u16 = 20;
pub const VET_PRICE: u16 = 55;
pub const SHELTER_COUNT: u8 = 3;
pub const ROOM_COLORS: u8 = 6;
pub const CARE_LEVELS: u8 = 5;
const EXTRA_DECOR: usize = Decor::COUNT as usize - 8;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Saved {
    pub sleeping: u8,
    pub age_minutes: u32,
    pub stats: PetStats,
}

/// Everything saved about the household; field for field the Arduino Household.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Household {
    pub count: u8,
    pub selected: u8,
    pub purchases: u8,
    pub coins: u16,
    pub cats: [Saved; N],
    pub names: [[u8; NAME_CAPACITY]; N],
    pub affection: [u8; N],
    pub decor: [u8; N],
    pub wardrobe: u8,
    pub outfits: [Outfit; N],
    pub placed_decor: [u8; N],
    pub decor_x: [[u8; 8]; N],
    pub profile_ready: bool,
    pub spare_room: bool,
    pub coats: [Coat; N],
    pub genders: [Gender; N],
    pub partners: [u8; N],
    pub ancestors: [u8; N],
    pub bonds: [[i8; N]; N],
    pub care_minute: u32,
    pub last_utc_minute: u32,
    pub next_illness: [u32; N],
    pub sick_since: [u32; N],
    pub adopted_day: u32,
    pub adopted_slots: u8,
    pub mothers: [u8; N],
    pub fathers: [u8; N],
    pub room_colors: [u8; N],
    pub care_drain: u8,
    pub care_gain: u8,
    pub extra_owned: [u8; N],
    pub extra_placed: [u8; N],
    pub extra_x: [[u8; EXTRA_DECOR]; N],
    pub starts_with_father: [bool; N],
    pub litters: [u8; N],
    pub retained_kin: [u8; N],
    pub retained_siblings: [u8; N],
    pub features: [CatFeatures; N],
    pub cat_ids: [u32; N],
    pub next_cat_id: u32,
}

impl Default for Household {
    fn default() -> Self {
        Self {
            count: 1,
            selected: 0,
            purchases: 0,
            coins: 0,
            cats: [Saved::default(); N],
            names: [[0; NAME_CAPACITY]; N],
            affection: [70, 70, 70, 70, 0, 0, 0, 0],
            decor: [0; N],
            wardrobe: 0,
            outfits: [Outfit::None; N],
            placed_decor: [0; N],
            decor_x: [[0; 8]; N],
            profile_ready: false,
            spare_room: false,
            coats: [Coat::Ginger; N],
            genders: [Gender::Female; N],
            partners: [0; N],
            ancestors: [0; N],
            bonds: [[0; N]; N],
            care_minute: 1,
            last_utc_minute: 0,
            next_illness: [0; N],
            sick_since: [0; N],
            adopted_day: 0,
            adopted_slots: 0,
            mothers: [0; N],
            fathers: [0; N],
            room_colors: [0; N],
            care_drain: 2,
            care_gain: 3,
            extra_owned: [0; N],
            extra_placed: [0; N],
            extra_x: [[0; EXTRA_DECOR]; N],
            starts_with_father: [false; N],
            litters: [0; N],
            retained_kin: [0; N],
            retained_siblings: [0; N],
            features: [CatFeatures::default(); N],
            cat_ids: [0; N],
            next_cat_id: 1,
        }
    }
}

/// Reads or writes every saved field in one fixed order.
pub trait Io {
    fn u8(&mut self, value: &mut u8);
    fn u16(&mut self, value: &mut u16) {
        let mut bytes = value.to_le_bytes();
        for byte in &mut bytes {
            self.u8(byte);
        }
        *value = u16::from_le_bytes(bytes);
    }
    fn u32(&mut self, value: &mut u32) {
        let mut bytes = value.to_le_bytes();
        for byte in &mut bytes {
            self.u8(byte);
        }
        *value = u32::from_le_bytes(bytes);
    }
    fn bytes(&mut self, values: &mut [u8]) {
        for value in values {
            self.u8(value);
        }
    }
}

fn io_bool(io: &mut dyn Io, value: &mut bool) {
    let mut byte = *value as u8;
    io.u8(&mut byte);
    *value = byte != 0;
}

fn io_i8(io: &mut dyn Io, value: &mut i8) {
    let mut byte = *value as u8;
    io.u8(&mut byte);
    *value = byte as i8;
}

fn io_i16(io: &mut dyn Io, value: &mut i16) {
    let mut word = *value as u16;
    io.u16(&mut word);
    *value = word as i16;
}

impl Household {
    pub fn io(&mut self, io: &mut dyn Io) {
        io.u8(&mut self.count);
        io.u8(&mut self.selected);
        io.u8(&mut self.purchases);
        io.u16(&mut self.coins);
        for cat in &mut self.cats {
            io.u8(&mut cat.sleeping);
            io.u32(&mut cat.age_minutes);
            for stat in [
                &mut cat.stats.food,
                &mut cat.stats.fun,
                &mut cat.stats.energy,
                &mut cat.stats.health,
            ] {
                io_i16(io, stat);
            }
        }
        for name in &mut self.names {
            io.bytes(name);
        }
        io.bytes(&mut self.affection);
        io.bytes(&mut self.decor);
        io.u8(&mut self.wardrobe);
        for outfit in &mut self.outfits {
            let mut byte = *outfit as u8;
            io.u8(&mut byte);
            *outfit = Outfit::from(byte);
        }
        io.bytes(&mut self.placed_decor);
        for xs in &mut self.decor_x {
            io.bytes(xs);
        }
        io_bool(io, &mut self.profile_ready);
        io_bool(io, &mut self.spare_room);
        for coat in &mut self.coats {
            let mut byte = *coat as u8;
            io.u8(&mut byte);
            *coat = Coat::from(byte);
        }
        for gender in &mut self.genders {
            let mut byte = *gender as u8;
            io.u8(&mut byte);
            *gender = if byte == 1 {
                Gender::Male
            } else {
                Gender::Female
            };
        }
        io.bytes(&mut self.partners);
        io.bytes(&mut self.ancestors);
        for row in &mut self.bonds {
            for bond in row {
                io_i8(io, bond);
            }
        }
        io.u32(&mut self.care_minute);
        io.u32(&mut self.last_utc_minute);
        for minute in self.next_illness.iter_mut().chain(&mut self.sick_since) {
            io.u32(minute);
        }
        io.u32(&mut self.adopted_day);
        io.u8(&mut self.adopted_slots);
        io.bytes(&mut self.mothers);
        io.bytes(&mut self.fathers);
        io.bytes(&mut self.room_colors);
        io.u8(&mut self.care_drain);
        io.u8(&mut self.care_gain);
        io.bytes(&mut self.extra_owned);
        io.bytes(&mut self.extra_placed);
        for xs in &mut self.extra_x {
            io.bytes(xs);
        }
        for first in &mut self.starts_with_father {
            io_bool(io, first);
        }
        io.bytes(&mut self.litters);
        io.bytes(&mut self.retained_kin);
        io.bytes(&mut self.retained_siblings);
        for features in &mut self.features {
            let mut bytes = [
                features.body as u8,
                features.ears as u8,
                features.belly as u8,
            ];
            io.bytes(&mut bytes);
            *features = CatFeatures {
                body: BodyType::from(bytes[0]),
                ears: EarType::from(bytes[1]),
                belly: BellyType::from(bytes[2]),
            };
        }
        for id in &mut self.cat_ids {
            io.u32(id);
        }
        io.u32(&mut self.next_cat_id);
    }

    /// The checks Arduino applies to a loaded household.
    pub fn valid(&self) -> bool {
        (1..=MAX_CATS).contains(&self.count) && self.selected < self.count
    }
}

fn add(v: &mut i16, delta: i32) {
    *v = (*v as i32 + delta).clamp(0, K_MAX as i32) as i16;
}

fn copy_name(to: &mut [u8; NAME_CAPACITY], name: &str) {
    *to = [0; NAME_CAPACITY];
    let len = name.len().min(NAME_CAPACITY - 1);
    to[..len].copy_from_slice(&name.as_bytes()[..len]);
}

pub fn name_str(name: &[u8; NAME_CAPACITY]) -> &str {
    let len = name.iter().position(|&b| b == 0).unwrap_or(NAME_CAPACITY);
    core::str::from_utf8(&name[..len]).unwrap_or("")
}

// True between NIGHT_START_HOUR and NIGHT_END_HOUR, once the clock is set.
fn night_time() -> bool {
    let now = time();
    if now < CLOCK_SET {
        return false;
    }
    let hour = tz::local(now).hour;
    hour >= NIGHT_START_HOUR || hour < NIGHT_END_HOUR
}

fn kitten() -> Saved {
    Saved {
        sleeping: 0,
        age_minutes: 0,
        stats: PetStats {
            food: 700,
            fun: 600,
            energy: 800,
            health: 900,
        },
    }
}

pub struct Pet {
    pub house: Household,
    last_minute: u32,
    last_save: u32,
    last_pet: [u32; N],
    test_mode: bool,
    dirty: bool,
    revision: u32,
    save_queued: bool,
}

impl Default for Pet {
    fn default() -> Self {
        Self::new()
    }
}

impl Pet {
    pub fn new() -> Self {
        Self {
            house: Household::default(),
            last_minute: 0,
            last_save: 0,
            last_pet: [0; N],
            test_mode: false,
            dirty: false,
            revision: 0,
            save_queued: false,
        }
    }

    /// Loads `saved` when it is a valid household, or starts a new kitten.
    pub fn begin(&mut self, saved: Option<Household>) {
        let loaded = saved.filter(Household::valid);
        match loaded {
            Some(house) => self.house = house,
            None => {
                self.house = Household::default();
                self.house.cats[0] = kitten();
                copy_name(&mut self.house.names[0], "CyberCat");
                for i in 0..self.house.count as usize {
                    self.house.next_illness[i] =
                        self.house.care_minute + WEEK_MINUTES + random(1440) as u32;
                }
                for room in 0..self.count() as usize {
                    self.house.decor[room] |= STARTER_DECOR;
                    self.house.placed_decor[room] |= STARTER_DECOR;
                    self.house.room_colors[room] = if room != 0 { 1 } else { 0 };
                }
                self.init_drawers();
                self.infer_litters();
                for cat in 0..self.count() as usize {
                    self.house.features[cat] = Self::default_features(self.coat(cat as u8));
                    self.house.cat_ids[cat] = self.house.next_cat_id;
                    self.house.next_cat_id += 1;
                }
                self.save();
            }
        }
        for name in &mut self.house.names {
            name[NAME_CAPACITY - 1] = 0;
        }
        self.last_minute = millis();
        self.last_save = millis();
    }

    /// The household to write to flash, once per save request.
    pub fn take_save(&mut self) -> Option<Household> {
        core::mem::take(&mut self.save_queued).then_some(self.house)
    }

    pub fn reset(&mut self) -> bool {
        if self.test_mode() {
            return false;
        }
        let previous = self.house;
        self.house = Household::default();
        self.house.cats[0] = kitten();
        self.house.cat_ids[0] = self.house.next_cat_id;
        self.house.next_cat_id += 1;
        self.house.decor[0] = STARTER_DECOR;
        self.house.placed_decor[0] = STARTER_DECOR;
        self.init_drawers();
        copy_name(&mut self.house.names[0], "CyberCat");
        self.commit(previous)
    }

    pub fn test_mode(&self) -> bool {
        TEST_BUILD && self.test_mode
    }

    pub fn count(&self) -> u8 {
        self.house.count
    }
    pub fn needs_profile(&self) -> bool {
        !self.house.profile_ready
    }
    pub fn room_ready(&self) -> bool {
        self.house.spare_room
    }
    pub fn coat(&self, cat: u8) -> Coat {
        self.house.coats[cat as usize]
    }
    pub fn features(&self, cat: u8) -> CatFeatures {
        self.house.features[cat as usize]
    }
    pub fn room_color(&self, room: u8) -> u8 {
        self.house.room_colors[room as usize]
    }
    pub fn care_drain(&self) -> u8 {
        self.house.care_drain
    }
    pub fn care_gain(&self) -> u8 {
        self.house.care_gain
    }
    pub fn gender(&self, cat: u8) -> Gender {
        self.house.genders[cat as usize]
    }
    pub fn partner(&self, cat: u8) -> i32 {
        self.house.partners[cat as usize] as i32 - 1
    }
    pub fn sick(&self, cat: u8) -> bool {
        self.house.sick_since[cat as usize] != 0
    }
    pub fn name(&self, cat: u8) -> &str {
        name_str(&self.house.names[cat as usize])
    }
    pub fn cat_id(&self, cat: u8) -> u32 {
        self.house.cat_ids[cat as usize]
    }
    pub fn selected(&self) -> u8 {
        self.house.selected
    }
    pub fn has_companion(&self) -> bool {
        self.house.count > 1
    }
    pub fn affection(&self) -> u8 {
        self.affection_of(self.selected())
    }
    pub fn affection_of(&self, cat: u8) -> u8 {
        self.house.affection[cat as usize]
    }
    pub fn bond(&self, a: u8, b: u8) -> i8 {
        self.house.bonds[a as usize][b as usize]
    }
    pub fn sleeping_cat(&self, cat: u8) -> bool {
        self.house.cats[cat as usize].sleeping != 0
    }
    pub fn coins(&self) -> u16 {
        if self.test_mode() {
            9999
        } else {
            self.house.coins
        }
    }
    pub fn outfit(&self, cat: u8) -> Outfit {
        self.house.outfits[cat as usize]
    }
    pub fn stats(&self) -> &PetStats {
        self.stats_of(self.selected())
    }
    pub fn stats_of(&self, cat: u8) -> &PetStats {
        &self.house.cats[cat as usize].stats
    }
    pub fn sleeping(&self) -> bool {
        self.active().sleeping != 0
    }
    pub fn age_minutes(&self) -> u32 {
        self.active().age_minutes
    }
    pub fn age_of(&self, cat: u8) -> u32 {
        self.house.cats[cat as usize].age_minutes
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }

    fn active(&self) -> &Saved {
        &self.house.cats[self.house.selected as usize]
    }
    fn active_mut(&mut self) -> &mut Saved {
        &mut self.house.cats[self.house.selected as usize]
    }

    pub fn rename(&mut self, name: &str) -> bool {
        if name.is_empty() || name == self.name(self.selected()) || self.coins() < RENAME_PRICE {
            return false;
        }
        let previous = self.house;
        self.spend_coins(RENAME_PRICE);
        let selected = self.selected() as usize;
        copy_name(&mut self.house.names[selected], name);
        self.commit(previous)
    }

    pub fn select(&mut self, cat: u8) {
        if cat >= self.house.count || cat == self.house.selected {
            return;
        }
        self.house.selected = cat;
        self.changed();
    }

    pub fn annoy(&mut self, love_loss: u8) {
        let love = &mut self.house.affection[self.house.selected as usize];
        *love = (*love as i32 - love_loss as i32).max(0) as u8;
        self.changed();
    }

    pub fn toy_play(&mut self) {
        let mut stats = self.active().stats;
        self.add_care(&mut stats.fun, TOY_FUN);
        self.add_care(&mut stats.energy, -TOY_ENERGY);
        self.active_mut().stats = stats;
        self.changed();
    }

    pub fn cheer(&mut self, love_gain: u8) {
        let love = &mut self.house.affection[self.house.selected as usize];
        *love = (*love as i32 + love_gain as i32).min(100) as u8;
        self.changed();
    }

    /// Apply phone-limit consequences to every cat, matching Arduino Pet::phoneSulk.
    pub fn phone_sulk(&mut self, minutes: u32) {
        let minutes = minutes.min(24 * 60);
        let love_loss = (minutes * SULK_LOVE).min(100) as u8;
        let food_loss = (minutes * SULK_FOOD).min(1000) as i16;
        let fun_loss = (minutes * SULK_FUN).min(1000) as i16;
        for cat in 0..self.house.count as usize {
            self.house.affection[cat] = self.house.affection[cat].saturating_sub(love_loss);
            self.house.cats[cat].stats.food = (self.house.cats[cat].stats.food - food_loss).max(0);
            self.house.cats[cat].stats.fun = (self.house.cats[cat].stats.fun - fun_loss).max(0);
        }
        self.changed();
    }

    pub fn meet(&self, other: u8, roll: u8) -> Social {
        if other >= self.count() || other == self.selected() {
            return Social::None;
        }
        let mut stress = 0;
        for id in [self.selected(), other] {
            let cat = &self.house.cats[id as usize];
            let need = &cat.stats;
            if self.sick(id) || cat.sleeping != 0 || need.energy < 120 || need.health < 250 {
                return Social::None;
            }
            stress +=
                (need.food < 300) as i32 + (need.energy < 280) as i32 + (need.fun < 250) as i32;
        }
        let relationship = self.bond(self.selected(), other) as i32;
        let squabble = if self.partner(self.selected()) == other as i32 {
            0
        } else {
            (7 + stress * 12 - relationship / 4).clamp(2, 68)
        };
        let play = (63 - stress * 9 + relationship / 3).clamp(12, 85);
        let roll = roll as i32;
        if roll < squabble {
            Social::Squabble
        } else if roll < squabble + play {
            Social::Play
        } else {
            Social::None
        }
    }

    pub fn finish_visit(&mut self, other: u8, action: Social) {
        let a = self.selected();
        if other >= self.count() || other == a || action == Social::None {
            return;
        }
        let previous = self.house;
        let playful = action == Social::Play;
        for id in [a, other] {
            let mut stats = self.house.cats[id as usize].stats;
            if !playful {
                self.add_care(&mut stats.fun, -40);
            }
            self.add_care(&mut stats.energy, if playful { -30 } else { -18 });
            self.house.cats[id as usize].stats = stats;
        }
        let relationship =
            (self.bond(a, other) as i32 + if playful { 6 } else { -8 }).clamp(-100, 100);
        self.house.bonds[a as usize][other as usize] = relationship as i8;
        self.house.bonds[other as usize][a as usize] = relationship as i8;
        if playful && relationship >= 60 && self.eligible_couple(a, other) {
            if self.partner(a) < 0 && self.partner(other) < 0 {
                self.house.partners[a as usize] = other + 1;
                self.house.partners[other as usize] = a + 1;
            } else if self.partner(a) == other as i32
                && self.partner(other) == a as i32
                && relationship >= 84
                && self.count() + (self.house.spare_room as u8) < MAX_CATS
            {
                let kittens = self.house.litters[a as usize];
                if kittens == 0 || (kittens == 1 && relationship == 100) {
                    self.add_kitten(a, other);
                }
            }
        }
        if self.count() != previous.count
            || self.house.partners[a as usize] != previous.partners[a as usize]
        {
            self.commit(previous);
        } else {
            self.changed();
        }
    }

    fn siblings(&self, a: u8, b: u8) -> bool {
        let h = &self.house;
        let (a, b) = (a as usize, b as usize);
        (h.retained_siblings[a] & (1u32 << b) as u8) != 0
            || (h.mothers[a] != 0 && h.mothers[a] == h.mothers[b])
            || (h.fathers[a] != 0 && h.fathers[a] == h.fathers[b])
    }

    fn related(&self, a: u8, b: u8) -> bool {
        let h = &self.house;
        let family = (h.ancestors[a as usize] | h.ancestors[b as usize]) as u32;
        (h.retained_kin[a as usize] as u32 & (1u32 << b)) != 0
            || self.siblings(a, b)
            || (family & ((1u32 << a) | (1u32 << b))) != 0
            || (h.ancestors[a as usize] & h.ancestors[b as usize]) != 0
    }

    pub fn relationship_label(&self, cat: u8, other: u8) -> &'static str {
        if cat >= self.count() || other >= self.count() || cat == other {
            return "";
        }
        if self.partner(cat) == other as i32 {
            return "Spouse";
        }
        if self.house.mothers[cat as usize] == other + 1 {
            return "Mom";
        }
        if self.house.fathers[cat as usize] == other + 1 {
            return "Dad";
        }
        let male = self.gender(other) == Gender::Male;
        if self.house.mothers[other as usize] == cat + 1
            || self.house.fathers[other as usize] == cat + 1
        {
            return if male { "Son" } else { "Daughter" };
        }
        if self.siblings(cat, other) {
            return if male { "Brother" } else { "Sister" };
        }
        if self.bond(cat, other) >= 24 {
            "Friend"
        } else {
            "Acquaintance"
        }
    }

    fn eligible_couple(&self, a: u8, b: u8) -> bool {
        !self.related(a, b)
            && self.gender(a) != self.gender(b)
            && self.stage_of(a) == Stage::Adult
            && self.stage_of(b) == Stage::Adult
            && !self.sick(a)
            && !self.sick(b)
    }

    pub fn begin_test(&mut self) -> bool {
        if self.test_mode {
            return true;
        }
        if !self.save() {
            return false;
        }
        self.test_mode = true;
        true
    }

    pub fn change_test_stat(&mut self, stat: TestStat, delta: i32) {
        if !self.test_mode {
            return;
        }
        let stats = &mut self.active_mut().stats;
        match stat {
            TestStat::Food => add(&mut stats.food, delta * 10),
            TestStat::Fun => add(&mut stats.fun, delta * 10),
            TestStat::Energy => add(&mut stats.energy, delta * 10),
            TestStat::Health => add(&mut stats.health, delta * 10),
            TestStat::Love => {
                let selected = self.selected() as usize;
                self.house.affection[selected] =
                    (self.affection() as i32 + delta).clamp(0, 100) as u8;
            }
        }
        self.changed();
    }

    pub fn set_test_age(&mut self, stage: Stage) {
        if !self.test_mode {
            return;
        }
        self.active_mut().age_minutes = match stage {
            Stage::Adult => AGE_ADULT_MIN,
            Stage::Young => AGE_YOUNG_MIN,
            Stage::Kitten => 0,
        };
        self.changed();
    }

    pub fn change_test_age(&mut self, days: i32) {
        if !self.test_mode {
            return;
        }
        let age = self.active().age_minutes as i64 + days as i64 * 1440;
        self.active_mut().age_minutes = age.clamp(0, u32::MAX as i64) as u32;
        self.changed();
    }

    pub fn set_test_illness(&mut self, ill: bool, vet: bool) {
        if !self.test_mode {
            return;
        }
        let now = self.house.care_minute;
        let start = now.wrapping_sub(if vet { VET_AFTER_MINUTES } else { 0 });
        let selected = self.selected() as usize;
        self.house.sick_since[selected] = if ill {
            if start != 0 { start } else { u32::MAX }
        } else {
            0
        };
        self.house.next_illness[selected] = now + WEEK_MINUTES + random(1440) as u32;
        self.changed();
    }

    pub fn add_test_cat(&mut self, gender: Gender) -> bool {
        if !self.test_mode || self.count() + self.room_ready() as u8 >= MAX_CATS {
            return false;
        }
        let name = if gender == Gender::Female {
            "Test girl"
        } else {
            "Test boy"
        };
        let coat = Coat::from(random(Coat::COUNT as i32) as u8);
        self.add_shelter_cat(&ShelterCat {
            name,
            coat,
            gender,
            adult: true,
        });
        self.changed();
        true
    }

    pub fn test_relationship(&mut self, other: u8, action: TestRelationship) -> &'static str {
        let cat = self.selected();
        if !self.test_mode || other >= self.count() || other == cat {
            return "Select another cat";
        }
        if action != TestRelationship::Friends {
            if !self.eligible_couple(cat, other) {
                return "Need healthy unrelated M/F adults";
            }
            if action == TestRelationship::Pair {
                if self.partner(cat) == other as i32 {
                    return "Already spouses";
                }
                if self.partner(cat) >= 0 || self.partner(other) >= 0 {
                    return "A cat already has a partner";
                }
                self.house.partners[cat as usize] = other + 1;
                self.house.partners[other as usize] = cat + 1;
            } else {
                if self.partner(cat) != other as i32 {
                    return "Pair these cats first";
                }
                if self.count() + self.room_ready() as u8 >= MAX_CATS {
                    return "House full";
                }
                if self.house.litters[cat as usize] >= 2 {
                    return "This pair has two kittens";
                }
                self.add_kitten(cat, other);
            }
        }
        let target = if action == TestRelationship::Kitten {
            100
        } else {
            60
        };
        let bond = target.max(self.bond(cat, other) as i32) as i8;
        self.house.bonds[cat as usize][other as usize] = bond;
        self.house.bonds[other as usize][cat as usize] = bond;
        self.changed();
        match action {
            TestRelationship::Friends => "Friends now",
            TestRelationship::Pair => "Spouses now",
            TestRelationship::Kitten => "Kitten born. Check Rooms",
        }
    }

    fn commit(&mut self, previous: Household) -> bool {
        if self.save() {
            self.revision += 1;
            return true;
        }
        self.house = previous;
        false
    }

    pub fn set_room_color(&mut self, room: u8, color: u8) -> bool {
        if room >= self.count() || color >= ROOM_COLORS {
            return false;
        }
        let previous = self.house;
        self.house.room_colors[room as usize] = color;
        self.commit(previous)
    }

    pub fn drain_percent(level: u8) -> u8 {
        [20, 35, 50, 75, 100][(level as usize).min(CARE_LEVELS as usize - 1)]
    }

    pub fn gain_percent(level: u8) -> u8 {
        [50, 75, 100, 125, 150][(level as usize).min(CARE_LEVELS as usize - 1)]
    }

    pub fn set_care(&mut self, drain: u8, gain: u8) -> bool {
        if drain >= CARE_LEVELS || gain >= CARE_LEVELS {
            return false;
        }
        let previous = self.house;
        self.house.care_drain = drain;
        self.house.care_gain = gain;
        self.commit(previous)
    }

    fn rate(delta: i32, percent: u8, minute: u32) -> i32 {
        // delta is per 100 minutes at 100%; spread evenly so fractions per minute add up exactly.
        let phase = (minute % 10000) as i32;
        let scaled = delta.abs() * percent as i32;
        let amount = ((phase + 1) * scaled) / 10000 - (phase * scaled) / 10000;
        if delta < 0 { -amount } else { amount }
    }

    fn add_care(&self, stat: &mut i16, delta: i32) {
        let percent = if delta < 0 {
            Self::drain_percent(self.care_drain())
        } else {
            Self::gain_percent(self.care_gain())
        };
        add(stat, delta * percent as i32 / 100);
    }

    pub fn buy_room(&mut self) -> bool {
        if self.room_ready() || self.count() >= MAX_CATS || self.coins() < ROOM_PRICE {
            return false;
        }
        let previous = self.house;
        self.spend_coins(ROOM_PRICE);
        self.house.spare_room = true;
        self.commit(previous)
    }

    pub fn create_cat(
        &mut self,
        name: &str,
        coat: Coat,
        gender: Gender,
        features: CatFeatures,
    ) -> bool {
        if name.is_empty() || !self.needs_profile() {
            return false;
        }
        let previous = self.house;
        copy_name(&mut self.house.names[0], name);
        self.house.coats[0] = coat;
        self.house.features[0] = features;
        self.house.genders[0] = gender;
        self.house.next_illness[0] = self.house.care_minute + WEEK_MINUTES + random(1440) as u32;
        self.house.profile_ready = true;
        self.commit(previous)
    }

    pub fn default_features(coat: Coat) -> CatFeatures {
        let mut features = CatFeatures::default();
        if coat == Coat::Gray || coat == Coat::Calico {
            features.body = BodyType::Fluffy;
        }
        if coat == Coat::Lilac {
            features.body = BodyType::Stocky;
        }
        if coat == Coat::SealPoint || coat == Coat::Black {
            features.body = BodyType::Slim;
            features.ears = EarType::Tall;
        }
        features
    }

    pub fn shelter_day(&self) -> u32 {
        let stamp = time();
        if stamp >= CLOCK_SET {
            return stamp / 86400;
        }
        // Continue the last synced day across offline boots.
        (if self.house.last_utc_minute != 0 {
            self.house.last_utc_minute
        } else {
            self.house.care_minute
        }) / 1440
    }

    pub fn shelter_cat(day: u32, slot: u8) -> ShelterCat {
        const NAMES: [&str; 12] = [
            "Miso", "Pepper", "Clover", "Mochi", "Bean", "Pippin", "Juniper", "Plum", "Maple",
            "Chai", "Fig", "Biscuit",
        ];
        let slot32 = slot as u32;
        let mix = day
            .wrapping_add((slot32 + 1).wrapping_mul(137))
            .wrapping_mul(2654435761);
        let coats = Coat::COUNT as u32;
        let step = if day % 2 != 0 { 3 } else { 5 };
        let coat = Coat::from((day.wrapping_add(slot32 * step) % coats) as u8);
        ShelterCat {
            name: NAMES[(day.wrapping_add(slot32 * 5) % 12) as usize],
            coat,
            gender: if (mix >> 22) & 1 != 0 {
                Gender::Male
            } else {
                Gender::Female
            },
            adult: day.wrapping_add(slot32) % 2 == 0,
        }
    }

    pub fn shelter_available(&self, day: u32, slot: u8) -> bool {
        slot < SHELTER_COUNT
            && (self.house.adopted_day != day || self.house.adopted_slots & (1 << slot) == 0)
    }

    fn add_shelter_cat(&mut self, listing: &ShelterCat) -> u8 {
        let cat = self.house.count;
        self.house.count += 1;
        let i = cat as usize;
        self.house.cats[i] = kitten();
        self.house.cat_ids[i] = self.house.next_cat_id;
        self.house.next_cat_id += 1;
        self.house.affection[i] = 70;
        if listing.adult {
            self.house.cats[i].age_minutes = AGE_ADULT_MIN;
        }
        copy_name(&mut self.house.names[i], listing.name);
        self.house.coats[i] = listing.coat;
        self.house.features[i] = Self::default_features(listing.coat);
        self.house.genders[i] = listing.gender;
        self.house.next_illness[i] = self.house.care_minute + WEEK_MINUTES + random(1440) as u32;
        cat
    }

    pub fn adopt(&mut self, day: u32, slot: u8) -> bool {
        if day != self.shelter_day()
            || !self.shelter_available(day, slot)
            || !self.room_ready()
            || self.count() >= MAX_CATS
            || self.coins() < Self::price(Purchase::Adopt)
        {
            return false;
        }
        let listing = Self::shelter_cat(day, slot);
        let previous = self.house;
        let cat = self.add_shelter_cat(&listing);
        self.house.spare_room = false;
        self.spend_coins(Self::price(Purchase::Adopt));
        if self.house.adopted_day != day {
            self.house.adopted_slots = 0;
        }
        self.house.adopted_day = day;
        self.house.adopted_slots |= 1 << slot;
        self.house.selected = cat;
        self.commit(previous)
    }

    pub fn can_rehome(&self, cat: u8) -> bool {
        cat < self.count() && self.count() > 1
    }

    pub fn rehome(&mut self, cat: u8) -> bool {
        if !self.can_rehome(cat) {
            return false;
        }
        let previous = self.house;
        let old_index = |index: u8| index + (index >= cat) as u8;
        let remap = |id: u8| {
            if id == cat + 1 {
                0
            } else {
                id - (id > cat + 1) as u8
            }
        };
        let low = ((1u32 << cat) - 1) as u8;
        // Capture family links before removing the shared ancestor or shifting any indexes.
        let mut kin = [0u8; N];
        let mut sibling_links = [0u8; N];
        for i in 0..self.count() {
            if i == cat {
                continue;
            }
            for j in 0..self.count() {
                if j == cat || j == i {
                    continue;
                }
                let bit = (1u32 << (remap(j + 1) - 1)) as u8;
                if self.related(i, j) {
                    kin[i as usize] |= bit;
                }
                if self.siblings(i, j) {
                    sibling_links[i as usize] |= bit;
                }
            }
        }
        let empty = Household::default();
        self.house.count -= 1;
        let count = self.count();
        let h = &mut self.house;
        for i in 0..MAX_CATS {
            let source = if i < count { &previous } else { &empty };
            let j = if i < count { old_index(i) } else { i } as usize;
            let i8 = i as usize;
            h.cats[i8] = source.cats[j];
            h.cat_ids[i8] = source.cat_ids[j];
            h.names[i8] = source.names[j];
            h.affection[i8] = source.affection[j];
            h.decor[i8] = source.decor[j];
            h.placed_decor[i8] = source.placed_decor[j];
            h.decor_x[i8] = source.decor_x[j];
            h.extra_owned[i8] = source.extra_owned[j];
            h.extra_placed[i8] = source.extra_placed[j];
            h.extra_x[i8] = source.extra_x[j];
            h.outfits[i8] = source.outfits[j];
            h.coats[i8] = source.coats[j];
            h.features[i8] = source.features[j];
            h.genders[i8] = source.genders[j];
            h.partners[i8] = remap(source.partners[j]);
            h.mothers[i8] = remap(source.mothers[j]);
            h.fathers[i8] = remap(source.fathers[j]);
            h.ancestors[i8] = (source.ancestors[j] & low) | ((source.ancestors[j] >> 1) & !low);
            h.retained_kin[i8] = if i < count { kin[j] } else { 0 };
            h.retained_siblings[i8] = if i < count { sibling_links[j] } else { 0 };
            // A cat that lost its spouse can start a new family without inheriting the old pair's litter limit.
            h.litters[i8] = if h.partners[i8] != 0 {
                source.litters[j]
            } else {
                0
            };
            h.starts_with_father[i8] = source.starts_with_father[j];
            h.room_colors[i8] = source.room_colors[j];
            h.next_illness[i8] = source.next_illness[j];
            h.sick_since[i8] = source.sick_since[j];
            for k in 0..MAX_CATS {
                h.bonds[i8][k as usize] = if i < count && k < count {
                    previous.bonds[j][old_index(k) as usize]
                } else {
                    0
                };
            }
        }
        h.selected = if previous.selected == cat {
            0
        } else {
            remap(previous.selected + 1) - 1
        };
        if !self.commit(previous) {
            return false;
        }
        for i in cat as usize..self.count() as usize {
            self.last_pet[i] = self.last_pet[i + 1];
        }
        self.last_pet[self.count() as usize] = 0;
        true
    }

    fn init_drawers(&mut self) {
        for i in 0..self.count() as usize {
            self.house.extra_owned[i] = 1;
            self.house.extra_placed[i] = 1;
        }
    }

    fn infer_litters(&mut self) {
        for i in 0..self.count() as usize {
            if self.house.mothers[i] != 0 {
                let mother = (self.house.mothers[i] - 1) as usize;
                self.house.starts_with_father[i] = self.house.litters[mother] % 2 != 0;
                self.house.litters[mother] += 1;
            }
            if self.house.fathers[i] != 0 {
                self.house.litters[(self.house.fathers[i] - 1) as usize] += 1;
            }
        }
    }

    fn add_kitten(&mut self, a: u8, b: u8) {
        let (ai, bi) = (a as usize, b as usize);
        self.house.litters[ai] += 1;
        self.house.litters[bi] += 1;
        let cat = self.house.count;
        self.house.count += 1;
        let c = cat as usize;
        self.house.cats[c] = kitten();
        self.house.cat_ids[c] = self.house.next_cat_id;
        self.house.next_cat_id += 1;
        let mut name = [0u8; NAME_CAPACITY];
        name[..7].copy_from_slice(b"Kitten ");
        name[7] = b'0' + cat + 1;
        self.house.names[c] = name;
        self.house.mothers[c] = (if self.gender(a) == Gender::Female {
            a
        } else {
            b
        }) + 1;
        self.house.fathers[c] = (if self.gender(a) == Gender::Male { a } else { b }) + 1;
        self.house.starts_with_father[c] = self.house.litters[ai] % 2 == 0;
        self.house.affection[c] = 70;
        self.house.coats[c] = self.coat(if random(2) != 0 { a } else { b });
        self.house.features[c].body = self.features(if random(2) != 0 { a } else { b }).body;
        self.house.features[c].ears = self.features(if random(2) != 0 { a } else { b }).ears;
        self.house.features[c].belly = self.features(if random(2) != 0 { a } else { b }).belly;
        self.house.genders[c] = if random(2) != 0 {
            Gender::Male
        } else {
            Gender::Female
        };
        self.house.ancestors[c] = self.house.ancestors[ai]
            | self.house.ancestors[bi]
            | (1u32 << a) as u8
            | (1u32 << b) as u8;
        self.house.retained_kin[c] = self.house.retained_kin[ai] | self.house.retained_kin[bi];
        for other in 0..c {
            if self.house.retained_kin[c] & (1u32 << other) as u8 != 0 {
                self.house.retained_kin[other] |= (1u32 << cat) as u8;
            }
        }
        self.house.next_illness[c] = self.house.care_minute + WEEK_MINUTES + random(1440) as u32;
    }

    pub fn home_room(&self, cat: u8) -> u8 {
        let mother = self.house.mothers[cat as usize];
        let father = self.house.fathers[cat as usize];
        if self.stage_of(cat) != Stage::Kitten || (mother == 0 && father == 0) {
            return cat;
        }
        if mother == 0 || father == 0 {
            return mother.max(father) - 1;
        }
        let handoffs = self.house.cats[cat as usize].age_minutes / (24 * 60)
            + self.house.starts_with_father[cat as usize] as u32;
        (if handoffs % 2 != 0 { father } else { mother }) - 1
    }

    pub fn occupied_rooms(&self) -> u8 {
        (0..self.count())
            .filter(|&i| self.home_room(i) == i)
            .count() as u8
    }

    pub fn needs_vet(&self, cat: u8) -> bool {
        self.sick(cat)
            && self
                .house
                .care_minute
                .wrapping_sub(self.house.sick_since[cat as usize])
                >= VET_AFTER_MINUTES
    }

    pub fn treat(&mut self, vet: bool) -> bool {
        let cat = self.selected();
        let cost = if vet { VET_PRICE } else { MEDICINE_PRICE };
        if !self.sick(cat) || (!vet && self.needs_vet(cat)) || self.coins() < cost {
            return false;
        }
        let previous = self.house;
        self.spend_coins(cost);
        self.house.sick_since[cat as usize] = 0;
        self.house.next_illness[cat as usize] =
            self.house.care_minute + WEEK_MINUTES + random(1440) as u32;
        add(
            &mut self.active_mut().stats.health,
            if vet { 450 } else { 250 },
        );
        self.commit(previous)
    }

    fn update_care(&mut self) {
        let stamp = time();
        if stamp >= CLOCK_SET {
            let utc = stamp / 60;
            if self.house.last_utc_minute != 0 && utc > self.house.last_utc_minute + 1 {
                let offline = utc - self.house.last_utc_minute - 1;
                self.house.care_minute += offline;
                for i in 0..self.count() as usize {
                    self.house.cats[i].age_minutes += offline;
                }
            }
            self.house.last_utc_minute = utc;
        } else if self.house.last_utc_minute != 0 {
            // While waiting for the clock, count powered minutes without counting them again at sync.
            self.house.last_utc_minute += 1;
        }
        for i in 0..self.count() {
            let c = i as usize;
            if !self.sick(i)
                && self.house.next_illness[c] != 0
                && self.house.care_minute >= self.house.next_illness[c]
            {
                self.house.sick_since[c] = self.house.care_minute;
                self.changed();
            }
            if self.sick(i) {
                let loss = Self::rate(
                    -ILLNESS_HEALTH_LOSS,
                    Self::drain_percent(self.care_drain()),
                    self.house.care_minute,
                );
                add(&mut self.house.cats[c].stats.health, loss);
            }
        }
    }

    pub fn price(item: Purchase) -> u16 {
        match item {
            Purchase::Laser => 48,
            Purchase::Perch => 65,
            Purchase::Adopt => 450,
            Purchase::Feather => 38,
            Purchase::Ball => 30,
        }
    }

    pub fn owns(&self, item: Purchase) -> bool {
        if item == Purchase::Adopt {
            return self.count() >= MAX_CATS;
        }
        self.house.purchases & (1 << item as u8) != 0
    }

    pub fn game_coins(score: u8, bug_hunt: bool) -> u8 {
        let per = if bug_hunt { 3 } else { 4 };
        (score / per).min(per)
    }

    pub fn reward_bug_hunt(&mut self, catches: u8) {
        self.reward_game(Self::game_coins(catches, true));
    }

    pub fn reward_fish_catch(&mut self, fish: u8) {
        self.reward_game(Self::game_coins(fish, false));
    }

    pub fn reward_board_game(&mut self, puzzle: bool) {
        self.reward_game(if puzzle { 4 } else { 3 });
    }

    pub fn reward_duo_game(&mut self, other: u8) {
        if other == self.selected() || other >= self.count() {
            return;
        }
        self.finish_visit(other, Social::Play);
        for cat in [self.selected(), other] {
            let mut stats = self.house.cats[cat as usize].stats;
            self.add_care(&mut stats.fun, PLAY_FUN);
            self.house.cats[cat as usize].stats = stats;
        }
        self.reward_game(4);
    }

    fn reward_game(&mut self, coins: u8) {
        if coins == 0 {
            return;
        }
        self.house.coins = (self.house.coins as i32 + coins as i32).min(9999) as u16;
        self.changed();
    }

    pub fn decor_price(item: Decor) -> u8 {
        [65, 36, 30, 52, 44, 56, 38, 42, 74, 48, 36, 54][item as usize]
    }

    pub fn outfit_price(item: Outfit) -> u8 {
        [0, 30, 38, 46, 54, 68, 58][item as usize]
    }

    pub fn owns_decor(&self, room: u8, item: Decor) -> bool {
        let i = item as u8;
        let set = if i < 8 {
            self.house.decor[room as usize]
        } else {
            self.house.extra_owned[room as usize]
        };
        set & (1 << (i % 8)) != 0
    }

    pub fn decor_placed(&self, room: u8, item: Decor) -> bool {
        let i = item as u8;
        let set = if i < 8 {
            self.house.placed_decor[room as usize]
        } else {
            self.house.extra_placed[room as usize]
        };
        set & (1 << (i % 8)) != 0
    }

    pub fn decor_position(&self, room: u8, item: Decor) -> u8 {
        const INITIAL: [u8; 12] = [104, 120, 208, 64, 171, 205, 181, 24, 205, 47, 78, 157];
        let i = item as usize;
        let saved = if i < 8 {
            self.house.decor_x[room as usize][i]
        } else {
            self.house.extra_x[room as usize][i - 8]
        };
        if saved != 0 { saved } else { INITIAL[i] }
    }

    pub fn set_decor(&mut self, room: u8, item: Decor, x: u8, placed: bool) -> bool {
        let i = item as usize;
        let r = room as usize;
        let bit = 1u8 << (i % 8);
        let old = self.house;
        let owned = if i < 8 {
            self.house.decor[r]
        } else {
            self.house.extra_owned[r]
        };
        if owned & bit == 0 {
            if !placed || self.coins() < Self::decor_price(item) as u16 {
                return false;
            }
            self.spend_coins(Self::decor_price(item) as u16);
            if i < 8 {
                self.house.decor[r] |= bit;
            } else {
                self.house.extra_owned[r] |= bit;
            }
        }
        let installed = if i < 8 {
            &mut self.house.placed_decor[r]
        } else {
            &mut self.house.extra_placed[r]
        };
        if placed {
            *installed |= bit;
            if i < 8 {
                self.house.decor_x[r][i] = x;
            } else {
                self.house.extra_x[r][i - 8] = x;
            }
        } else {
            *installed &= !bit;
        }
        self.commit(old)
    }

    pub fn owns_outfit(&self, item: Outfit) -> bool {
        item == Outfit::None || self.house.wardrobe & (1 << item as u8) != 0
    }

    pub fn set_outfit(&mut self, item: Outfit) -> bool {
        let old = self.house;
        if !self.owns_outfit(item) {
            if self.coins() < Self::outfit_price(item) as u16 {
                return false;
            }
            self.spend_coins(Self::outfit_price(item) as u16);
            self.house.wardrobe |= 1 << item as u8;
        }
        let selected = self.house.selected as usize;
        self.house.outfits[selected] = item;
        self.commit(old)
    }

    pub fn buy(&mut self, item: Purchase) -> bool {
        let cost = Self::price(item);
        if item == Purchase::Adopt || cost == 0 || self.owns(item) || self.coins() < cost {
            return false;
        }
        let previous = self.house;
        self.spend_coins(cost);
        self.house.purchases |= 1 << item as u8;
        self.commit(previous)
    }

    fn spend_coins(&mut self, cost: u16) {
        if !self.test_mode() {
            self.house.coins -= cost;
        }
    }

    pub fn update(&mut self) {
        let now = millis();
        while now.wrapping_sub(self.last_minute) >= SIM_MINUTE_MS {
            self.last_minute = self.last_minute.wrapping_add(SIM_MINUTE_MS);
            if self.needs_profile() {
                continue;
            }
            for i in 0..self.house.count as usize {
                let decay = if self.house.cats[i].sleeping != 0 {
                    -LOVE_DECAY_ASLEEP
                } else {
                    -LOVE_DECAY_AWAKE
                };
                let fade = Self::rate(
                    decay,
                    Self::drain_percent(self.care_drain()),
                    self.house.care_minute,
                );
                self.house.affection[i] = (self.house.affection[i] as i32 + fade).max(0) as u8;
                let mut cat = self.house.cats[i];
                self.simulate_minute(&mut cat, self.house.affection[i]);
                self.house.cats[i] = cat;
            }
            self.house.care_minute += 1;
            self.update_care();
            self.changed();
        }
    }

    fn simulate_minute(&self, cat: &mut Saved, love: u8) {
        let st = &mut cat.stats;
        let drain = Self::drain_percent(self.care_drain());
        let gain = Self::gain_percent(self.care_gain());
        let minute = self.house.care_minute;
        cat.age_minutes += 1;

        if cat.sleeping != 0 {
            add(&mut st.food, Self::rate(-FOOD_DECAY_ASLEEP, drain, minute));
            add(&mut st.fun, Self::rate(-FUN_DECAY_ASLEEP, drain, minute));
            let restore = match cat.sleeping {
                DOZED => ENERGY_GAIN_NAP,
                WHIM => ENERGY_GAIN_WHIM,
                _ => ENERGY_GAIN_ASLEEP,
            };
            add(&mut st.energy, Self::rate(restore, gain, minute));
            // Wakes up by itself: from exhaustion once it has the edge off, from a whim nap at random,
            // and from bed once rested, though not before morning.
            let wake = match cat.sleeping {
                DOZED => st.energy >= NAP_WAKE_ENERGY,
                WHIM => st.energy >= K_MAX || random(WHIM_WAKE_CHANCE) == 0,
                _ => st.energy >= K_MAX && !night_time(),
            };
            if wake {
                cat.sleeping = AWAKE;
            }
        } else {
            add(&mut st.food, Self::rate(-FOOD_DECAY_AWAKE, drain, minute));
            add(&mut st.fun, Self::rate(-FUN_DECAY_AWAKE, drain, minute));
            add(
                &mut st.energy,
                Self::rate(-ENERGY_DECAY_AWAKE, drain, minute),
            );
            if st.energy <= 30 {
                cat.sleeping = DOZED; // falls asleep from exhaustion
            } else if st.energy < 800 && random(WHIM_NAP_CHANCE) == 0 {
                cat.sleeping = WHIM;
            }
        }

        let critical = st.food < 200 || st.fun < 150 || st.energy < 100 || love < 15;
        let fine = st.food > 500 && st.fun > 500 && st.energy > 400 && love > 50;
        if critical {
            add(&mut st.health, Self::rate(-HEALTH_LOSS, drain, minute));
        } else if fine {
            add(&mut st.health, Self::rate(HEALTH_GAIN, gain, minute));
        }
    }

    pub fn feed(&mut self) -> Reaction {
        if self.active().sleeping != 0 {
            return Reaction::Snore;
        }
        if self.active().stats.food > 900 {
            return Reaction::NotHungry;
        }
        if self.coins() < MEAL_PRICE {
            return Reaction::NoCoins;
        }
        let old = self.house;
        self.spend_coins(MEAL_PRICE);
        let mut stats = self.active().stats;
        self.add_care(&mut stats.food, FEED_FOOD);
        self.add_care(&mut stats.energy, FEED_ENERGY);
        self.active_mut().stats = stats;
        if !self.save() {
            self.house = old;
            return Reaction::SaveFailed;
        }
        self.revision += 1;
        Reaction::Eat
    }

    /// Credit scored minigame play, even if the cat became tired during the game.
    pub fn play(&mut self, score: u8) -> Reaction {
        if score == 0 {
            return Reaction::None;
        }
        let progress = i32::from(score.min(3));
        let mut stats = self.active().stats;
        self.add_care(&mut stats.fun, PLAY_FUN * progress / 3);
        self.add_care(&mut stats.energy, -PLAY_ENERGY * progress / 3);
        self.add_care(&mut stats.food, -PLAY_FOOD * progress / 3);
        self.active_mut().stats = stats;
        self.changed();
        Reaction::Play
    }

    pub fn start_game(&mut self, cat: u8) {
        if cat >= self.count() {
            return;
        }
        let mut playing = self.house.cats[cat as usize];
        playing.sleeping = 0;
        self.add_care(&mut playing.stats.energy, -30);
        self.add_care(&mut playing.stats.food, -15);
        self.house.cats[cat as usize] = playing;
        self.changed();
    }

    pub fn pet(&mut self) -> Reaction {
        if self.active().sleeping != 0 {
            return Reaction::Snore;
        }
        let now = millis();
        let selected = self.house.selected as usize;
        if now.wrapping_sub(self.last_pet[selected]) < PET_COOLDOWN_MS {
            return Reaction::Purr; // still purring, no extra bonus
        }
        self.last_pet[selected] = now;
        let love = &mut self.house.affection[selected];
        *love = (*love as i32 + 1).min(100) as u8;
        self.changed();
        Reaction::Purr
    }

    pub fn brush(&mut self) -> Reaction {
        if self.active().sleeping != 0 {
            return Reaction::Snore;
        }
        if millis().wrapping_sub(self.last_pet[self.house.selected as usize]) < PET_COOLDOWN_MS {
            return Reaction::None;
        }
        self.pet()
    }

    pub fn fulfill_wish(&mut self, cat: u8) {
        let love = &mut self.house.affection[cat as usize];
        *love = (*love as i32 + 2).min(100) as u8;
        self.changed();
    }

    pub fn toggle_sleep(&mut self) -> Reaction {
        let cat = self.active_mut();
        cat.sleeping = if cat.sleeping != 0 { AWAKE } else { TUCKED_IN };
        self.changed();
        if self.active().sleeping != 0 {
            Reaction::FellAsleep
        } else {
            Reaction::WokeUp
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage_of(self.house.selected)
    }

    pub fn stage_of(&self, cat: u8) -> Stage {
        let age = self.house.cats[cat as usize].age_minutes;
        if age < AGE_YOUNG_MIN {
            Stage::Kitten
        } else if age < AGE_ADULT_MIN {
            Stage::Young
        } else {
            Stage::Adult
        }
    }

    pub fn mood(&self) -> Mood {
        let st = &self.active().stats;
        if self.active().sleeping != 0 {
            return Mood::Sleeping;
        }
        if self.sick(self.selected()) || st.health < 300 {
            return Mood::Sick;
        }
        let avg = (st.food as i32 + st.fun as i32 + st.energy as i32) / 3;
        if avg > 650 && st.fun > 500 {
            return Mood::Happy;
        }
        if avg < 350 || st.fun < 250 {
            return Mood::Sad;
        }
        Mood::Ok
    }

    pub fn attention(&self, cat: u8) -> Attention {
        let pet = &self.house.cats[cat as usize];
        if self.sick(cat) {
            return Attention::Sick;
        }
        if pet.stats.health < 300 {
            return Attention::LowHealth;
        }
        if pet.stats.food < 200 {
            return Attention::Hungry;
        }
        if pet.stats.energy < 150 && pet.sleeping == 0 {
            return Attention::Tired;
        }
        if pet.stats.fun < 200 {
            return Attention::Bored;
        }
        Attention::None
    }

    pub fn needs_attention(&self) -> bool {
        (0..self.count()).any(|cat| self.attention(cat) != Attention::None)
    }

    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.dirty = true;
    }

    pub fn save_if_due(&mut self) {
        if self.dirty && millis().wrapping_sub(self.last_save) >= SAVE_INTERVAL_MS {
            self.save();
        }
    }

    /// Arduino hands the copy to a saver task and reports success at once; this hands it
    /// to the caller through take_save.
    fn save(&mut self) -> bool {
        self.last_save = millis();
        self.dirty = false;
        if self.test_mode() {
            return true;
        }
        self.save_queued = true;
        true
    }

    /// Before a restart: queue unsaved changes.
    pub fn save_now(&mut self) {
        if self.dirty {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn love_controls_health_decay_and_recovery() {
        let mut pet = Pet::new();
        pet.house.care_drain = 2;
        pet.house.care_gain = 2;
        let mut cat = kitten();
        cat.sleeping = AWAKE;
        cat.stats = PetStats { food: 900, fun: 900, energy: 900, health: 500 };

        let mut neglected = cat;
        pet.simulate_minute(&mut neglected, 14);
        assert!(neglected.stats.health < 500);
        let mut neutral = cat;
        pet.simulate_minute(&mut neutral, 50);
        assert_eq!(neutral.stats.health, 500);
        pet.simulate_minute(&mut cat, 51);
        assert!(cat.stats.health > 500);
    }

    #[test]
    fn affection_and_play_rewards_are_independent() {
        let mut pet = Pet::new();
        pet.begin(None);
        pet.house.care_gain = 2;
        pet.house.care_drain = 2;
        pet.house.affection[0] = 10;
        pet.house.cats[0].stats.fun = 100;
        pet.house.cats[0].sleeping = AWAKE;
        crate::sys::advance(PET_COOLDOWN_MS);

        assert_eq!(pet.pet(), Reaction::Purr);
        assert_eq!(pet.affection(), 11);
        assert_eq!(pet.stats().fun, 100);
        crate::sys::advance(PET_COOLDOWN_MS);
        assert_eq!(pet.brush(), Reaction::Purr);
        pet.fulfill_wish(0);
        assert_eq!(pet.affection(), 14);
        assert_eq!(pet.stats().fun, 100);

        pet.toy_play();
        assert_eq!(pet.stats().fun, 100 + TOY_FUN as i16);
        assert_eq!(pet.affection(), 14);
        pet.house.cats[0].stats.energy = 0;
        assert_eq!(pet.play(0), Reaction::None);
        assert_eq!(pet.stats().fun, 100 + TOY_FUN as i16);
        assert_eq!(pet.play(1), Reaction::Play);
        assert_eq!(pet.stats().fun, 100 + TOY_FUN as i16 + (PLAY_FUN / 3) as i16);
        assert_eq!(pet.play(3), Reaction::Play);
        assert_eq!(pet.stats().fun, 100 + TOY_FUN as i16 + (PLAY_FUN / 3 + PLAY_FUN) as i16);
        assert_eq!(pet.affection(), 14);
    }

    #[test]
    fn minigame_rewards_play_but_normal_visits_do_not() {
        let mut pet = Pet::new();
        pet.begin(None);
        pet.house.care_gain = 2;
        pet.house.count = 2;
        pet.house.cats[1] = kitten();
        for cat in &mut pet.house.cats[..2] {
            cat.stats.fun = 100;
        }

        pet.finish_visit(1, Social::Play);
        assert_eq!(pet.stats_of(0).fun, 100);
        assert_eq!(pet.stats_of(1).fun, 100);
        pet.reward_duo_game(1);
        assert_eq!(pet.stats_of(0).fun, 100 + PLAY_FUN as i16);
        assert_eq!(pet.stats_of(1).fun, 100 + PLAY_FUN as i16);
    }
}
