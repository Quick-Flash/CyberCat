//! ESP32 clock and random input for shared gameplay.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use embassy_time::Instant;

static UNIX_OFFSET: AtomicU32 = AtomicU32::new(0);

pub fn millis() -> u32 {
    Instant::now().as_millis() as u32
}

pub fn time() -> u32 {
    UNIX_OFFSET
        .load(Relaxed)
        .wrapping_add(Instant::now().as_secs() as u32)
}

pub fn set_clock(unix: u32, uptime: u64) {
    UNIX_OFFSET.store(unix.wrapping_sub(uptime as u32), Relaxed);
}

pub fn random(howbig: i32) -> i32 {
    if howbig <= 0 {
        return 0;
    }
    (esp_hal::rng::Rng::new().random() % howbig as u32) as i32
}

pub fn random_range(low: i32, high: i32) -> i32 {
    if low >= high {
        low
    } else {
        low + random(high - low)
    }
}
