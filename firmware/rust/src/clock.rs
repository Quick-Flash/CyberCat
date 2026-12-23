//! Arduino USB clock command.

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_arduino_clock_commands_and_advances() {
        let mut clock = Clock::default();
        assert_eq!(clock.unix(0), None);
        for byte in b"T2147483648\nT17000000000\nT170000000x\n" {
            assert!(!clock.receive(*byte, 100));
        }
        for byte in b"T1700000000\r" {
            assert!(!clock.receive(*byte, 100));
        }
        assert!(clock.receive(b'\n', 100));
        assert_eq!(clock.unix(100), Some(1_700_000_000));
        assert_eq!(clock.unix(160), Some(1_700_000_060));
    }
}
