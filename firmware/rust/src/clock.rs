//! Arduino USB clock command and local room time.

#[derive(Default)]
pub struct Clock {
    line: [u8; 12],
    len: usize,
    sync: Option<(u32, u64)>,
}

impl Clock {
    pub fn receive(&mut self, byte: u8, uptime: u64) -> bool {
        match byte {
            b'\r' => return false,
            b'\n' => {}
            _ => {
                if self.len < self.line.len() {
                    self.line[self.len] = byte;
                    self.len += 1;
                }
                return false;
            }
        }
        let len = core::mem::take(&mut self.len);
        if len != 11 || self.line[0] != b'T' || !self.line[1..11].iter().all(u8::is_ascii_digit) {
            return false;
        }
        let Some(seconds) = core::str::from_utf8(&self.line[1..11])
            .ok()
            .and_then(|text| text.parse::<u32>().ok())
            .filter(|seconds| (1_700_000_000..=2_147_483_647).contains(seconds))
        else {
            return false;
        };
        self.sync = Some((seconds, uptime));
        true
    }

    pub fn unix(&self, uptime: u64) -> Option<u64> {
        let (seconds, set_at) = self.sync?;
        Some(u64::from(seconds) + uptime.saturating_sub(set_at))
    }

    pub fn local_minute(&self, uptime: u64) -> Option<u16> {
        self.unix(uptime).map(local_minute)
    }

    pub fn is_night(&self, uptime: u64) -> bool {
        self.local_minute(uptime)
            .is_some_and(|minute| !(7 * 60..21 * 60).contains(&minute))
    }
}

#[derive(Default)]
pub struct IdleClock {
    entered: Option<u64>,
    exit: Option<(u64, f32)>,
}

impl IdleClock {
    pub fn active(&self) -> bool {
        self.entered.is_some()
    }

    pub fn waking(&self) -> bool {
        self.exit.is_some()
    }

    pub fn advance(&mut self, now: u64, idle: u64, synced: bool) {
        if self.exit.is_some_and(|(at, _)| now - at >= 900) {
            *self = Self::default();
        } else if !self.active() && synced && idle >= 120_000 {
            self.entered = Some(now);
        }
    }

    pub fn wake(&mut self, now: u64) {
        if let Some(entered) = self.entered {
            self.exit
                .get_or_insert((now, ((now - entered) as f32 / 1600.0).min(1.0)));
        }
    }

    pub fn progress(&self, now: u64) -> f32 {
        let Some(entered) = self.entered else {
            return 0.0;
        };
        let t = match self.exit {
            Some((at, from)) => from * (1.0 - ((now - at) as f32 / 900.0).min(1.0)),
            None => ((now - entered) as f32 / 1600.0).min(1.0),
        };
        t * t * (3.0 - 2.0 * t)
    }
}

pub fn display_time(minute: Option<u16>, twelve_hour: bool, out: &mut [u8; 8]) -> &str {
    let Some(minute) = minute else { return "--:--" };
    let hour = minute / 60;
    let display_hour = if twelve_hour {
        (hour + 11) % 12 + 1
    } else {
        hour
    };
    *out = [
        b'0' + (display_hour / 10) as u8,
        b'0' + (display_hour % 10) as u8,
        b':',
        b'0' + (minute % 60 / 10) as u8,
        b'0' + (minute % 10) as u8,
        b' ',
        if hour < 12 { b'A' } else { b'P' },
        b'M',
    ];
    let shown = if twelve_hour {
        &out[usize::from(display_hour < 10)..]
    } else {
        &out[..5]
    };
    core::str::from_utf8(shown).unwrap()
}

fn jan_first(year: u64) -> u64 {
    let leaps = |y: u64| y / 4 - y / 100 + y / 400;
    (year - 1970) * 365 + leaps(year - 1) - leaps(1969)
}

// Arduino ROOM_TIMEZONE is MST7MDT,M3.2.0,M11.1.0.
fn local_minute(utc: u64) -> u16 {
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
    let summer = ((march * 24 + 9) * 3600..(november * 24 + 8) * 3600).contains(&utc);
    let offset = if summer { 6 } else { 7 };
    ((utc / 60 - offset * 60) % 1440) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_clock_waits_for_sync_and_reverses_from_current_glide() {
        let mut clock = IdleClock::default();
        clock.advance(120_000, 120_000, false);
        assert!(!clock.active());
        clock.advance(120_001, 119_999, true);
        assert!(!clock.active());
        clock.advance(120_002, 120_000, true);
        assert!(clock.active());
        assert_eq!(clock.progress(120_802), 0.5);
        clock.wake(120_802);
        assert!(clock.waking());
        assert_eq!(clock.progress(120_802), 0.5);
        assert_eq!(clock.progress(121_252), 0.15625);
        clock.advance(121_702, 900, true);
        assert!(!clock.active());
        assert_eq!(clock.progress(121_702), 0.0);
    }

    #[test]
    fn display_format_matches_arduino() {
        let mut out = [0; 8];
        assert_eq!(display_time(None, true, &mut out), "--:--");
        assert_eq!(display_time(Some(0), false, &mut out), "00:00");
        assert_eq!(display_time(Some(0), true, &mut out), "12:00 AM");
        assert_eq!(display_time(Some(61), true, &mut out), "1:01 AM");
        assert_eq!(display_time(Some(720), true, &mut out), "12:00 PM");
        assert_eq!(display_time(Some(1439), true, &mut out), "11:59 PM");
    }

    #[test]
    fn accepts_arduino_clock_commands_and_advances() {
        let mut clock = Clock::default();
        assert_eq!(clock.local_minute(0), None);
        for byte in b"T2147483648\nT17000000000\nT170000000x\n" {
            assert!(!clock.receive(*byte, 100));
        }
        for byte in b"T1700000000\r" {
            assert!(!clock.receive(*byte, 100));
        }
        assert!(clock.receive(b'\n', 100));
        assert_eq!(clock.local_minute(100), Some(913));
        assert_eq!(clock.local_minute(160), Some(914));
    }

    #[test]
    fn mountain_timezone_spring_and_fall_transitions_match_arduino() {
        assert_eq!(local_minute(1_710_061_199), 119);
        assert_eq!(local_minute(1_710_061_200), 180);
        assert_eq!(local_minute(1_730_620_799), 119);
        assert_eq!(local_minute(1_730_620_800), 60);
    }
}
