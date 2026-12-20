//! Room brightness and fade rules from Arduino Ui::updateBacklight.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    pub day: u8,
    pub night: u8,
    pub start: u8,
    pub end: u8,
    pub enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            day: 80,
            night: 25,
            start: 44,
            end: 14,
            enabled: false,
        }
    }
}

impl Settings {
    pub fn valid(self) -> bool {
        (5..=100).contains(&self.day)
            && (5..=100).contains(&self.night)
            && self.start < 48
            && self.end < 48
    }

    pub fn level(self, minute: Option<u16>, preview: Option<usize>) -> u8 {
        let start = u16::from(self.start) * 30;
        let end = u16::from(self.end) * 30;
        let night = match preview {
            Some(control) => control == 1,
            None => {
                self.enabled
                    && minute.is_some_and(|m| {
                        if start <= end {
                            (start..end).contains(&m)
                        } else {
                            m >= start || m < end
                        }
                    })
            }
        };
        let percent = if night { self.night } else { self.day };
        ((u16::from(percent) * 255 + 50) / 100) as u8
    }

    pub fn tap(&mut self, x: i16, y: i16, preview: &mut Option<usize>) -> bool {
        if !(14..226).contains(&x) || !(45..249).contains(&y) || (y - 45) % 42 >= 36 {
            return false;
        }
        let control = ((y - 45) / 42) as usize;
        let direction = if x < 58 {
            -1
        } else if x >= 182 {
            1
        } else {
            0
        };
        match control {
            0 | 1 => {
                let percent = if control == 0 {
                    &mut self.day
                } else {
                    &mut self.night
                };
                *percent = (i16::from(*percent) + direction * 5).clamp(5, 100) as u8;
                *preview = Some(control);
            }
            2 | 3 if direction != 0 => {
                let slot = if control == 2 {
                    &mut self.start
                } else {
                    &mut self.end
                };
                *slot = (i16::from(*slot) + direction).rem_euclid(48) as u8;
                *preview = None;
            }
            4 => {
                self.enabled = !self.enabled;
                *preview = None;
            }
            _ => return false,
        }
        true
    }
}

pub fn room_level(active: u8, idle_ms: u64, sleeping: bool, room_light: bool) -> u8 {
    if sleeping && !room_light {
        active.min(if idle_ms < 10_000 { 50 } else { 12 })
    } else if idle_ms >= 90_000 {
        active.min(50)
    } else {
        active
    }
}

pub fn fade_level(current: u8, target: u8, elapsed_ms: u64) -> u8 {
    if target >= current {
        target
    } else if elapsed_ms >= 8 {
        current - 1
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_and_preview_use_arduino_boundaries() {
        let mut settings = Settings::default();
        assert_eq!(settings.level(Some(23 * 60), None), 204);
        settings.enabled = true;
        assert_eq!(settings.level(None, None), 204);
        assert_eq!(settings.level(Some(1319), None), 204);
        assert_eq!(settings.level(Some(1320), None), 64);
        assert_eq!(settings.level(Some(0), None), 64);
        assert_eq!(settings.level(Some(419), None), 64);
        assert_eq!(settings.level(Some(420), None), 204);
        assert_eq!(settings.level(Some(420), Some(1)), 64);
        assert_eq!(settings.level(Some(0), Some(0)), 204);
        settings.start = settings.end;
        assert_eq!(settings.level(Some(419), None), 204);
        settings.start = 12;
        assert_eq!(settings.level(Some(360), None), 64);
        assert_eq!(settings.level(Some(420), None), 204);
    }

    #[test]
    fn controls_clamp_percent_wrap_slots_and_clear_preview() {
        let mut settings = Settings {
            day: 5,
            night: 100,
            start: 0,
            end: 47,
            enabled: false,
        };
        let mut preview = None;
        assert!(settings.tap(14, 45, &mut preview));
        assert_eq!((settings.day, preview), (5, Some(0)));
        assert!(settings.tap(182, 87, &mut preview));
        assert_eq!((settings.night, preview), (100, Some(1)));
        assert!(!settings.tap(120, 129, &mut preview));
        assert!(settings.tap(14, 129, &mut preview));
        assert_eq!((settings.start, preview), (47, None));
        assert!(settings.tap(182, 171, &mut preview));
        assert_eq!(settings.end, 0);
        assert!(!settings.tap(120, 249, &mut preview));
        assert!(settings.tap(120, 213, &mut preview));
        assert!(settings.enabled);
    }

    #[test]
    fn room_sleep_and_idle_thresholds_match_arduino() {
        let default_level = Settings::default().level(None, None);
        assert_eq!(default_level, 204);
        assert_eq!(room_level(default_level, 89_999, false, false), 204);
        assert_eq!(room_level(default_level, 90_000, false, false), 50);
        assert_eq!(room_level(default_level, 9_999, true, false), 50);
        assert_eq!(room_level(default_level, 10_000, true, false), 12);
        assert_eq!(room_level(default_level, 10_000, true, true), 204);
        assert_eq!(room_level(10, 10_000, true, false), 10);
    }

    #[test]
    fn brightening_is_immediate_and_dim_fades_by_one() {
        assert_eq!(fade_level(50, 204, 0), 204);
        assert_eq!(fade_level(51, 12, 7), 51);
        assert_eq!(fade_level(51, 12, 8), 50);
        assert_eq!(fade_level(51, 12, 33), 50);
        assert_eq!(fade_level(12, 12, 9), 12);
    }
}
