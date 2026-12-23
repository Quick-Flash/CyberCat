//! ATT server for companion status and clock service.

use crate::companion;
#[cfg(target_arch = "xtensa")]
use crate::sys;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[cfg(target_arch = "xtensa")]
fn now_ms() -> u32 {
    sys::millis()
}
#[cfg(not(target_arch = "xtensa"))]
fn now_ms() -> u32 {
    0
}

const SERVICE: [u8; 16] = [
    0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 1, 0, 0x1c, 0x6f,
];
const UUIDS: [[u8; 16]; 6] = [
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 2, 0, 0x1c, 0x6f,
    ],
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 3, 0, 0x1c, 0x6f,
    ],
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 4, 0, 0x1c, 0x6f,
    ],
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 5, 0, 0x1c, 0x6f,
    ],
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 6, 0, 0x1c, 0x6f,
    ],
    [
        0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 7, 0, 0x1c, 0x6f,
    ],
];
// Keep ATT plus the four-byte L2CAP header within one controller ACL packet.
const MAX_MTU: u16 = 247;
static MTU: AtomicU32 = AtomicU32::new(23);

pub fn reset_connection() {
    MTU.store(23, Ordering::Release);
    NOTIFY_ENABLED.store(false, Ordering::Release);
    companion::ble_set_cursor(0);
}

fn error(response: &mut [u8; 512], opcode: u8, handle: u16, code: u8) -> usize {
    response[..5].copy_from_slice(&[1, opcode, handle as u8, (handle >> 8) as u8, code]);
    5
}

static NOTIFY_ENABLED: AtomicBool = AtomicBool::new(false);
static NOTIFY_REVISION: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn notification(out: &mut [u8; 512]) -> usize {
    if !NOTIFY_ENABLED.load(Ordering::Acquire) {
        return 0;
    }
    let revision = companion::revision();
    if NOTIFY_REVISION.swap(revision, Ordering::AcqRel) == revision {
        return 0;
    }
    out[..7].copy_from_slice(&[0x1b, 7, 0, 0, 0, 0, 0]);
    out[3..7].copy_from_slice(&revision.to_le_bytes());
    7
}

/// Process one ATT PDU. `clock` is Unix seconds from BLE sync source when set.
pub fn process(request: &[u8], response: &mut [u8; 512], _clock: u32) -> usize {
    let Some(&opcode) = request.first() else {
        return 0;
    };
    let mtu = MTU.load(Ordering::Acquire) as usize;
    match opcode {
        0x02 if request.len() == 3 => {
            let mtu = u16::from_le_bytes([request[1], request[2]]).clamp(23, MAX_MTU);
            MTU.store(u32::from(mtu), Ordering::Release);
            response[..3].copy_from_slice(&[0x03, MAX_MTU as u8, 0]);
            3
        }
        0x10 if request.len() >= 7 && request[5..7] == [0x00, 0x28] => {
            let first = u16::from_le_bytes([request[1], request[2]]);
            if first != 1 {
                return error(response, opcode, first, 0x0a);
            }
            response[0] = 0x11;
            response[1] = 20;
            response[2..4].copy_from_slice(&1u16.to_le_bytes());
            response[4..6].copy_from_slice(&12u16.to_le_bytes());
            response[6..22].copy_from_slice(&SERVICE);
            22
        }
        0x08 if request.len() >= 7 && request[5..7] == [0x03, 0x28] => {
            const VALUES: [(u16, u16, u8); 5] = [
                (2, 3, 0x02),
                (4, 5, 0x08),
                (6, 7, 0x12),
                (9, 10, 0x08),
                (11, 12, 0x08),
            ];
            let first = u16::from_le_bytes([request[1], request[2]]);
            let last = u16::from_le_bytes([request[3], request[4]]);
            let matches = VALUES
                .iter()
                .filter(|(declaration, _, _)| *declaration >= first && *declaration <= last)
                .count();
            if matches == 0 {
                return error(response, opcode, first, 0x0a);
            }
            response[0] = 0x09;
            response[1] = 21;
            let mut len = 2;
            for (index, (declaration, value, properties)) in VALUES.into_iter().enumerate() {
                if declaration < first || declaration > last || len + 21 > mtu {
                    continue;
                }
                response[len..len + 2].copy_from_slice(&declaration.to_le_bytes());
                response[len + 2] = properties;
                response[len + 3..len + 5].copy_from_slice(&value.to_le_bytes());
                response[len + 5..len + 21].copy_from_slice(&UUIDS[index]);
                len += 21;
            }
            len
        }
        0x04 if request.len() == 5 => {
            let start = u16::from_le_bytes([request[1], request[2]]);
            let end = u16::from_le_bytes([request[3], request[4]]);
            if start <= 8 && end >= 8 {
                response[..6].copy_from_slice(&[0x05, 1, 8, 0, 0x02, 0x29]);
                6
            } else {
                error(response, opcode, start, 0x0a)
            }
        }
        0x0a | 0x0c if request.len() == if opcode == 0x0a { 3 } else { 5 } => {
            let handle = u16::from_le_bytes([request[1], request[2]]);
            let offset = if opcode == 0x0c {
                u16::from_le_bytes([request[3], request[4]]) as usize
            } else {
                0
            };
            response[0] = if opcode == 0x0a { 0x0b } else { 0x0d };
            match handle {
                3 => match companion::ble_read_chunk(offset, &mut response[1..mtu]) {
                    Some(len) => 1 + len,
                    None => error(response, opcode, handle, 0x07),
                },
                8 if offset == 0 => {
                    response[1..3]
                        .copy_from_slice(&[u8::from(NOTIFY_ENABLED.load(Ordering::Acquire)), 0]);
                    3
                }
                7 if offset == 0 => {
                    response[1..5].copy_from_slice(&companion::revision().to_le_bytes());
                    5
                }
                _ => {
                    response[0] = 0x01;
                    response[1] = opcode;
                    response[2..4].copy_from_slice(&handle.to_le_bytes());
                    response[4] = 0x0a;
                    5
                }
            }
        }
        0x12 if request.len() >= 3 => {
            let handle = u16::from_le_bytes([request[1], request[2]]);
            match handle {
                5 if request.len() == 5 => {
                    companion::ble_set_cursor(u16::from_le_bytes([request[3], request[4]]))
                }
                10 if request.len() == 7 => {
                    let seconds = u32::from_le_bytes(request[3..7].try_into().unwrap());
                    if (1_700_000_000..=2_147_483_647).contains(&seconds) {
                        #[cfg(target_arch = "xtensa")]
                        sys::set_clock(seconds, embassy_time::Instant::now().as_secs());
                        #[cfg(not(target_arch = "xtensa"))]
                        let _ = seconds;
                    }
                }
                12 => {
                    if let Some(colon) = request[3..].iter().position(|&byte| byte == b':') {
                        let value = &request[3..];
                        let token_ok = companion::token_matches(&value[colon + 1..]);
                        // A finished phone day: "d<day>,<0 or 1>,<UTC offset>:<token>".
                        if value[0] == b'd' {
                            let mut parts = core::str::from_utf8(&value[1..colon])
                                .unwrap_or("")
                                .split(',');
                            let mut number =
                                || parts.next().and_then(|part| part.parse::<i32>().ok());
                            if let (Some(day), Some(kept), Some(offset)) =
                                (number(), number(), number())
                                && token_ok
                            {
                                companion::set_utc_offset(offset);
                                if !companion::report_day(true, day as u16, kept == 1) {
                                    return error(response, opcode, handle, 0x11);
                                }
                            }
                            response[0] = 0x13;
                            return 1;
                        }
                        let mut minutes = 0u32;
                        let mut valid_number = colon != 0;
                        for &digit in &value[..colon] {
                            if !digit.is_ascii_digit() {
                                valid_number = false;
                                break;
                            }
                            minutes = minutes
                                .saturating_mul(10)
                                .saturating_add(u32::from(digit - b'0'));
                        }
                        if valid_number && token_ok {
                            companion::apply_limit(
                                true,
                                now_ms(),
                                false,
                                false,
                                Some(minutes),
                                None,
                            );
                        }
                    }
                }
                8 if request.len() == 5 => {
                    NOTIFY_ENABLED.store(request[3..5] == [1, 0], Ordering::Release);
                    NOTIFY_REVISION.store(companion::revision(), Ordering::Release);
                }
                _ => {
                    response[..5].copy_from_slice(&[0x01, opcode, request[1], request[2], 0x0a]);
                    return 5;
                }
            }
            response[0] = 0x13;
            1
        }
        _ => {
            let handle = request
                .get(1..3)
                .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
                .unwrap_or(0);
            error(
                response,
                opcode,
                handle,
                if matches!(opcode, 0x08 | 0x10 | 0x06) {
                    0x0a
                } else {
                    0x06
                },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::Pet;

    #[test]
    fn gatt_discovery_describes_companion_service_and_characteristics() {
        let mut out = [0; 512];
        assert_eq!(process(&[0x10, 1, 0, 0xff, 0xff, 0, 0x28], &mut out, 0), 22);
        assert_eq!(out[0], 0x11);
        assert_eq!(&out[2..4], &1u16.to_le_bytes());
        assert_eq!(&out[4..6], &12u16.to_le_bytes());
        assert_eq!(&out[6..22], &SERVICE);

        reset_connection();
        assert_eq!(process(&[0x08, 1, 0, 0xff, 0xff, 3, 0x28], &mut out, 0), 23);
        assert_eq!(process(&[0x10, 13, 0, 0xff, 0xff, 0, 0x28], &mut out, 0), 5);
        assert_eq!(&out[..5], &[1, 0x10, 13, 0, 0x0a]);
        process(&[0x02, 0, 2], &mut out, 0);
        assert_eq!(
            process(&[0x08, 1, 0, 0xff, 0xff, 3, 0x28], &mut out, 0),
            107
        );
        assert_eq!(out[0], 0x09);
        assert_eq!(out[1], 21);
        assert_eq!(&out[2..4], &2u16.to_le_bytes());
        assert_eq!(out[4], 0x02); // read chunk
        assert_eq!(&out[5..7], &3u16.to_le_bytes());

        assert_eq!(process(&[0x04, 7, 0, 12, 0], &mut out, 0), 6);
        assert_eq!(&out[..6], &[0x05, 1, 8, 0, 0x02, 0x29]);
        assert_eq!(process(&[0x12, 8, 0, 1, 0], &mut out, 0), 1);
        assert_eq!(out[0], 0x13);

        // Exercise long reads within the same connection and frozen snapshot.
        reset_connection();
        let mut pet = Pet::new();
        pet.begin(None);
        companion::publish_status(&pet, "0123456789ab", "", 1_800_000_000, false, 0);
        let mut out = [0; 512];
        assert_eq!(process(&[0x12, 5, 0, 0, 0], &mut out, 0), 1);
        let first = process(&[0x0a, 3, 0], &mut out, 0);
        assert!(first > 1);
        assert_eq!(out[0], 0x0b);
        assert!(
            core::str::from_utf8(&out[1..first])
                .unwrap()
                .starts_with("{\"schema\":2")
        );
        assert_eq!(first, 23);
        let mut expected = [0; companion::STATUS_CAPACITY];
        companion::copy_status(&mut expected);
        assert_eq!(&out[1..first], &expected[..22]);
        assert_eq!(process(&[0x0c, 3, 0, 22, 0], &mut out, 0), 23);
        assert_eq!(&out[1..23], &expected[22..44]);
        assert_eq!(process(&[0x0a, 3, 0], &mut out, 0), 23);
        assert_eq!(&out[1..23], &expected[..22]);
        assert_eq!(process(&[0x0a, 7, 0], &mut out, 0), 5);
        assert_eq!(&out[1..5], &pet.revision().to_le_bytes());
    }
}
