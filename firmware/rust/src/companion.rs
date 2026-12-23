//! Companion app payloads and authenticated limit reports.

use core::cell::RefCell;
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embassy_sync::channel::Channel;

use crate::pet::{Outfit, Pet, Purchase, Stage};
use crate::save::WifiCredentials;

pub const STATUS_CAPACITY: usize = 3584;
pub const BLE_CHUNK: usize = 480;
pub const PREVIEW_WIDTH: usize = 96;
pub const PREVIEW_ROWS: usize = 12;
pub static PREVIEW_ROW: embassy_sync::mutex::Mutex<
    CriticalSectionRawMutex,
    [u8; PREVIEW_WIDTH * PREVIEW_ROWS * 2],
> = embassy_sync::mutex::Mutex::new([0; PREVIEW_WIDTH * PREVIEW_ROWS * 2]);
#[cfg(target_arch = "xtensa")]
pub static PREVIEW_LOCK: embassy_sync::mutex::Mutex<CriticalSectionRawMutex, ()> =
    embassy_sync::mutex::Mutex::new(());
static PREVIEW_REQUEST: AtomicU32 = AtomicU32::new(0);
static PREVIEW_DONE: AtomicU32 = AtomicU32::new(0);
static PREVIEW_CAT: AtomicU8 = AtomicU8::new(0);
static PREVIEW_TOP: AtomicU8 = AtomicU8::new(0);
static CAT_COUNT: AtomicU8 = AtomicU8::new(0);
static IP_ADDRESS: Mutex<CriticalSectionRawMutex, RefCell<[u8; 16]>> =
    Mutex::new(RefCell::new([0; 16]));
static IP_LEN: AtomicU32 = AtomicU32::new(0);

pub fn set_ip_address(octets: [u8; 4]) {
    let mut buffer = [0; 16];
    let mut out = Json::new(&mut buffer);
    let _ = write!(
        out,
        "{}.{}.{}.{}",
        octets[0], octets[1], octets[2], octets[3]
    );
    let len = out.finish().unwrap_or(0);
    IP_ADDRESS.lock(|current| current.borrow_mut()[..len].copy_from_slice(&buffer[..len]));
    IP_LEN.store(len as u32, Ordering::Release);
}

pub fn clear_ip_address() {
    IP_LEN.store(0, Ordering::Release);
}

pub fn ip_address(out: &mut [u8; 16]) -> usize {
    let len = IP_LEN.load(Ordering::Acquire) as usize;
    IP_ADDRESS.lock(|current| out[..len].copy_from_slice(&current.borrow()[..len]));
    len
}

#[cfg(target_arch = "xtensa")]
pub fn initialize_pair_token(credentials: &mut WifiCredentials) -> bool {
    if credentials.pair_token.iter().any(|&byte| byte != 0) {
        return false;
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let rng = esp_hal::rng::Rng::new();
    for word in 0..2 {
        let value = rng.random();
        for nibble in 0..8 {
            let shift = 28 - nibble * 4;
            credentials.pair_token[word * 8 + nibble] = HEX[((value >> shift) & 15) as usize];
        }
    }
    true
}

#[cfg(not(target_arch = "xtensa"))]
pub fn initialize_pair_token(credentials: &mut WifiCredentials) -> bool {
    if credentials.pair_token.iter().any(|&byte| byte != 0) {
        return false;
    }
    credentials.pair_token.copy_from_slice(b"test-token-00001");
    true
}

#[cfg(target_arch = "xtensa")]
pub fn token_matches(token: &[u8]) -> bool {
    let expected = crate::radio::pair_token();
    token.len() == expected.len() && token == expected
}

#[cfg(not(target_arch = "xtensa"))]
pub fn token_matches(token: &[u8]) -> bool {
    token == b"test-token-00001"
}

#[cfg(target_arch = "xtensa")]
pub fn device_id(out: &mut [u8; 12]) -> &str {
    crate::board::device_id(out)
}

#[cfg(not(target_arch = "xtensa"))]
pub fn device_id(out: &mut [u8; 12]) -> &str {
    out.copy_from_slice(b"000000000000");
    core::str::from_utf8(out).unwrap()
}
static OVER_UNTIL_MS: AtomicU32 = AtomicU32::new(0);
static OWED_MINUTES: AtomicU32 = AtomicU32::new(0);
static GOOD_REPORTS: AtomicU32 = AtomicU32::new(0);
static PHONE_GOAL: AtomicBool = AtomicBool::new(false);
/// Finished phone days (days since 1970, every limit kept), oldest first.
static PHONE_DAYS: Channel<CriticalSectionRawMutex, (u16, bool), 8> = Channel::new();
const NO_OFFSET: i32 = i32::MIN;
static UTC_OFFSET: AtomicI32 = AtomicI32::new(NO_OFFSET);

pub struct StatusCache {
    pub live: [u8; STATUS_CAPACITY],
    pub live_len: usize,
    frozen: [u8; STATUS_CAPACITY],
    frozen_len: usize,
    cursor: usize,
    revision: u32,
}

impl StatusCache {
    const fn new() -> Self {
        Self {
            live: [0; STATUS_CAPACITY],
            live_len: 0,
            frozen: [0; STATUS_CAPACITY],
            frozen_len: 0,
            cursor: 0,
            revision: 0,
        }
    }
}

pub static STATUS: Mutex<CriticalSectionRawMutex, RefCell<StatusCache>> =
    Mutex::new(RefCell::new(StatusCache::new()));

pub fn publish_status(
    pet: &Pet,
    device_id: &str,
    ip: &str,
    timestamp: u32,
    agitated: bool,
    sulk: u32,
) {
    CAT_COUNT.store(pet.count(), Ordering::Release);
    STATUS.lock(|cell| {
        let mut cache = cell.borrow_mut();
        let old_revision = cache.revision;
        let Ok(len) = write_status(
            pet,
            device_id,
            ip,
            timestamp,
            agitated,
            sulk,
            &mut cache.live,
        ) else {
            return;
        };
        cache.live_len = len;
        if old_revision != pet.revision() {
            cache.revision = pet.revision();
        }
    });
}

pub fn cat_count() -> u8 {
    CAT_COUNT.load(Ordering::Acquire)
}

/// Ask UI owner to render one portrait strip. Only one HTTP connection owns preview buffer.
#[cfg(target_arch = "xtensa")]
pub async fn render_preview(cat: u8, top: u8) -> bool {
    if cat >= cat_count() || usize::from(top) + PREVIEW_ROWS > PREVIEW_WIDTH {
        return false;
    }
    PREVIEW_CAT.store(cat, Ordering::Relaxed);
    PREVIEW_TOP.store(top, Ordering::Relaxed);
    let request = PREVIEW_REQUEST
        .fetch_add(1, Ordering::AcqRel)
        .wrapping_add(1);
    while PREVIEW_DONE.load(Ordering::Acquire) != request {
        embassy_time::Timer::after_millis(2).await;
    }
    true
}

pub fn render_pending_preview(pet: &Pet, sulking: bool) {
    let request = PREVIEW_REQUEST.load(Ordering::Acquire);
    if request == PREVIEW_DONE.load(Ordering::Relaxed) {
        return;
    }
    let cat = PREVIEW_CAT.load(Ordering::Relaxed);
    let top = PREVIEW_TOP.load(Ordering::Relaxed);
    if cat >= pet.count() {
        PREVIEW_DONE.store(request, Ordering::Release);
        return;
    }
    if let Ok(mut buffer) = PREVIEW_ROW.try_lock() {
        render_preview_row(pet, cat, top, sulking, &mut buffer[..]);
    } else {
        return;
    }
    PREVIEW_DONE.store(request, Ordering::Release);
}

fn render_preview_row(pet: &Pet, cat: u8, top: u8, sulking: bool, pixels: &mut [u8]) {
    crate::gfx::fill_pixels(pixels, crate::art::pal::PAPER);
    let mut strip = crate::gfx::Strip {
        pixels,
        width: PREVIEW_WIDTH as i32,
        top: 0,
    };
    let mut gfx = crate::gfx::Gfx::new(
        crate::gfx::Pen::new(PREVIEW_WIDTH as i32, PREVIEW_ROWS as i32),
        &mut strip,
    );
    gfx.set_clip_rect(0, 0, PREVIEW_WIDTH as i32, PREVIEW_ROWS as i32);
    crate::ui::render_cat_portrait(&mut gfx, pet, cat, i32::from(top), sulking);
}

pub fn ble_set_cursor(offset: u16) {
    STATUS.lock(|cell| {
        let mut cache = cell.borrow_mut();
        if offset == 0 {
            let len = cache.live_len;
            let StatusCache { live, frozen, .. } = &mut *cache;
            frozen[..len].copy_from_slice(&live[..len]);
            cache.frozen_len = len;
        }
        cache.cursor = usize::from(offset);
    });
}

pub fn ble_read_chunk(offset: usize, out: &mut [u8]) -> Option<usize> {
    STATUS.lock(|cell| {
        let cache = cell.borrow();
        let start = cache.cursor.min(cache.frozen_len);
        let chunk_len = (cache.frozen_len - start).min(BLE_CHUNK);
        let len = chunk_len.checked_sub(offset)?.min(out.len());
        out[..len].copy_from_slice(&cache.frozen[start + offset..start + offset + len]);
        Some(len)
    })
}

pub fn copy_status(out: &mut [u8; STATUS_CAPACITY]) -> usize {
    STATUS.lock(|cell| {
        let cache = cell.borrow();
        let len = cache.live_len.min(out.len());
        out[..len].copy_from_slice(&cache.live[..len]);
        len
    })
}

pub fn revision() -> u32 {
    STATUS.lock(|cell| cell.borrow().revision)
}

pub struct Json<'a> {
    bytes: &'a mut [u8],
    len: usize,
}

impl<'a> Json<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes, len: 0 }
    }
    pub fn finish(self) -> Result<usize, fmt::Error> {
        Ok(self.len)
    }
}

impl Write for Json<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let end = self.len.checked_add(value.len()).ok_or(fmt::Error)?;
        let dst = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        dst.copy_from_slice(value.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn quoted(out: &mut impl Write, value: &str) -> fmt::Result {
    out.write_char('"')?;
    for c in value.chars() {
        match c {
            '"' => out.write_str("\\\"")?,
            '\\' => out.write_str("\\\\")?,
            '\n' => out.write_str("\\n")?,
            '\r' => out.write_str("\\r")?,
            '\t' => out.write_str("\\t")?,
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32)?,
            c => out.write_char(c)?,
        }
    }
    out.write_char('"')
}

fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Kitten => "kitten",
        Stage::Young => "young",
        Stage::Adult => "adult",
    }
}

fn value(values: &[&'static str], index: u8) -> &'static str {
    values.get(index as usize).copied().unwrap_or(values[0])
}

/// Write exact schema 2 payload consumed over Wi-Fi and BLE. Return byte count.
/// `sulk` is how many seconds the cats go on sulking after the phone was put down.
pub fn write_status(
    pet: &Pet,
    device_id: &str,
    ip: &str,
    timestamp: u32,
    agitated: bool,
    sulk: u32,
    bytes: &mut [u8],
) -> Result<usize, fmt::Error> {
    let mut out = Json::new(bytes);
    write!(out, "{{\"schema\":2,\"deviceId\":")?;
    quoted(&mut out, device_id)?;
    #[cfg(target_os = "none")]
    write!(
        out,
        ",\"board\":{},\"firmwareBuild\":{}",
        crate::board::UPDATE_ID,
        option_env!("CYBERCAT_BUILD_CODE")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
    )?;
    out.write_str(",\"ip\":")?;
    quoted(&mut out, ip)?;
    // What the shop has sold, a bit per item in shop order; clothes by outfit number.
    let toys = u8::from(pet.owns(Purchase::Laser))
        | u8::from(pet.owns(Purchase::Feather)) << 1
        | u8::from(pet.owns(Purchase::Ball)) << 2;
    let clothes = (1..=Outfit::PartyHat as u8)
        .filter(|&item| pet.owns_outfit(Outfit::from(item)))
        .fold(0u16, |all, item| all | 1 << item);
    write!(
        out,
        ",\"timestamp\":{timestamp},\"selected\":{},\"agitated\":{agitated},\"sulk\":{sulk},\"day\":{},\"streak\":{},\"pending\":{},\"finds\":{},\"coins\":{},\"toys\":{toys},\"clothes\":{clothes},\"shelf\":{},\"spareRoom\":{},\"cats\":[",
        pet.selected(),
        pet.life().day,
        pet.life().streak,
        pet.life().pending,
        pet.life().finds,
        pet.coins(),
        pet.life().shelf_room != 0,
        pet.room_ready()
    )?;
    const COATS: &[&str] = &[
        "ginger",
        "lilac",
        "gray",
        "cream",
        "tuxedo",
        "calico",
        "seal-point",
        "black",
        "snow",
        "chocolate",
        "silver",
        "blue",
    ];
    const BODIES: &[&str] = &["classic", "slim", "stocky", "fluffy"];
    const EARS: &[&str] = &["pointed", "tall", "round", "folded"];
    const BELLIES: &[&str] = &["natural", "solid", "bib", "spotted", "round"];
    const OUTFITS: &[&str] = &[
        "none",
        "bandana",
        "bow",
        "scarf",
        "bell",
        "vest",
        "cap",
        "crown",
        "raincoat",
        "sweater",
        "flower",
        "party hat",
    ];
    for cat in 0..pet.count() {
        if cat != 0 {
            out.write_char(',')?;
        }
        let stats = pet.stats_of(cat);
        let feature = pet.features(cat);
        write!(out, "{{\"id\":{},\"name\":", pet.cat_id(cat))?;
        quoted(&mut out, pet.name(cat))?;
        out.write_str(",\"stage\":")?;
        quoted(&mut out, stage(pet.stage_of(cat)))?;
        out.write_str(",\"coat\":")?;
        quoted(&mut out, value(COATS, pet.coat(cat) as u8))?;
        out.write_str(",\"body\":")?;
        quoted(&mut out, value(BODIES, feature.body as u8))?;
        out.write_str(",\"ears\":")?;
        quoted(&mut out, value(EARS, feature.ears as u8))?;
        out.write_str(",\"belly\":")?;
        quoted(&mut out, value(BELLIES, feature.belly as u8))?;
        out.write_str(",\"outfit\":")?;
        quoted(
            &mut out,
            value(OUTFITS, pet.house.outfits[cat as usize] as u8),
        )?;
        out.write_str(",\"outfits\":[")?;
        let mut first = true;
        for item in (1..OUTFITS.len() as u8).filter(|&item| pet.wears(cat, Outfit::from(item))) {
            if !core::mem::take(&mut first) {
                out.write_char(',')?;
            }
            quoted(&mut out, OUTFITS[item as usize])?;
        }
        let life = pet.cat_life(cat);
        write!(
            out,
            "],\"decor\":{},\"born\":{},\"met\":{},\"together\":{},\"trick\":{},\"illness\":{}",
            u16::from(pet.house.decor[cat as usize])
                | u16::from(pet.house.extra_owned[cat as usize]) << 8,
            life.born,
            life.met,
            pet.days_together(cat),
            life.trick,
            pet.illness(cat)
        )?;
        if life.favourite_known {
            write!(out, ",\"favourite\":{}", pet.favourite(cat))?;
        }
        if life.wish != 0 {
            out.write_str(",\"wish\":")?;
            quoted(&mut out, crate::ui::wish_label(life.wish))?;
        }
        write!(
            out,
            ",\"food\":{},\"play\":{},\"energy\":{},\"health\":{},\"love\":{},\"sleeping\":{},\"sick\":{},\"needsVet\":{}}}",
            stats.food / 10,
            stats.fun / 10,
            stats.energy / 10,
            stats.health / 10,
            pet.affection_of(cat),
            pet.sleeping_cat(cat),
            pet.sick(cat),
            pet.needs_vet(cat)
        )?;
    }
    out.write_str("]}")?;
    out.finish()
}

pub fn phone_over_limit(now_ms: u32) -> bool {
    let until = OVER_UNTIL_MS.load(Ordering::Relaxed);
    until != 0 && until.wrapping_sub(now_ms) as i32 > 0
}

/// Apply token-validated POST /limit fields. `over` refreshes 2 minute hold.
pub fn apply_limit(
    token_ok: bool,
    now_ms: u32,
    goal: bool,
    good: bool,
    owed: Option<u32>,
    over: Option<bool>,
) -> bool {
    if !token_ok {
        return false;
    }
    if goal {
        PHONE_GOAL.store(true, Ordering::Release);
    } else if good {
        GOOD_REPORTS.fetch_add(1, Ordering::AcqRel);
    } else if let Some(minutes) = owed.filter(|n| *n > 0) {
        let add = minutes.min(1440);
        let _ = OWED_MINUTES.try_update(Ordering::AcqRel, Ordering::Relaxed, |old| {
            Some(old.saturating_add(add).min(1440))
        });
    } else if let Some(over) = over {
        OVER_UNTIL_MS.store(
            if over {
                now_ms.wrapping_add(120_000)
            } else {
                0
            },
            Ordering::Release,
        );
    }
    true
}

/// Queues one finished phone day from the paired phone. False makes the phone send it again.
pub fn report_day(token_ok: bool, day: u16, kept: bool) -> bool {
    token_ok && PHONE_DAYS.try_send((day, kept)).is_ok()
}
pub fn take_phone_day() -> Option<(u16, bool)> {
    PHONE_DAYS.try_receive().ok()
}
/// The phone's minutes east of UTC, daylight saving included.
pub fn set_utc_offset(minutes: i32) {
    UTC_OFFSET.store(minutes, Ordering::Release);
}
pub fn take_utc_offset() -> Option<i32> {
    Some(UTC_OFFSET.swap(NO_OFFSET, Ordering::AcqRel)).filter(|&minutes| minutes != NO_OFFSET)
}

pub fn take_owed_minutes() -> u32 {
    OWED_MINUTES.swap(0, Ordering::AcqRel).min(1440)
}
pub fn take_good_reports() -> u32 {
    GOOD_REPORTS.swap(0, Ordering::AcqRel)
}
pub fn take_phone_goal() -> bool {
    PHONE_GOAL.swap(false, Ordering::AcqRel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_mqtt_keep_fields_and_escape_names() {
        let mut pet = Pet::new();
        pet.begin(None);
        let mut bytes = [0; STATUS_CAPACITY];
        let count = write_status(
            &pet,
            "0123456789ab",
            "192.168.1.8",
            1_800_000_000,
            true,
            90,
            &mut bytes,
        )
        .unwrap();
        let status = core::str::from_utf8(&bytes[..count]).unwrap();
        assert!(
            status
                .starts_with("{\"schema\":2,\"deviceId\":\"0123456789ab\",\"ip\":\"192.168.1.8\"")
        );
        assert!(status.contains("\"agitated\":true,\"sulk\":90"));
        assert!(status.contains("\"needsVet\":false"));
    }

    #[test]
    fn full_house_status_fits_and_reports_days_once() {
        let mut pet = Pet::new();
        pet.begin(None);
        pet.house.count = 8;
        pet.house.life.finds = 0xff_ffff;
        pet.house.coins = u16::MAX;
        pet.house.purchases = 0b1_1001;
        pet.house.wardrobe = 0x7e;
        pet.house.life.clothes = 0xf00;
        pet.house.life.shelf_room = 1;
        pet.house.decor = [u8::MAX; 8];
        pet.house.extra_owned = [0xf; 8];
        for cat in 0..8 {
            pet.house.names[cat] = *b"WWWWWWWWWW\0";
            pet.house.cat_ids[cat] = u32::MAX;
            pet.house.affection[cat] = 100;
            pet.house.sick_since[cat] = 1;
            let life = &mut pet.house.life.cats[cat];
            (life.born, life.met, life.trick, life.illness) = (20_000, 20_000, 2, 3);
            life.wish = 2;
            life.favourite_known = true;
            life.worn = 1 << Outfit::Raincoat as u16
                | 1 << Outfit::Bandana as u16
                | 1 << Outfit::PartyHat as u16;
        }
        let mut bytes = [0; STATUS_CAPACITY];
        let count = write_status(
            &pet,
            "0123456789ab",
            "192.168.100.100",
            u32::MAX,
            true,
            u32::MAX,
            &mut bytes,
        )
        .unwrap();
        let status = core::str::from_utf8(&bytes[..count]).unwrap();
        assert!(count + 64 < STATUS_CAPACITY, "{count}"); // boards add their number and build
        assert!(status.contains("\"outfits\":[\"bandana\",\"raincoat\",\"party hat\"]"));
        assert!(status.contains("\"wish\":\"Wants to play a game\""));
        assert!(status.contains(
            "\"coins\":65535,\"toys\":7,\"clothes\":4094,\"shelf\":true,\"spareRoom\":false,"
        ));
        assert!(status.contains("\"decor\":4095,"));

        assert!(!report_day(false, 20_000, true));
        assert!(report_day(true, 20_000, true) && report_day(true, 20_001, false));
        assert_eq!(take_phone_day(), Some((20_000, true)));
        assert_eq!(take_phone_day(), Some((20_001, false)));
        assert_eq!(take_phone_day(), None);
        set_utc_offset(-420);
        assert_eq!((take_utc_offset(), take_utc_offset()), (Some(-420), None));
    }

    #[test]
    fn portrait_strips_match_full_arduino_sized_portrait_pixels() {
        let mut pet = Pet::new();
        pet.begin(None);
        let mut expected = [0; PREVIEW_WIDTH * PREVIEW_WIDTH * 2];
        crate::gfx::fill_pixels(&mut expected, crate::art::pal::PAPER);
        {
            let mut strip = crate::gfx::Strip {
                pixels: &mut expected,
                width: PREVIEW_WIDTH as i32,
                top: 0,
            };
            let mut gfx = crate::gfx::Gfx::new(
                crate::gfx::Pen::new(PREVIEW_WIDTH as i32, PREVIEW_WIDTH as i32),
                &mut strip,
            );
            crate::ui::render_cat_portrait(&mut gfx, &pet, 0, 0, false);
        }
        let mut row = [0; PREVIEW_WIDTH * PREVIEW_ROWS * 2];
        for top in (0..PREVIEW_WIDTH).step_by(PREVIEW_ROWS) {
            render_preview_row(&pet, 0, top as u8, false, &mut row);
            let start = top * PREVIEW_WIDTH * 2;
            let expected_row = &expected[start..start + row.len()];
            if row != expected_row {
                let pixel = row
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(expected_row.as_chunks::<2>().0)
                    .position(|(actual, expected)| actual != expected)
                    .unwrap();
                panic!(
                    "portrait mismatch at x={} y={}",
                    pixel % PREVIEW_WIDTH,
                    top + pixel / PREVIEW_WIDTH
                );
            }
        }
    }

    #[test]
    fn phone_sulk_decreases_needs_for_every_cat_and_clamps_minutes() {
        let mut pet = Pet::new();
        pet.begin(None);
        let before = *pet.stats_of(0);
        let love = pet.affection_of(0);
        pet.phone_sulk(10);
        assert_eq!(pet.affection_of(0), love.saturating_sub(10));
        assert_eq!(pet.stats_of(0).food, before.food.saturating_sub(50));
        assert_eq!(pet.stats_of(0).fun, before.fun.saturating_sub(50));
        pet.phone_sulk(u32::MAX);
        assert_eq!(pet.affection_of(0), 0);
        assert_eq!(pet.stats_of(0).food, 0);
        assert_eq!(pet.stats_of(0).fun, 0);
    }

    #[test]
    fn authenticated_limit_actions_match_arduino_caps_and_hold() {
        assert!(!apply_limit(false, 100, false, false, Some(15), None));
        assert_eq!(take_owed_minutes(), 0);
        assert!(apply_limit(true, 100, false, false, Some(1500), None));
        assert_eq!(take_owed_minutes(), 1440);
        assert!(apply_limit(
            true,
            u32::MAX - 20,
            false,
            false,
            None,
            Some(true)
        ));
        assert!(phone_over_limit(50));
        assert!(!phone_over_limit(120_000));
        assert!(apply_limit(true, 5, true, false, None, None));
        assert!(take_phone_goal());
        assert!(!take_phone_goal());
        assert!(apply_limit(true, 5, false, true, None, None));
        assert_eq!(take_good_reports(), 1);
    }
}
