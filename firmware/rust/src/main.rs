#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]
#![cfg_attr(feature = "room-e32r24p", feature(core_float_math))]

#[cfg(feature = "room-e32r24p")]
extern crate alloc;

#[cfg(feature = "room-e32r24p")]
mod art;
#[cfg(feature = "room-e32r24p")]
mod ble_gatt;
#[cfg(feature = "room-e32r24p")]
mod board;
#[cfg(feature = "room-e32r24p")]
mod clock;
#[cfg(feature = "room-e32r24p")]
mod companion;
#[cfg(feature = "room-e32r24p")]
mod demo;
#[cfg(all(feature = "radio-probe", not(feature = "room-e32r24p")))]
mod dma_probe;
// Its measurements are read only by the scheduler workload, which the room build leaves out.
#[cfg_attr(feature = "room-e32r24p", allow(dead_code))]
mod executor;
#[cfg(feature = "room-e32r24p")]
mod ota;
#[cfg(feature = "room-e32r24p")]
mod recovery_update;
#[cfg(feature = "room-e32r24p")]
mod update_manifest;
#[cfg(feature = "room-e32r24p")]
#[rustfmt::skip] // generated
mod fonts;
#[cfg(feature = "room-e32r24p")]
mod gfx;
#[cfg(feature = "room-e32r24p")]
#[rustfmt::skip] // generated
mod icons;
#[cfg(feature = "room-e32r24p")]
mod life;
#[cfg(feature = "room-e32r24p")]
mod math;
#[cfg(feature = "room-e32r24p")]
mod panel;
#[cfg(feature = "room-e32r24p")]
mod pet;
#[cfg(any(feature = "radio-probe", feature = "network-services"))]
mod radio;
#[cfg(feature = "room-e32r24p")]
mod save;
#[cfg(feature = "room-e32r24p")]
mod setup_dhcp;
// Its measurements are read only by the scheduler workload, which the room build leaves out.
#[cfg_attr(feature = "room-e32r24p", allow(dead_code))]
mod stack;
#[cfg(feature = "room-e32r24p")]
mod sys;
mod time;
#[cfg(feature = "room-e32r24p")]
mod touch;
#[cfg(feature = "room-e32r24p")]
mod tz;
#[cfg(feature = "room-e32r24p")]
mod ui;
#[cfg(not(feature = "room-e32r24p"))]
mod workload;

#[cfg(not(feature = "room-e32r24p"))]
use core::sync::atomic::Ordering;

use embassy_executor::raw::Executor;
#[cfg(not(feature = "room-e32r24p"))]
use embassy_executor::raw::{release_boot_pin, smp_executor_stats};
#[cfg(not(feature = "room-e32r24p"))]
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
#[cfg(not(feature = "room-e32r24p"))]
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_backtrace as _;
#[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
use esp_hal::system::CpuControl;
use esp_hal::system::{Cpu, Stack};
use esp_println::println;
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

#[cfg(feature = "room-e32r24p")]
static APP_STACK: StaticCell<Stack<12288>> = StaticCell::new();
#[cfg(not(feature = "room-e32r24p"))]
static APP_STACK: StaticCell<Stack<4096>> = StaticCell::new();
static PRO_EXECUTOR: StaticCell<Executor> = StaticCell::new();
static APP_EXECUTOR: StaticCell<Executor> = StaticCell::new();

#[cfg(not(feature = "room-e32r24p"))]
static READY: Signal<CriticalSectionRawMutex, ()> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static RESUME: Signal<CriticalSectionRawMutex, ()> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static COMPLETE: Signal<CriticalSectionRawMutex, Cpu> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static PING: Signal<CriticalSectionRawMutex, u32> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static PONG: Signal<CriticalSectionRawMutex, u32> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static STACK_REQUEST: Signal<CriticalSectionRawMutex, ()> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
static STACK_REPLY: Signal<CriticalSectionRawMutex, (u32, u32)> = Signal::new();
#[cfg(not(feature = "room-e32r24p"))]
const WAKE_ROUNDS: u32 = 1024;

#[esp_hal::main]
fn main() -> ! {
    let peripherals =
        esp_hal::init(esp_hal::Config::default().with_cpu_clock(esp_hal::clock::CpuClock::max()));
    #[cfg(feature = "room-e32r24p")]
    let serial = esp_hal::uart::Uart::new(peripherals.UART0, Default::default())
        .unwrap()
        .with_rx(peripherals.GPIO3)
        .with_tx(peripherals.GPIO1);
    let embassy_alarm = esp_hal::timer::timg::TimerGroup::new(peripherals.TIMG0).timer0;
    #[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
    time::init(embassy_alarm);
    println!("CyberCat Rust boot on {:?}", Cpu::current());

    let app_stack = APP_STACK.init_with(Stack::new);
    stack::register_app(app_stack);

    let app_tasks = move |spawner: embassy_executor::Spawner| {
        #[cfg(feature = "room-e32r24p")]
        spawner.spawn(radio::run(peripherals.WIFI, peripherals.BT).unwrap());
        #[cfg(all(feature = "room-e32r24p", not(feature = "board1")))]
        spawner.make_send().spawn(
            touch::sample(
                peripherals.SPI3,
                peripherals.GPIO25,
                peripherals.GPIO32,
                peripherals.GPIO39,
                peripherals.GPIO33,
                peripherals.GPIO36,
            )
            .unwrap(),
        );
        #[cfg(not(feature = "room-e32r24p"))]
        spawner.spawn(wake_responder().unwrap());
    };

    #[cfg(any(feature = "radio-probe", feature = "network-services"))]
    {
        #[cfg(feature = "room-e32r24p")]
        {
            // Preserve the larger E32R24P rendering buffers and PRO stack margin: the PRO
            // stack gets what static data leaves, so none of this heap is static data.
            #[cfg(not(any(feature = "board1", feature = "board2")))]
            esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 61 * 1024);
            #[cfg(any(feature = "board1", feature = "board2"))]
            {
                esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 72 * 1024);
                esp_alloc::heap_allocator!(size: 10 * 1024);
            }
        }
        #[cfg(not(feature = "room-e32r24p"))]
        esp_alloc::heap_allocator!(size: 72 * 1024);
        let timer = esp_hal::timer::timg::TimerGroup::new(peripherals.TIMG1).timer0;
        esp_rtos::start(timer);
        executor::init_semaphores();
        esp_rtos::start_second_core(peripherals.CPU_CTRL, app_stack, move || {
            time::init(embassy_alarm);
            run_app(app_tasks);
        });
        let delay = esp_hal::delay::Delay::new();
        for _ in 0..100 {
            if time::ready() {
                break;
            }
            delay.delay_millis(1);
        }
        assert!(time::ready(), "APP timer setup did not finish");
    }
    #[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
    let mut cpu_control = CpuControl::new(peripherals.CPU_CTRL);
    #[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
    let _app_core = cpu_control
        .start_app_core(app_stack, move || run_app(app_tasks))
        .expect("start second core");

    println!("Embassy worker on {:?}", Cpu::current());
    executor::run(
        PRO_EXECUTOR.init(Executor::new_for_core(core::ptr::null_mut(), 0)),
        0,
        |spawner| {
            #[cfg(all(
                not(feature = "room-e32r24p"),
                any(feature = "radio-probe", feature = "network-services")
            ))]
            spawner.spawn(radio::run(peripherals.WIFI, peripherals.BT).unwrap());
            #[cfg(all(feature = "radio-probe", not(feature = "room-e32r24p")))]
            spawner.spawn(
                dma_probe::run(
                    peripherals.SPI2,
                    peripherals.DMA_SPI2,
                    peripherals.GPIO14,
                    peripherals.GPIO13,
                    peripherals.GPIO15,
                    peripherals.GPIO33,
                )
                .unwrap(),
            );
            #[cfg(feature = "room-e32r24p")]
            {
                #[allow(unused_mut)]
                let mut panel = panel::Panel::new(
                    peripherals.SPI2,
                    peripherals.DMA_SPI2,
                    peripherals.GPIO2,
                    peripherals.GPIO14,
                    peripherals.GPIO13,
                    peripherals.GPIO12,
                    peripherals.GPIO15,
                );
                #[cfg(feature = "board1")]
                panel.attach_touch(peripherals.GPIO33, peripherals.GPIO36);
                use esp_hal::gpio::Pin;
                #[cfg(feature = "board1")]
                let backlight = peripherals.GPIO27.degrade();
                #[cfg(not(feature = "board1"))]
                let backlight = peripherals.GPIO21.degrade();
                #[cfg(any(feature = "board1", feature = "board2"))]
                let red = peripherals.GPIO4.degrade();
                #[cfg(not(any(feature = "board1", feature = "board2")))]
                let red = peripherals.GPIO22.degrade();
                spawner.spawn(
                    demo::run(
                        panel,
                        peripherals.LEDC,
                        backlight,
                        [
                            red,
                            peripherals.GPIO16.degrade(),
                            peripherals.GPIO17.degrade(),
                        ],
                        peripherals.FLASH,
                        serial,
                    )
                    .unwrap(),
                );
            }
            #[cfg(not(feature = "room-e32r24p"))]
            {
                spawner.make_send().spawn(migration_probe().unwrap());
                spawner.spawn(check_migration().unwrap());
            }
        },
    );
}

fn run_app(start: impl FnOnce(embassy_executor::Spawner)) {
    println!("Embassy worker on {:?}", Cpu::current());
    executor::run(
        APP_EXECUTOR.init(Executor::new_for_core(core::ptr::dangling_mut::<()>(), 1)),
        1,
        start,
    );
}

#[cfg(not(feature = "room-e32r24p"))]
#[embassy_executor::task]
async fn migration_probe() {
    // SAFETY: this future contains only Send values and uses shared signals.
    unsafe { release_boot_pin().await };
    println!("Migration probe first poll on {:?}", Cpu::current());
    READY.signal(());
    RESUME.wait().await;
    let core = Cpu::current();
    println!("Migration probe resumed on {:?}", core);
    let deadline = Instant::now() + Duration::from_millis(10);
    Timer::at(deadline).await;
    let now = Instant::now();
    assert!(now >= deadline);
    println!(
        "Timer after migration on {:?}, {} us late",
        Cpu::current(),
        (now - deadline).as_micros()
    );
    COMPLETE.signal(core);
}

#[cfg(not(feature = "room-e32r24p"))]
#[embassy_executor::task]
async fn check_migration() {
    // This diagnostic stays on the PRO worker, so the reply proves a wake in both directions.
    READY.wait().await;
    for _ in 0..100 {
        if executor::APP_IDLE.load(Ordering::Acquire) {
            RESUME.signal(());
            assert_eq!(
                with_timeout(Duration::from_secs(1), COMPLETE.wait())
                    .await
                    .unwrap(),
                Cpu::AppCpu
            );
            let migrations = smp_executor_stats(1).migrations_in;
            assert!(migrations > 0);
            println!("CyberCat Embassy cross-core wake and migration OK ({migrations})");
            for sequence in 0..WAKE_ROUNDS {
                PING.signal(sequence);
                assert_eq!(
                    with_timeout(Duration::from_secs(1), PONG.wait())
                        .await
                        .unwrap(),
                    sequence
                );
            }
            println!("CyberCat Embassy {WAKE_ROUNDS} cross-core wake round trips OK");
            #[cfg(feature = "radio-probe")]
            with_timeout(Duration::from_secs(10), radio::READY.wait())
                .await
                .expect("radio startup");
            #[cfg(feature = "radio-probe")]
            let scan_start = radio::SCANS.load(Ordering::Relaxed);
            let missed = workload::run().await;
            STACK_REQUEST.signal(());
            let app = with_timeout(Duration::from_secs(1), STACK_REPLY.wait())
                .await
                .unwrap();
            let pro = stack::watermark(0);
            println!(
                "CyberCat worker stack high-water bytes PRO={}/{} APP={}/{}",
                pro.0, pro.1, app.0, app.1
            );
            #[cfg(feature = "radio-probe")]
            {
                let scans = radio::SCANS.load(Ordering::Relaxed) - scan_start;
                let transfers = dma_probe::TRANSFERS.load(Ordering::Relaxed);
                let applied = dma_probe::ROWS_APPLIED.load(Ordering::Relaxed);
                let completions = dma_probe::COMPLETIONS
                    .each_ref()
                    .map(|counter| counter.load(Ordering::Relaxed));
                let scan_cores = radio::SCAN_CORES
                    .each_ref()
                    .map(|counter| counter.load(Ordering::Relaxed));
                assert!(scans > 0 && applied > 0);
                println!(
                    "CyberCat DMA used {applied} rendered rows; DMA completions {completions:?}, Wi-Fi scans {scan_cores:?} per core"
                );

                println!(
                    "CyberCat coexistence: {scans} Wi-Fi scans (max {} APs), BLE enabled, {transfers} SPI DMA strips",
                    radio::MAX_APS.load(Ordering::Relaxed),
                );
                println!(
                    "CyberCat DMA max {} us overall, {} us during workload ({} over 5 ms), minimum sampled heap {} bytes",
                    dma_probe::MAX_US.load(Ordering::Relaxed),
                    dma_probe::STEADY_MAX_US.load(Ordering::Relaxed),
                    dma_probe::STEADY_OVER_PERIOD.load(Ordering::Relaxed),
                    radio::MIN_HEAP_FREE.load(Ordering::Relaxed),
                );
            }
            #[cfg(not(feature = "radio-probe"))]
            assert_eq!(missed[0], 0, "single worker missed deadlines");
            assert_eq!(missed[1], 0, "shared workers missed deadlines");
            return;
        }
        Timer::after_millis(1).await;
    }
    panic!("APP worker did not reach idle");
}

#[cfg(not(feature = "room-e32r24p"))]
#[embassy_executor::task]
async fn wake_responder() {
    // This diagnostic stays on APP so every reply crosses cores.
    for _ in 0..WAKE_ROUNDS {
        PONG.signal(PING.wait().await);
    }
    STACK_REQUEST.wait().await;
    STACK_REPLY.signal(stack::watermark(1));
}
