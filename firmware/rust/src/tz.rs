//! Local time from the phone's UTC offset, or MST7MDT,M3.2.0,M11.1.0 without one.

use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// Seconds since the epoch that count as a set clock.
pub const CLOCK_SET: u32 = 1_700_000_000;

pub struct Local {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

fn jan_first(year: u64) -> u64 {
    let leaps = |y: u64| y / 4 - y / 100 + y / 400;
    (year - 1970) * 365 + leaps(year - 1) - leaps(1969)
}

/// Quarter hours + 100; 0 when no phone has sent one.
static OFFSET: AtomicU8 = AtomicU8::new(0);

pub fn set_offset(offset: u8) {
    OFFSET.store(offset, Relaxed);
}

/// Seconds since the epoch on a local wall clock.
pub fn local_seconds(utc: u32) -> u64 {
    let utc = utc as u64;
    let offset = OFFSET.load(Relaxed);
    if offset != 0 {
        return (utc as i64 + (offset as i64 - 100) * 900) as u64;
    }
    let day = utc / 86_400;
    let mut year = 1970 + day / 365;
    while jan_first(year) > day {
        year -= 1;
    }
    let year_start = jan_first(year);
    let leap = jan_first(year + 1) - year_start - 365;
    let first_sunday = |first: u64| first + (7 - (first + 4) % 7) % 7;
    let march = first_sunday(year_start + 59 + leap) + 7;
    let november = first_sunday(year_start + 304 + leap);
    // Changes at 2:00 local: 09:00 UTC in March, 08:00 UTC in November.
    let summer = ((march * 24 + 9) * 3600..(november * 24 + 8) * 3600).contains(&utc);
    utc - if summer { 6 } else { 7 } * 3600
}

pub fn local(utc: u32) -> Local {
    let of_day = (local_seconds(utc) % 86_400) as u32;
    Local {
        hour: of_day / 3600,
        minute: of_day / 60 % 60,
        second: of_day % 60,
    }
}
