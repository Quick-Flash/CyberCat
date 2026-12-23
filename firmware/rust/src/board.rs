//! Board selection shared by game and recovery.
#[cfg(all(feature = "board1", feature = "board2"))]
compile_error!("select one CyberCat board");
pub const ID: u8 = if cfg!(feature = "board1") {
    1
} else if cfg!(feature = "board2") {
    2
} else {
    3
};
pub const UPDATE_ID: u8 = if cfg!(all(feature = "board1", feature = "ili9341")) {
    4
} else {
    ID
};
pub const ILI9341: bool = cfg!(any(feature = "board2", feature = "ili9341"));
pub const DISPLAY_MHZ: u32 = if ID == 3 { 80 } else { 40 };

pub fn device_id(out: &mut [u8; 12]) -> &str {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (index, byte) in esp_hal::efuse::base_mac_address()
        .as_bytes()
        .iter()
        .rev()
        .enumerate()
    {
        out[index * 2] = HEX[(byte >> 4) as usize];
        out[index * 2 + 1] = HEX[(byte & 15) as usize];
    }
    core::str::from_utf8(out).unwrap()
}
