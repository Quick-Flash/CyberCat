//! Repeatable scheduler workload for bring-up. Generates RGB565 rows and
//! compares pinned reference work with the same work eligible to migrate.

use core::hint::black_box;

use embassy_executor::{
    SendSpawner,
    raw::{release_boot_pin, smp_executor_stats},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_hal::system::Cpu;
use esp_println::println;

use crate::executor;

const JOBS: usize = 2;
const BURST_ROWS: u32 = 192;
const TIMED_ROWS: u32 = 2048;
const INTERVAL: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Default)]
struct Result {
    hash: u32,
    burst_done: u64,
    rows: [u32; 2],
    max_late: u64,
    missed: u32,
}

static START: [Signal<CriticalSectionRawMutex, Instant>; JOBS] = [const { Signal::new() }; JOBS];
static DONE: [Signal<CriticalSectionRawMutex, Result>; JOBS] = [const { Signal::new() }; JOBS];

pub async fn run() -> [u32; 2] {
    let before = executor::idle_us();
    Timer::after_millis(100).await;
    let after = executor::idle_us();
    println!(
        "Scheduler idle sample us PRO={} APP={}",
        after[0].wrapping_sub(before[0]),
        after[1].wrapping_sub(before[1])
    );

    let spawner = SendSpawner::for_current_executor().await;
    let passes = if cfg!(feature = "scheduler-soak") {
        3
    } else {
        1
    };
    let mut missed = [0, 0];
    for _ in 0..passes {
        let reference = measure(spawner, false).await;
        let shared = measure(spawner, true).await;
        for (reference, shared) in reference.into_iter().zip(shared) {
            assert_eq!(reference.hash, shared.hash);
            assert_eq!(reference.rows, [BURST_ROWS + TIMED_ROWS, 0]);
            assert_eq!(shared.rows.iter().sum::<u32>(), BURST_ROWS + TIMED_ROWS);
            missed[0] += reference.missed;
            missed[1] += shared.missed;
        }
        assert!(shared.iter().any(|job| job.rows[1] > 0));
        assert!(shared.iter().any(|job| job.rows[0] > 0));
    }
    println!(
        "Scheduler workload outputs match with one and two workers ({passes} passes); deadline misses={missed:?}"
    );
    missed
}

async fn measure(spawner: SendSpawner, migrate: bool) -> [Result; JOBS] {
    #[cfg(feature = "radio-probe")]
    crate::dma_probe::MEASURING.store(true, core::sync::atomic::Ordering::Release);
    let begin = Instant::now() + Duration::from_millis(20);
    let idle_before = executor::idle_us();
    for (index, start) in START.iter().enumerate() {
        // The completion signal can arrive just before Embassy retires the task.
        loop {
            if let Ok(token) = render_rows(index, migrate) {
                spawner.spawn(token);
                break;
            }
            Timer::after_millis(1).await;
        }
        start.signal(begin);
    }

    let mut results = [Result::default(); JOBS];
    for (result, done) in results.iter_mut().zip(DONE.iter()) {
        *result = with_timeout(Duration::from_secs(15), done.wait())
            .await
            .expect("scheduler workload timed out");
    }
    #[cfg(feature = "radio-probe")]
    crate::dma_probe::MEASURING.store(false, core::sync::atomic::Ordering::Release);

    let elapsed = begin.elapsed().as_micros();
    let idle_after = executor::idle_us();
    let burst = results[0].burst_done.max(results[1].burst_done) - begin.as_micros();
    println!("Scheduler max_task_poll_us={:?}", executor::max_task_us());
    let pro = smp_executor_stats(0);
    let app = smp_executor_stats(1);
    println!(
        "Scheduler shared={} burst_us={} elapsed_us={} idle_us=[{}, {}] max_poll_batch_us={:?}",
        migrate,
        burst,
        elapsed,
        idle_after[0].wrapping_sub(idle_before[0]),
        idle_after[1].wrapping_sub(idle_before[1]),
        executor::max_poll_us(),
    );
    println!(
        "Scheduler jobs {:?}; migrations=[{}, {}] steals=[{}, {}]",
        results, pro.migrations_in, app.migrations_in, pro.tasks_stolen, app.tasks_stolen,
    );
    results
}

#[embassy_executor::task(pool_size = 2)]
async fn render_rows(index: usize, migrate: bool) {
    if migrate {
        // SAFETY: the SendSpawner checks the future. Both jobs own their row
        // buffers and only share thread-safe signals.
        unsafe { release_boot_pin().await };
    }

    let begin = START[index].wait().await;
    Timer::at(begin).await;
    let mut result = Result::default();
    let mut row = [0u16; 240];
    for y in 0..BURST_ROWS {
        render_row(index, y, &mut row, &mut result);
    }
    result.burst_done = Instant::now().as_micros();

    let timed_start = begin + Duration::from_millis(250);
    let mut deadline = timed_start;
    for y in BURST_ROWS..BURST_ROWS + TIMED_ROWS {
        Timer::at(deadline).await;
        let late = (Instant::now() - deadline).as_micros();
        result.max_late = result.max_late.max(late);
        result.missed += u32::from(late >= INTERVAL.as_micros());
        render_row(index, y, &mut row, &mut result);
        deadline += INTERVAL;
    }
    DONE[index].signal(result);
}

fn render_row(index: usize, y: u32, row: &mut [u16; 240], result: &mut Result) {
    let y = black_box(y);
    for (x, pixel) in row.iter_mut().enumerate() {
        let x = x as u32;
        let red = (x + y + index as u32) & 31;
        let green = (x ^ y) & 63;
        let blue = y.wrapping_sub(x) & 31;
        *pixel = ((red << 11) | (green << 5) | blue) as u16;
    }
    #[cfg(feature = "radio-probe")]
    if index == 0 && y.is_multiple_of(16) {
        crate::dma_probe::ROW.signal(*row);
    }
    for &pixel in black_box(row).iter() {
        result.hash = (result.hash ^ u32::from(pixel)).wrapping_mul(0x0100_0193);
    }
    result.rows[usize::from(Cpu::current() == Cpu::AppCpu)] += 1;
}
