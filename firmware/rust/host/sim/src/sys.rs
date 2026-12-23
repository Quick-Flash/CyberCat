//! Host stand-ins for the device clock and random numbers, matching host/ref/ref.cpp.

use std::cell::Cell;

thread_local! {
    static NOW_MS: Cell<u32> = const { Cell::new(1000) };
    static UNIX_BASE: Cell<i64> = const { Cell::new(0) };
    static RNG: Cell<u32> = const { Cell::new(1) };
}

pub fn millis() -> u32 {
    NOW_MS.get()
}

pub fn advance(ms: u32) {
    NOW_MS.set(NOW_MS.get().wrapping_add(ms));
}

/// time(nullptr): unix seconds, or seconds since boot while the clock is unset.
pub fn time() -> u32 {
    let base = UNIX_BASE.get();
    if base != 0 {
        (base + (millis() / 1000) as i64) as u32
    } else {
        millis() / 1000
    }
}

pub fn set_clock(unix: i64) {
    UNIX_BASE.set(if unix != 0 {
        unix - (millis() / 1000) as i64
    } else {
        0
    });
}

pub fn seed(value: u32) {
    RNG.set(value);
}

fn next() -> u32 {
    let mut x = RNG.get();
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    RNG.set(x);
    x
}

/// Arduino random(howbig).
pub fn random(howbig: i32) -> i32 {
    if howbig <= 0 {
        0
    } else {
        (next() % howbig as u32) as i32
    }
}

/// Arduino random(howsmall, howbig).
pub fn random_range(howsmall: i32, howbig: i32) -> i32 {
    if howsmall >= howbig {
        howsmall
    } else {
        random(howbig - howsmall) + howsmall
    }
}
