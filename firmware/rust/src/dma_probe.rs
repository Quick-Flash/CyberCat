//! Drive the display SPI bus under radio load with both targets deselected.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_hal::{
    dma_tx_buffer,
    gpio::{Level, Output, OutputConfig},
    peripherals::{DMA_SPI2, GPIO13, GPIO14, GPIO15, GPIO33, SPI2},
    spi::{
        Mode,
        master::{Config, Spi},
    },
    time::Rate,
};
pub static TRANSFERS: AtomicU32 = AtomicU32::new(0);
pub static MAX_US: AtomicU32 = AtomicU32::new(0);
pub static MEASURING: AtomicBool = AtomicBool::new(false);
pub static STEADY_MAX_US: AtomicU32 = AtomicU32::new(0);
pub static STEADY_OVER_PERIOD: AtomicU32 = AtomicU32::new(0);

pub static ROW: Signal<CriticalSectionRawMutex, [u16; 240]> = Signal::new();
pub static ROWS_APPLIED: AtomicU32 = AtomicU32::new(0);
pub static COMPLETIONS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

const STRIP_BYTES: usize = 240 * 4 * 2;

#[embassy_executor::task]
pub async fn run(
    spi: SPI2<'static>,
    dma: DMA_SPI2<'static>,
    sck: GPIO14<'static>,
    mosi: GPIO13<'static>,
    display_cs: GPIO15<'static>,
    touch_cs: GPIO33<'static>,
) {
    // Bind the SPI and DMA interrupt handlers during the boot-pinned poll.
    let _display_cs = Output::new(display_cs, Level::High, OutputConfig::default());
    let _touch_cs = Output::new(touch_cs, Level::High, OutputConfig::default());
    let config = Config::default()
        .with_mode(Mode::_0)
        .with_frequency(Rate::from_mhz(40));
    let mut spi = Spi::new(spi, config)
        .unwrap()
        .with_sck(sck)
        .with_mosi(mosi)
        .with_dma(dma)
        .into_async();
    let mut buffer = dma_tx_buffer!(STRIP_BYTES).unwrap();
    buffer.as_mut_slice().fill(0x5a);
    // Keep the non-Send SPI DMA owner on the core that bound the IRQs.
    let interval = Duration::from_millis(5);
    let mut deadline = Instant::now() + interval;
    loop {
        Timer::at(deadline).await;
        if let Some(row) = ROW.try_take() {
            for line in buffer.as_mut_slice().as_chunks_mut::<480>().0 {
                for (pixel, bytes) in row.iter().zip(line.as_chunks_mut::<2>().0) {
                    bytes.copy_from_slice(&pixel.to_be_bytes());
                }
            }
            ROWS_APPLIED.fetch_add(1, Ordering::Relaxed);
        }
        let measuring = MEASURING.load(Ordering::Acquire);
        let started = Instant::now();
        let mut transaction = spi
            .write_buffer(STRIP_BYTES, buffer)
            .map_err(|(error, _, _)| error)
            .unwrap();
        with_timeout(Duration::from_millis(100), transaction.wait_for_done())
            .await
            .expect("display SPI DMA stalled");
        (spi, buffer) = transaction.wait();
        let elapsed = started.elapsed().as_micros() as u32;
        MAX_US.fetch_max(elapsed, Ordering::Relaxed);
        if measuring {
            STEADY_MAX_US.fetch_max(elapsed, Ordering::Relaxed);
            if elapsed as u64 >= interval.as_micros() {
                STEADY_OVER_PERIOD.fetch_add(1, Ordering::Relaxed);
            }
        }
        TRANSFERS.fetch_add(1, Ordering::Relaxed);
        let core = usize::from(esp_hal::system::Cpu::current() == esp_hal::system::Cpu::AppCpu);
        COMPLETIONS[core].fetch_add(1, Ordering::Relaxed);
        deadline = (deadline + interval).max(Instant::now());
    }
}
