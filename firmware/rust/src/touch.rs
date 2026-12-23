//! E32R24P XPT2046. Independent SPI3 permits sampling during display DMA.

use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, signal::Signal,
};
use embassy_time::{Instant, Timer};
use embedded_hal::spi::SpiBus;
use esp_hal::{
    gpio::{Input, InputConfig, Level, Output, OutputConfig},
    peripherals::{GPIO25, GPIO32, GPIO33, GPIO36, GPIO39, SPI3},
    spi::{
        Mode,
        master::{Config, Spi},
    },
    time::Rate,
};

pub type Point = (i16, i16);

#[cfg_attr(feature = "board1", allow(dead_code))] // that board reads touch through the panel bus
#[derive(Clone, Copy)]
pub struct Sample {
    pub raw: Option<Point>,
    pub at: Instant,
}

pub static EDGES: Channel<CriticalSectionRawMutex, Sample, 8> = Channel::new();
pub static SAMPLE: Signal<CriticalSectionRawMutex, Sample> = Signal::new();

#[embassy_executor::task]
pub async fn sample(
    spi: SPI3<'static>,
    sck: GPIO25<'static>,
    mosi: GPIO32<'static>,
    miso: GPIO39<'static>,
    cs: GPIO33<'static>,
    irq: GPIO36<'static>,
) {
    let mut spi = Spi::new(
        spi,
        Config::default()
            .with_mode(Mode::_0)
            .with_frequency(Rate::from_mhz(1)),
    )
    .unwrap()
    .with_sck(sck)
    .with_mosi(mosi)
    .with_miso(miso);
    let mut cs = Output::new(cs, Level::High, OutputConfig::default());
    let irq = Input::new(irq, InputConfig::default());
    let mut pressed = false;
    let mut stable = 0;
    esp_println::println!(
        "Touch sampler initialized on {:?}",
        esp_hal::system::Cpu::current()
    );
    // make_send().spawn() proves this future is Send. SPI3 uses blocking
    // transfers, so after initialization either worker can sample input.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let at = Instant::now();
        let mut raw = None;
        if irq.is_low() {
            let mut data = [0u8; 23];
            for pair in data[..20].as_chunks_mut::<4>().0 {
                pair[0] = 0x91; // Y
                pair[2] = 0xd1; // X
            }
            data[20] = 0x80; // return to pen IRQ mode
            cs.set_low();
            spi.transfer_in_place(&mut data).unwrap();
            cs.set_high();
            raw = crate::panel::decode_touch(&data);
        }
        let down = raw.is_some();
        if down == pressed {
            stable = 0;
        } else {
            stable += 1;
            if stable == 2 {
                pressed = down;
                stable = 0;
                EDGES.send(Sample { raw, at }).await;
            }
        }
        if pressed && down {
            SAMPLE.signal(Sample { raw, at });
        }
        Timer::after_millis(4).await;
    }
}

#[derive(Clone, Copy)]
pub struct Calibration {
    swapped: bool,
    min: Point,
    max: Point,
}

impl Calibration {
    pub fn from_corners([tl, tr, bl, br]: [Point; 4]) -> Option<Self> {
        let swapped = (tr.1 - tl.1).abs() > (tr.0 - tl.0).abs();
        let orient = |(a, b)| if swapped { (b, a) } else { (a, b) };
        let [tl, tr, bl, br] = [tl, tr, bl, br].map(orient);
        // Each edge should be roughly parallel to an axis after orientation.
        // Reject misordered taps and touches in the middle of the screen.
        if (tl.1 - tr.1).abs() > 440
            || (bl.1 - br.1).abs() > 440
            || (tl.0 - bl.0).abs() > 440
            || (tr.0 - br.0).abs() > 440
        {
            return None;
        }
        let min = ((tl.0 + bl.0) / 2, (tl.1 + tr.1) / 2);
        let max = ((tr.0 + br.0) / 2, (bl.1 + br.1) / 2);
        ((max.0 - min.0).abs() > 500 && (max.1 - min.1).abs() > 500).then_some(Self {
            swapped,
            min,
            max,
        })
    }

    pub fn map(self, (mut x, mut y): Point) -> Point {
        if self.swapped {
            core::mem::swap(&mut x, &mut y);
        }
        let scale = |value: i16, lo: i16, hi: i16, dimension: i32| {
            (16 + i32::from(value - lo) * (dimension - 33) / i32::from(hi - lo))
                .clamp(0, dimension - 1) as i16
        };
        (
            scale(x, self.min.0, self.max.0, 240),
            scale(y, self.min.1, self.max.1, 320),
        )
    }
}
