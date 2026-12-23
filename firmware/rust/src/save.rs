//! Native household journal. Each record is published by its final word.

use crate::pet::{Household as Pets, Io, NAME_CAPACITY, PetStats, Saved};
use crate::ui::BacklightSettings;
#[cfg(target_os = "none")]
use esp_bootloader_esp_idf::partitions::{
    Error, FlashStorage, PartitionEntry, read_partition_table,
};

#[cfg(target_os = "none")]
const SECTOR: u32 = 4096;
#[cfg(target_os = "none")]
const SAVE_SECTORS: usize = 16;
pub const SIZE: usize = 2048;
const BODY: usize = SIZE - 4;
const CRC: usize = BODY - 4;
/// Offset of the daily life fields behind the Wi-Fi networks. Older records hold zeros there.
const LIFE: usize = 114 + 5 * 97;
const COMMITTED: [u8; 4] = *b"DONE";

#[derive(Clone, Copy)]
pub struct Household {
    pub house: Pets,
    pub backlight: BacklightSettings,
    pub clock_12h: bool,
    pub corners: Option<[(i16, i16); 4]>,
    pub wifi: WifiCredentials,
    pub networks: WifiNetworks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WifiCredentials {
    pub ssid: [u8; 32],
    pub ssid_len: u8,
    pub password: [u8; 63],
    pub password_len: u8,
    pub pair_token: [u8; 16],
}

impl Default for WifiCredentials {
    fn default() -> Self {
        Self {
            ssid: [0; 32],
            ssid_len: 0,
            password: [0; 63],
            password_len: 0,
            pair_token: [0; 16],
        }
    }
}

impl WifiCredentials {
    pub fn valid(self) -> bool {
        self.ssid_len <= 32 && self.password_len <= 63
    }

    pub fn is_set(self) -> bool {
        self.ssid_len != 0
    }

    pub fn from_form(form: &[u8], previous: Self) -> Option<Self> {
        fn hex(byte: u8) -> Option<u8> {
            match byte {
                b'0'..=b'9' => Some(byte - b'0'),
                b'a'..=b'f' => Some(byte - b'a' + 10),
                b'A'..=b'F' => Some(byte - b'A' + 10),
                _ => None,
            }
        }
        fn decode(input: &[u8], output: &mut [u8]) -> Option<usize> {
            let (mut src, mut dst) = (0, 0);
            while src < input.len() {
                if dst == output.len() {
                    return None;
                }
                output[dst] = match input[src] {
                    b'+' => b' ',
                    b'%' if src + 2 < input.len() => {
                        hex(input[src + 1])? * 16 + hex(input[src + 2])?
                    }
                    b'%' => return None,
                    byte => byte,
                };
                dst += 1;
                src += if input[src] == b'%' { 3 } else { 1 };
            }
            Some(dst)
        }

        let mut config = Self {
            pair_token: previous.pair_token,
            ..Self::default()
        };
        let mut got_ssid = false;
        for field in form.split(|&byte| byte == b'&') {
            let Some(eq) = field.iter().position(|&byte| byte == b'=') else {
                continue;
            };
            let (key, value) = (&field[..eq], &field[eq + 1..]);
            let (buffer, len) = match key {
                b"s" => (&mut config.ssid[..], &mut config.ssid_len),
                b"p" => (&mut config.password[..], &mut config.password_len),
                _ => continue,
            };
            let decoded = decode(value, buffer)?;
            *len = u8::try_from(decoded).ok()?;
            if key == b"s" {
                got_ssid = decoded != 0;
            }
        }
        (got_ssid && config.valid()).then_some(config)
    }
}

/// Most recently joined network first. Pair token belongs to device, not network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WifiNetworks {
    pub entries: [WifiCredentials; 5],
    pub count: u8,
}

impl WifiNetworks {
    pub fn remember(&mut self, joined: WifiCredentials) {
        if !joined.is_set() || !joined.valid() {
            return;
        }
        let mut joined = joined;
        joined.pair_token = [0; 16];
        let old = *self;
        self.entries[0] = joined;
        self.count = 1;
        for entry in old.entries[..old.count as usize].iter().copied() {
            if self.count as usize == self.entries.len() {
                break;
            }
            if entry.ssid_len != joined.ssid_len
                || entry.ssid[..entry.ssid_len as usize] != joined.ssid[..joined.ssid_len as usize]
            {
                self.entries[self.count as usize] = entry;
                self.count += 1;
            }
        }
    }

    pub fn strongest(&self, seen: impl Iterator<Item = ([u8; 32], u8, i8)>) -> usize {
        let mut chosen = 0;
        let mut best = i8::MIN;
        for (ssid, len, signal) in seen {
            for (index, entry) in self.entries[..self.count as usize].iter().enumerate() {
                if len == entry.ssid_len
                    && ssid[..len as usize] == entry.ssid[..entry.ssid_len as usize]
                    && signal > best
                {
                    chosen = index;
                    best = signal;
                }
            }
        }
        chosen
    }
}

pub struct Record {
    pub sequence: u32,
    pub household: Household,
}

struct Writer<'a>(&'a mut [u8]);
impl Io for Writer<'_> {
    fn u8(&mut self, value: &mut u8) {
        let (byte, rest) = core::mem::take(&mut self.0).split_first_mut().unwrap();
        *byte = *value;
        self.0 = rest;
    }
}

struct Reader<'a>(&'a [u8]);
impl Io for Reader<'_> {
    fn u8(&mut self, value: &mut u8) {
        let (byte, rest) = self.0.split_first().unwrap();
        *value = *byte;
        self.0 = rest;
    }
}

impl Record {
    #[inline(never)]
    pub fn encode(mut self) -> [u8; SIZE] {
        let mut bytes = [0; SIZE];
        bytes[..4].copy_from_slice(b"CAT5");
        bytes[4..8].copy_from_slice(&self.sequence.to_le_bytes());
        let Household {
            house,
            backlight,
            clock_12h,
            corners,
            wifi,
            networks,
        } = &mut self.household;
        bytes[8..14].copy_from_slice(&[
            backlight.day,
            backlight.night,
            backlight.start,
            backlight.end,
            backlight.enabled,
            u8::from(*clock_12h) | (u8::from(corners.is_some()) << 1),
        ]);
        if let Some(corners) = corners {
            for (pair, &(x, y)) in bytes[16..32]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(corners.iter())
            {
                pair[..2].copy_from_slice(&x.to_le_bytes());
                pair[2..].copy_from_slice(&y.to_le_bytes());
            }
        }
        let used = {
            let mut writer = Writer(&mut bytes[32..CRC]);
            house.io(&mut writer);
            CRC - 32 - writer.0.len()
        };
        let config = &mut bytes[32 + used..CRC];
        config[0] = wifi.ssid_len;
        config[1] = wifi.password_len;
        config[2..2 + wifi.ssid.len()].copy_from_slice(&wifi.ssid);
        config[34..34 + wifi.password.len()].copy_from_slice(&wifi.password);
        config[97..113].copy_from_slice(&wifi.pair_token);
        config[113] = networks.count;
        for (index, entry) in networks.entries.iter().enumerate() {
            let slot = &mut config[114 + index * 97..114 + (index + 1) * 97];
            slot[0] = entry.ssid_len;
            slot[1] = entry.password_len;
            slot[2..34].copy_from_slice(&entry.ssid);
            slot[34..97].copy_from_slice(&entry.password);
        }
        house.life.io(&mut Writer(&mut config[LIFE..]));
        let checksum = crc32(&bytes[..CRC]);
        bytes[CRC..BODY].copy_from_slice(&checksum.to_le_bytes());
        bytes[BODY..].copy_from_slice(&COMMITTED);
        bytes
    }

    #[cfg(not(target_os = "none"))] // the simulator and tests
    pub fn decode(bytes: &[u8; SIZE]) -> Option<Self> {
        Self::decode_payload(bytes, true)
    }

    fn decode_payload(bytes: &[u8], newest: bool) -> Option<Self> {
        let body = bytes.len() - 4;
        let crc = body - 4;
        let magic: &[u8] = if newest { b"CAT5" } else { b"CAT4" };
        if &bytes[..4] != magic
            || bytes[body..] != COMMITTED
            || crc32(&bytes[..crc]).to_le_bytes() != bytes[crc..body]
            || bytes[13] > 3
        {
            return None;
        }
        let backlight = BacklightSettings {
            day: bytes[8],
            night: bytes[9],
            start: bytes[10],
            end: bytes[11],
            enabled: bytes[12],
        };
        let mut house = Pets::default();
        let mut reader = Reader(&bytes[32..crc]);
        house.io(&mut reader);
        let used = crc - 32 - reader.0.len();
        let config = &bytes[32 + used..crc];
        let mut wifi = WifiCredentials {
            ssid_len: config[0],
            password_len: config[1],
            ..Default::default()
        };
        wifi.ssid.copy_from_slice(&config[2..34]);
        wifi.password.copy_from_slice(&config[34..97]);
        wifi.pair_token.copy_from_slice(&config[97..113]);
        let mut networks = WifiNetworks::default();
        if newest {
            networks.count = config[113];
            if networks.count > 5 {
                return None;
            }
            for (index, entry) in networks.entries.iter_mut().enumerate() {
                let slot = &config[114 + index * 97..114 + (index + 1) * 97];
                entry.ssid_len = slot[0];
                entry.password_len = slot[1];
                entry.ssid.copy_from_slice(&slot[2..34]);
                entry.password.copy_from_slice(&slot[34..97]);
                if !entry.valid() || (index < networks.count as usize && !entry.is_set()) {
                    return None;
                }
            }
            house.life.io(&mut Reader(&config[LIFE..]));
        } else if wifi.is_set() {
            networks.remember(wifi);
        }
        if !house.valid() || !backlight.valid() || !wifi.valid() {
            return None;
        }
        let corners = (bytes[13] & 2 != 0).then(|| {
            [16, 20, 24, 28].map(|i| {
                (
                    i16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()),
                    i16::from_le_bytes(bytes[i + 2..i + 4].try_into().unwrap()),
                )
            })
        });
        Some(Self {
            sequence: u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            household: Household {
                house,
                backlight,
                clock_12h: bytes[13] & 1 != 0,
                wifi,
                networks,
                corners,
            },
        })
    }

    fn decode_legacy(bytes: &[u8; 64]) -> Option<Self> {
        let int32 = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        if &bytes[..4] != b"CATR" || bytes[60..] != COMMITTED || crc32(&bytes[..56]) != int32(56) {
            return None;
        }
        let (care_drain, care_gain) = match bytes[4] {
            1 => (2, 3),
            2 | 3 => (bytes[18], bytes[19]),
            _ => return None,
        };
        let int16 = |i| i16::from_le_bytes(bytes[i..i + 2].try_into().unwrap());
        let [food, fun, energy, health] = [8, 10, 12, 14].map(int16);
        let love = bytes[6];
        let coins = u16::from_le_bytes(bytes[16..18].try_into().unwrap());
        let name: [u8; 12] = bytes[28..40].try_into().unwrap();
        let used = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        if [food, fun, energy, health]
            .iter()
            .any(|v| !(0..=1000).contains(v))
            || love > 100
            || coins > 9999
            || used == 0
            || !name[..used]
                .iter()
                .all(|b| b.is_ascii_alphabetic() || *b == b' ')
            || name[used..].iter().any(|&b| b != 0)
        {
            return None;
        }
        if bytes[5] > 3 || care_drain > 4 || care_gain > 4 {
            return None;
        }
        let (corners, backlight, clock_12h) = if bytes[4] == 3 {
            if bytes[7] & !7 != 0 {
                return None;
            }
            let backlight = BacklightSettings {
                day: bytes[52],
                night: bytes[53],
                start: bytes[54],
                end: bytes[55],
                enabled: (bytes[7] >> 1) & 1,
            };
            if !backlight.valid() {
                return None;
            }
            let corners = (bytes[7] & 1 != 0).then(|| {
                [40, 43, 46, 49].map(|i| {
                    let pair = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], 0]);
                    ((pair & 4095) as i16, (pair >> 12) as i16)
                })
            });
            (corners, backlight, bytes[7] & 4 != 0)
        } else {
            let corners = match bytes[7] {
                0 => None,
                1 => {
                    let corners = [40, 44, 48, 52].map(|i| (int16(i), int16(i + 2)));
                    if corners
                        .iter()
                        .any(|&(x, y)| !(0..=4095).contains(&x) || !(0..=4095).contains(&y))
                    {
                        return None;
                    }
                    Some(corners)
                }
                _ => return None,
            };
            (corners, BacklightSettings::default(), false)
        };
        let mut pet = crate::pet::Pet::new();
        pet.begin(None);
        let mut house = pet.house;
        house.names[0].copy_from_slice(&name[..NAME_CAPACITY]);
        house.names[0][NAME_CAPACITY - 1] = 0;
        house.affection[0] = love;
        house.coins = coins;
        house.care_drain = care_drain;
        house.care_gain = care_gain;
        house.profile_ready = true;
        house.care_minute = int32(20).saturating_add(1);
        house.next_illness[0] += int32(20);
        house.cats[0] = Saved {
            sleeping: bytes[5],
            age_minutes: int32(20),
            stats: PetStats {
                food,
                fun,
                energy,
                health,
            },
        };
        Some(Self {
            sequence: int32(24),
            household: Household {
                house,
                corners,
                backlight,
                clock_12h,
                wifi: WifiCredentials::default(),
                networks: WifiNetworks::default(),
            },
        })
    }
}

fn newer(sequence: u32, previous: u32) -> bool {
    (sequence.wrapping_sub(previous) as i32) > 0
}

#[inline(never)]
fn decode_any(record: &[u8]) -> Option<Record> {
    match record.len() {
        SIZE => Record::decode_payload(record, true),
        1024 => Record::decode_payload(record, false),
        _ => Record::decode_legacy(record.try_into().ok()?),
    }
}

/// Decodes only to check a record: two households at once do not fit on the board's stack.
#[inline(never)]
fn sequence_of(record: &[u8]) -> Option<u32> {
    decode_any(record).map(|record| record.sequence)
}

/// Newest record in a block with its sequence number, and how many are damaged.
fn scan_block(bytes: &[u8; SIZE]) -> (Option<(u32, &[u8])>, u32) {
    if &bytes[..4] == b"CAT5" {
        let sequence = sequence_of(bytes);
        return (
            sequence.map(|sequence| (sequence, &bytes[..])),
            u32::from(sequence.is_none()),
        );
    }

    // Old 1 KiB records can occupy either half of this 2 KiB block.
    let mut newest: Option<(u32, &[u8])> = None;
    let mut damaged = 0;
    for half in bytes.as_chunks::<1024>().0 {
        let size = if &half[..4] == b"CAT4" { 1024 } else { 64 };
        for record in half.chunks_exact(size) {
            if record.iter().all(|&byte| byte == 0xff) {
                continue;
            }
            match sequence_of(record) {
                Some(sequence) if newest.is_none_or(|(previous, _)| newer(sequence, previous)) => {
                    newest = Some((sequence, record));
                }
                Some(_) => {}
                None => damaged += 1,
            }
        }
    }
    (newest, damaged)
}

#[inline(never)]
fn load(bytes: &[u8; SIZE]) -> Option<Household> {
    decode_any(scan_block(bytes).0?.1).map(|record| record.household)
}

#[cfg(target_os = "none")]
pub struct Journal {
    flash: FlashStorage<'static>,
    partition: PartitionEntry,
    last: Option<(u32, u32)>,
    next: [u32; SAVE_SECTORS],
}

#[cfg(target_os = "none")]
impl Journal {
    #[inline(never)]
    pub fn open(mut flash: FlashStorage<'static>) -> Result<(Self, Option<Household>, u32), Error> {
        // Four 32-byte entries and terminator fit in first 256 bytes.
        let mut table_buf = [0; 256];
        let table = read_partition_table(&mut flash, &mut table_buf)?;
        let partition = table
            .iter()
            .find(|p| {
                p.label_as_str() == "cat_save"
                    && p.raw_type() == 0x40
                    && p.raw_subtype() == 0
                    && p.len() == SAVE_SECTORS as u32 * SECTOR
                    && p.offset().is_multiple_of(SECTOR)
            })
            .ok_or(Error::Invalid)?;
        let mut journal = Self {
            flash,
            partition,
            last: None,
            next: core::array::from_fn(|sector| sector as u32 * SECTOR),
        };
        let mut damaged = 0;
        let mut bytes = [0; SIZE];
        let mut region = partition.as_flash_region(&mut journal.flash)?;
        for offset in (0..partition.len()).step_by(SIZE) {
            region.read(offset, &mut bytes)?;
            if bytes.iter().all(|&v| v == 0xff) {
                continue;
            }

            journal.next[(offset / SECTOR) as usize] = offset + SIZE as u32;
            let (newest, unreadable) = scan_block(&bytes);
            damaged += unreadable;
            if let Some((sequence, _)) = newest
                && journal
                    .last
                    .is_none_or(|(previous, _)| newer(sequence, previous))
            {
                journal.last = Some((sequence, offset));
            }
        }
        if let Some((_, offset)) = journal.last {
            region.read(offset, &mut bytes)?;
        }
        let selected = load(&bytes);
        Ok((journal, selected, damaged))
    }

    pub fn recovery_writer<'a>(
        &'a mut self,
        length: u32,
        first: &'a mut [u8; crate::ota::CHUNK],
    ) -> Result<crate::ota::ImageWriter<'a, 'static>, Error> {
        crate::ota::ImageWriter::begin(
            &mut self.flash,
            esp_bootloader_esp_idf::partitions::AppPartitionSubType::Ota1,
            length,
            first,
        )
    }

    pub fn boot_recovery(&mut self) -> Result<(), Error> {
        crate::ota::boot_recovery(&mut self.flash)
    }

    #[inline(never)]
    pub fn save(&mut self, household: Household) -> Result<u32, Error> {
        let (sequence, previous_sector) = self.last.map_or((0, None), |(sequence, address)| {
            (sequence.wrapping_add(1), Some((address / SECTOR) as usize))
        });
        let sector = match previous_sector {
            Some(sector) if self.next[sector] < (sector as u32 + 1) * SECTOR => sector,
            Some(sector) => (sector + 1) % SAVE_SECTORS,
            None => self
                .next
                .iter()
                .position(|&next| next < SAVE_SECTORS as u32 * SECTOR)
                .unwrap_or(0),
        };
        let mut region = self.partition.as_flash_region(&mut self.flash)?;
        if self.next[sector] >= (sector as u32 + 1) * SECTOR {
            let start = sector as u32 * SECTOR;
            region.erase(start, start + SECTOR)?;
            self.next[sector] = start;
        }

        let offset = self.next[sector];
        // A failed write can still program some bits. Never reuse that slot.
        self.next[sector] += SIZE as u32;
        let bytes = Record {
            sequence,
            household,
        }
        .encode();
        region.write(offset, &bytes[..BODY])?;
        region.write(offset + BODY as u32, &bytes[BODY..])?;
        let mut check = [0; SIZE];
        region.read(offset, &mut check)?;
        if check != bytes {
            return Err(Error::Invalid);
        }
        self.last = Some((sequence, offset));
        Ok(sequence)
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{Gender, Pet};

    #[test]
    fn wifi_networks_keep_five_recent_unique_ssids_and_pick_strongest() {
        let mut networks = WifiNetworks::default();
        for name in *b"ABCDEF" {
            let mut entry = WifiCredentials::default();
            entry.ssid[0] = name;
            entry.ssid_len = 1;
            networks.remember(entry);
        }
        assert_eq!(networks.count, 5);
        assert_eq!(
            networks.entries.map(|entry| entry.ssid[0]),
            [b'F', b'E', b'D', b'C', b'B']
        );
        let mut changed = networks.entries[2];
        changed.password[..3].copy_from_slice(b"new");
        changed.password_len = 3;
        networks.remember(changed);
        assert_eq!(
            networks.entries.map(|entry| entry.ssid[0]),
            [b'D', b'F', b'E', b'C', b'B']
        );
        assert_eq!(networks.entries[0].password_len, 3);
        let seen = [(b'E', -70), (b'B', -40), (b'X', -10)]
            .into_iter()
            .map(|(name, signal)| {
                let mut ssid = [0; 32];
                ssid[0] = name;
                (ssid, 1, signal)
            });
        assert_eq!(networks.strongest(seen), 4);
        assert_eq!(networks.strongest(core::iter::empty()), 0);
    }

    #[test]
    fn wifi_setup_form_decodes_values_and_keeps_pair_token() {
        let saved = WifiCredentials {
            pair_token: *b"0123456789abcdef",
            ..Default::default()
        };
        let config = WifiCredentials::from_form(b"s=Home+Network&p=p%40ss%26word", saved).unwrap();
        assert_eq!(&config.ssid[..config.ssid_len as usize], b"Home Network");
        assert_eq!(
            &config.password[..config.password_len as usize],
            b"p@ss&word"
        );
        assert_eq!(config.pair_token, saved.pair_token);
        assert!(WifiCredentials::from_form(b"s=Home&p=bad%Q0", saved).is_none());
        assert!(WifiCredentials::from_form(b"s=", saved).is_none());
    }

    #[test]
    fn household_round_trip_and_commit_boundary() {
        let mut pet = Pet::new();
        pet.begin(None);
        pet.house.count = 3;
        pet.house.selected = 2;
        pet.house.coins = 1234;
        pet.house.names[2] = *b"Miso\0\0\0\0\0\0\0";
        pet.house.genders[2] = Gender::Male;
        pet.house.bonds[1][2] = -17;
        pet.house.fathers[2] = 1;
        pet.house.sick_since[2] = 300;
        pet.house.extra_owned[1] = 3;
        pet.house.extra_x[1][1] = 188;
        pet.house.last_utc_minute = 28_000_100;
        pet.house.life.streak = 9;
        pet.house.life.finds = 0x80_0001;
        pet.house.life.cats[7].worn = 0x880;
        pet.house.life.cats[7].cone_until = 20_000;
        pet.house.life.best = [1, 2, 3, 4, 5, 255];
        pet.house.life.toy_open = 9;
        pet.house.life.toy_stars[5] = 0xc0;
        let mut wifi = WifiCredentials::default();
        wifi.ssid[..5].copy_from_slice(b"Home5");
        wifi.ssid_len = 5;
        wifi.password[..8].copy_from_slice(b"secretpw");
        wifi.password_len = 8;
        let mut networks = WifiNetworks::default();
        networks.remember(wifi);
        let mut second = wifi;
        second.ssid[..5].copy_from_slice(b"Other");
        networks.remember(second);
        let bytes = Record {
            sequence: u32::MAX,
            household: Household {
                house: pet.house,
                backlight: BacklightSettings::default(),
                clock_12h: true,
                corners: Some([(350, 3830), (3700, 3830), (350, 360), (3700, 360)]),
                wifi,
                networks,
            },
        }
        .encode();
        let record = Record::decode(&bytes).unwrap();
        assert_eq!(record.sequence, u32::MAX);
        assert_eq!(record.household.house, pet.house);
        assert_eq!(record.household.wifi, wifi);
        assert_eq!(record.household.networks, networks);
        let saved = record.household;
        assert_eq!(record.encode(), bytes);
        let mut replacement = bytes;
        replacement[4..8].copy_from_slice(&0u32.to_le_bytes());
        let checksum = crc32(&replacement[..CRC]);
        replacement[CRC..BODY].copy_from_slice(&checksum.to_le_bytes());
        for cut in 0..SIZE {
            let mut interrupted = [0xff; SIZE];
            interrupted[..cut].copy_from_slice(&replacement[..cut]);
            assert!(scan_block(&interrupted).0.is_none(), "cut {cut}");
            assert_eq!(scan_block(&bytes).0.unwrap().0, u32::MAX);
        }
        let newest = scan_block(&replacement).0.unwrap();
        assert!(newer(newest.0, u32::MAX));
        let mut corrupt = bytes;
        corrupt[64] ^= 1;
        assert!(Record::decode(&corrupt).is_none());

        // Firmware before `Life` left its bytes zero.
        let expected = crate::pet::Household {
            life: Default::default(),
            ..pet.house
        };
        let before = Record {
            sequence: 1,
            household: Household {
                house: expected,
                ..saved
            },
        }
        .encode();
        let end = CRC
            - before[..CRC]
                .iter()
                .rev()
                .take_while(|&&byte| byte == 0)
                .count();
        assert!(end < bytes[..CRC].iter().rposition(|&byte| byte != 0).unwrap());
        assert_eq!(Record::decode(&before).unwrap().household.house, expected);

        // CAT4 used same household and first credential fields in 1 KiB blocks.
        let mut old = [0xff; SIZE];
        old[..1024].copy_from_slice(&bytes[..1024]);
        old[..4].copy_from_slice(b"CAT4");
        let old_crc = crc32(&old[..1016]);
        old[1016..1020].copy_from_slice(&old_crc.to_le_bytes());
        old[1020..1024].copy_from_slice(&COMMITTED);
        let migrated = load(&old).unwrap();
        assert_eq!(migrated.house, expected);
        assert_eq!(migrated.networks.count, 1);
        assert_eq!(migrated.networks.entries[0], wifi);
    }

    #[test]
    fn legacy_profile_keeps_stats_care_clock_and_touch() {
        let mut bytes = [0; 64];
        bytes[..4].copy_from_slice(b"CATR");
        bytes[4] = 3;
        bytes[5] = 2;
        bytes[6] = 95;
        bytes[7] = 7;
        for (i, value) in [918u16, 701, 330, 1000, 84].into_iter().enumerate() {
            bytes[8 + 2 * i..10 + 2 * i].copy_from_slice(&value.to_le_bytes());
        }
        bytes[18..20].copy_from_slice(&[4, 1]);
        bytes[20..24].copy_from_slice(&123u32.to_le_bytes());
        bytes[24..28].copy_from_slice(&8u32.to_le_bytes());
        bytes[28..32].copy_from_slice(b"MISO");
        bytes[40..43].copy_from_slice(&[0x34, 0x12, 0xab]);
        bytes[52..56].copy_from_slice(&[85, 10, 47, 0]);
        let checksum = crc32(&bytes[..56]);
        bytes[56..60].copy_from_slice(&checksum.to_le_bytes());
        bytes[60..].copy_from_slice(&COMMITTED);
        let mut block = [0xff; SIZE];
        block[64..128].copy_from_slice(&bytes);
        block[128..192].copy_from_slice(&bytes);
        block[188] = 0xff; // The next legacy record lost power before commit.
        let (record, damaged) = scan_block(&block);
        assert_eq!(damaged, 1);
        assert_eq!(record.unwrap().0, 8);
        let saved = load(&block).unwrap();
        assert!(saved.house.profile_ready);
        assert_eq!(&saved.house.names[0][..4], b"MISO");
        assert_eq!(saved.house.cats[0].stats.food, 918);
        assert_eq!(saved.house.cats[0].sleeping, 2);
        assert_eq!(saved.house.cats[0].age_minutes, 123);
        assert_eq!(saved.house.coins, 84);
        assert_eq!(saved.house.affection[0], 95);
        assert_eq!((saved.house.care_drain, saved.house.care_gain), (4, 1));
        assert_eq!(saved.backlight.day, 85);
        assert_eq!(saved.backlight.end, 0);
        assert!(saved.clock_12h);
        assert_eq!(saved.corners.unwrap()[0], (0x234, 0xab1));
    }
}
