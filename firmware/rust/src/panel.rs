//! E32R24P ST7789, SPI2, portrait rotation 2. SPI3 belongs to touch.

use embassy_time::{Duration, Instant, Timer};
use esp_hal::{
    Blocking,
    dma::DmaTxBuf,
    dma_rx_buffer, dma_tx_buffer,
    gpio::Output,
    peripherals::{DMA_SPI2, GPIO2, GPIO12, GPIO13, GPIO14, GPIO15, SPI2},
    spi::{
        Mode,
        master::{Config, Spi, SpiDma, SpiDmaTransfer},
    },
    time::Rate,
};

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 320;
pub const STRIP_ROWS: usize = if crate::board::ID == 3 { 40 } else { 16 };
const FIFO_THRESHOLD: usize = 65;

pub struct Panel {
    bus: Option<(SpiDma<'static, Blocking>, DmaTxBuf)>,
    transfer: Option<(SpiDmaTransfer<'static, Blocking, DmaTxBuf>, Instant)>,
    dc: Output<'static>,
    cs: Output<'static>,
    columns: Option<(u16, u16)>,
    rows: Option<(u16, u16)>,
    #[cfg(feature = "board1")]
    touch_cs: Option<Output<'static>>,
    #[cfg(feature = "board1")]
    touch_irq: Option<esp_hal::gpio::Input<'static>>,
}

impl Panel {
    pub fn new(
        spi: SPI2<'static>,
        dma: DMA_SPI2<'static>,
        dc: GPIO2<'static>,
        sck: GPIO14<'static>,
        mosi: GPIO13<'static>,
        miso: GPIO12<'static>,
        cs: GPIO15<'static>,
    ) -> Self {
        use esp_hal::gpio::{Level, OutputConfig};
        let cs = Output::new(cs, Level::High, OutputConfig::default());
        let dc = Output::new(dc, Level::Low, OutputConfig::default());
        let spi = Spi::new(spi, config(20))
            .unwrap()
            .with_sck(sck)
            .with_mosi(mosi)
            .with_miso(miso)
            .with_dma(dma)
            .with_buffers(dma_rx_buffer!(16).unwrap(), dma_tx_buffer!(16).unwrap());
        Self {
            bus: Some((spi, dma_tx_buffer!(WIDTH * STRIP_ROWS * 2).unwrap())),
            transfer: None,
            dc,
            cs,
            columns: None,
            rows: None,
            #[cfg(feature = "board1")]
            touch_cs: None,
            #[cfg(feature = "board1")]
            touch_irq: None,
        }
    }

    pub async fn init(&mut self) {
        self.command(0x01, &[]);
        Timer::after_millis(150).await;
        if crate::board::ILI9341 {
            self.init_ili9341();
        } else {
            for (cmd, args) in [
                (0xb7, &[0x35][..]),
                (0xbb, &[0x28]),
                (0xc0, &[0x0c]),
                (0xc2, &[1, 0xff]),
                (0xc3, &[0x10]),
                (0xc4, &[0x20]),
                (0xd0, &[0xa4, 0xa1]),
                (0xb0, &[0, 0xc0]),
                (
                    0xe0,
                    &[
                        0xd0, 0, 2, 7, 0x0a, 0x28, 0x32, 0x44, 0x42, 6, 0x0e, 0x12, 0x14, 0x17,
                    ],
                ),
                (
                    0xe1,
                    &[
                        0xd0, 0, 2, 7, 0x0a, 0x28, 0x31, 0x54, 0x47, 0x0e, 0x1c, 0x17, 0x1b, 0x1e,
                    ],
                ),
            ] {
                self.command(cmd, args);
            }
        }
        self.command(0x11, &[]);
        Timer::after_millis(130).await;
        self.command(0x3a, &[0x55]); // RGB565
        self.command(0x36, &[if crate::board::ILI9341 { 0xc8 } else { 0xdc }]); // MX, MY, MH, ML and BGR, matching Arduino rotation 2
        self.command(if crate::board::ID == 3 { 0x21 } else { 0x20 }, &[]);
        self.command(0x38, &[]);
        self.command(0x29, &[]);
        Timer::after_millis(20).await;
    }

    fn init_ili9341(&mut self) {
        for (command, args) in [
            (0xef, &[0x03, 0x80, 0x02][..]),
            (0xcf, &[0, 0xc1, 0x30]),
            (0xed, &[0x64, 3, 0x12, 0x81]),
            (0xe8, &[0x85, 0, 0x78]),
            (0xcb, &[0x39, 0x2c, 0, 0x34, 2]),
            (0xf7, &[0x20]),
            (0xea, &[0, 0]),
            (0xc0, &[0x23]),
            (0xc1, &[0x10]),
            (0xc5, &[0x3e, 0x28]),
            (0xc7, &[0x86]),
            (0xb1, &[0, 0x13]),
            (0xf2, &[0]),
            (0x26, &[1]),
            (
                0xe0,
                &[
                    0x0f, 0x31, 0x2b, 0x0c, 0x0e, 8, 0x4e, 0xf1, 0x37, 7, 0x10, 3, 0x0e, 9, 0,
                ],
            ),
            (
                0xe1,
                &[
                    0, 0x0e, 0x14, 3, 0x11, 7, 0x31, 0xc1, 0x48, 8, 0x0f, 0x0c, 0x31, 0x36, 0x0f,
                ],
            ),
            (0xb6, &[8, 0xc2, 0x27]),
        ] {
            self.command(command, args);
        }
    }

    fn command(&mut self, cmd: u8, args: &[u8]) {
        self.cs.set_low();
        self.dc.set_low();
        let spi = &mut self.bus.as_mut().unwrap().0;
        spi.write(&[cmd]).unwrap();
        if !args.is_empty() {
            self.dc.set_high();
            spi.write(args).unwrap();
        }
        self.cs.set_high();
    }

    pub fn set_mhz(&mut self, mhz: u32) {
        self.flush();
        self.bus
            .as_mut()
            .unwrap()
            .0
            .apply_config(&config(mhz))
            .unwrap();
    }

    #[cfg(feature = "board1")]
    pub fn attach_touch(
        &mut self,
        cs: esp_hal::peripherals::GPIO33<'static>,
        irq: esp_hal::peripherals::GPIO36<'static>,
    ) {
        self.touch_cs = Some(Output::new(
            cs,
            esp_hal::gpio::Level::High,
            Default::default(),
        ));
        self.touch_irq = Some(esp_hal::gpio::Input::new(irq, Default::default()));
    }

    #[cfg(feature = "board1")]
    pub fn sample_touch(&mut self) -> Option<(i16, i16)> {
        if !self.touch_irq.as_ref()?.is_low() {
            return None;
        }
        self.flush();
        let mut bytes = [0; 23];
        for pair in bytes[..20].as_chunks_mut::<4>().0 {
            pair[0] = 0x91;
            pair[2] = 0xd1;
        }
        bytes[20] = 0x80;
        let spi = &mut self.bus.as_mut().unwrap().0;
        spi.apply_config(&config(1)).unwrap();
        let cs = self.touch_cs.as_mut()?;
        cs.set_low();
        let result = spi.transfer_in_place(&mut bytes);
        cs.set_high();
        spi.apply_config(&config(crate::board::DISPLAY_MHZ))
            .unwrap();
        result.ok()?;
        decode_touch(&bytes)
    }

    pub fn pixels(&mut self) -> &mut [u8] {
        self.flush();
        self.bus.as_mut().unwrap().1.as_mut_slice()
    }

    /// Sends the copied strip while the UI composites the next one.
    pub fn submit(&mut self, x: usize, width: usize, y: usize, rows: usize) {
        self.flush();
        let columns = (x as u16, (x + width - 1) as u16);
        let row_range = (y as u16, (y + rows - 1) as u16);
        if self.columns != Some(columns) {
            let [xs_hi, xs_lo] = columns.0.to_be_bytes();
            let [xe_hi, xe_lo] = columns.1.to_be_bytes();
            self.command(0x2a, &[xs_hi, xs_lo, xe_hi, xe_lo]);
            self.columns = Some(columns);
        }
        if self.rows != Some(row_range) {
            let [ys_hi, ys_lo] = row_range.0.to_be_bytes();
            let [ye_hi, ye_lo] = row_range.1.to_be_bytes();
            self.command(0x2b, &[ys_hi, ys_lo, ye_hi, ye_lo]);
            self.rows = Some(row_range);
        }
        self.cs.set_low();
        self.dc.set_low();
        let (mut spi, pixels) = self.bus.take().unwrap();
        spi.write(&[0x2c]).unwrap();
        self.dc.set_high();
        let bytes = width * rows * 2;
        if bytes < FIFO_THRESHOLD {
            spi.write(&pixels.as_slice()[..bytes]).unwrap();
            self.cs.set_high();
            self.bus = Some((spi, pixels));
            return;
        }
        let transfer = spi
            .write_buffer(bytes, pixels)
            .map_err(|(error, _, _)| error)
            .unwrap();
        self.transfer = Some((transfer, Instant::now() + Duration::from_millis(100)));
    }

    pub fn flush(&mut self) {
        if let Some((transfer, deadline)) = self.transfer.take() {
            while !transfer.is_done() {
                assert!(Instant::now() < deadline, "display DMA timeout");
            }
            self.bus = Some(transfer.wait());
            self.cs.set_high();
        }
    }
}

fn config(mhz: u32) -> Config {
    Config::default()
        .with_mode(Mode::_0)
        .with_frequency(Rate::from_mhz(mhz))
        .with_min_async_transfer_size(FIFO_THRESHOLD)
}

/// Decode median XPT2046 coordinates from five samples.
#[cfg(any(feature = "room-e32r24p", feature = "board1"))]
pub fn decode_touch(data: &[u8; 23]) -> Option<(i16, i16)> {
    let mut xs = [0; 5];
    let mut ys = [0; 5];
    for i in 0..5 {
        ys[i] = (u16::from_be_bytes([data[4 * i + 1], data[4 * i + 2]]) >> 3 & 0xfff) as i16;
        xs[i] = (u16::from_be_bytes([data[4 * i + 3], data[4 * i + 4]]) >> 3 & 0xfff) as i16;
    }
    xs.sort_unstable();
    ys.sort_unstable();
    let point = (xs[2], ys[2]);
    ((128..=3968).contains(&point.0) && (128..=3968).contains(&point.1)).then_some(point)
}
