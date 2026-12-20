//! One forked Embassy worker per ESP32 core.

#[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
use core::arch::asm;
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_executor::{Spawner, raw::Executor};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embassy_time::Instant;
use esp_hal::interrupt::software::SoftwareInterrupt;
use esp_hal::interrupt::{InterruptHandler, Priority};
use esp_hal::peripherals::{FROM_CPU_INTR2, FROM_CPU_INTR3};

#[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
static PENDING: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
pub static APP_IDLE: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
struct IdleTime {
    total: u32,
    since: Option<Instant>,
}

static IDLE_TIME: [Mutex<CriticalSectionRawMutex, Cell<IdleTime>>; 2] = [const {
    Mutex::new(Cell::new(IdleTime {
        total: 0,
        since: None,
    }))
}; 2];
static MAX_POLL_US: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

pub fn idle_us() -> [u32; 2] {
    IDLE_TIME.each_ref().map(|slot| {
        slot.lock(|slot| {
            let idle = slot.get();
            idle.total.wrapping_add(
                idle.since
                    .map_or(0, |start| start.elapsed().as_micros() as u32),
            )
        })
    })
}

pub fn max_poll_us() -> [u32; 2] {
    MAX_POLL_US
        .each_ref()
        .map(|counter| counter.load(Ordering::Relaxed))
}

#[unsafe(export_name = "__pender")]
fn pend(context: *mut ()) {
    let core = context as usize;
    #[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
    PENDING[core].store(true, Ordering::Release);
    // SAFETY: each line belongs to its worker. These handles only raise the line.
    if core == 0 {
        SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() }).raise();
    } else {
        SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() }).raise();
    }
}

extern "C" fn ack_pro() {
    // SAFETY: only acknowledges the PRO worker's software interrupt.
    SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() }).reset();
    #[cfg(any(feature = "radio-probe", feature = "network-services"))]
    wake_thread(0);
}

extern "C" fn ack_app() {
    // SAFETY: only acknowledges the APP worker's software interrupt.
    SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() }).reset();
    #[cfg(any(feature = "radio-probe", feature = "network-services"))]
    wake_thread(1);
}

pub fn run(executor: &'static Executor, core: usize, start: impl FnOnce(Spawner)) -> ! {
    // SAFETY: each worker binds its dedicated line once, on its own CPU.
    if core == 0 {
        SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() })
            .set_interrupt_handler(InterruptHandler::new(ack_pro, Priority::Priority1));
    } else {
        SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() })
            .set_interrupt_handler(InterruptHandler::new(ack_app, Priority::Priority1));
    }

    crate::stack::paint(core);
    start(executor.spawner());
    loop {
        let poll_started = Instant::now();
        // SAFETY: only this worker polls its executor. Interrupt handlers only acknowledge wakes.
        let idle = unsafe { executor.poll() };
        MAX_POLL_US[core].fetch_max(poll_started.elapsed().as_micros() as u32, Ordering::Relaxed);
        if idle {
            if core == 1 {
                APP_IDLE.store(true, Ordering::Release);
            }
            let idle_started = Instant::now();
            IDLE_TIME[core].lock(|slot| {
                slot.set(IdleTime {
                    since: Some(idle_started),
                    ..slot.get()
                });
            });
            wait(core);
            executor.clear_idle();
            let elapsed = idle_started.elapsed().as_micros() as u32;
            IDLE_TIME[core].lock(|slot| {
                slot.set(IdleTime {
                    total: slot.get().total.wrapping_add(elapsed),
                    since: None,
                });
            });
            if core == 1 {
                APP_IDLE.store(false, Ordering::Release);
            }
        }
    }
}

#[cfg(not(any(feature = "radio-probe", feature = "network-services")))]
#[inline(always)]
fn wait(core: usize) {
    let pending = &PENDING[core];
    // SAFETY: runs at thread level. Mask level-one IRQs before checking the flag.
    // WAITI lowers the level and sleeps atomically, so a racing IRQ wakes this core.
    unsafe {
        asm!("rsil {previous}, 1", previous = out(reg) _);
        if pending.swap(false, Ordering::AcqRel) {
            // We entered with interrupts enabled. Restore thread level without sleeping.
            asm!("rsil {previous}, 0", previous = out(reg) _);
        } else {
            asm!("waiti 0");
        }
    }
}

// Embassy's trace calls bracket each task poll on its executing core. Keep
// this separate from the batch timer, which spans all ready polls.
static TASK_STARTED_US: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static MAX_TASK_US: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

pub fn max_task_us() -> [u32; 2] {
    MAX_TASK_US
        .each_ref()
        .map(|counter| counter.load(Ordering::Relaxed))
}

fn trace_core_index() -> usize {
    usize::from(esp_hal::system::Cpu::current() == esp_hal::system::Cpu::AppCpu)
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_begin(_: u32, _: u32) {
    TASK_STARTED_US[trace_core_index()].store(Instant::now().as_micros() as u32, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_end(_: u32, _: u32) {
    let core = trace_core_index();
    let now = Instant::now().as_micros() as u32;
    let elapsed = now.wrapping_sub(TASK_STARTED_US[core].load(Ordering::Relaxed));
    MAX_TASK_US[core].fetch_max(elapsed, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
fn _embassy_trace_poll_start(_: u32) {}

#[unsafe(no_mangle)]
fn _embassy_trace_task_new(_: u32, _: u32) {}

#[unsafe(no_mangle)]
fn _embassy_trace_task_end(_: u32, _: u32) {}

#[unsafe(no_mangle)]
fn _embassy_trace_task_ready_begin(_: u32, _: u32) {}

#[unsafe(no_mangle)]
fn _embassy_trace_executor_idle(_: u32) {}

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
use esp_radio_rtos_driver::semaphore::{SemaphoreHandle, SemaphoreKind};
#[cfg(any(feature = "radio-probe", feature = "network-services"))]
static SEMAPHORES: static_cell::StaticCell<[SemaphoreHandle; 2]> = static_cell::StaticCell::new();
#[cfg(any(feature = "radio-probe", feature = "network-services"))]
static SEMAPHORE_REFS: core::sync::atomic::AtomicPtr<[SemaphoreHandle; 2]> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
pub fn init_semaphores() {
    let semaphores = SEMAPHORES.init(core::array::from_fn(|_| {
        SemaphoreHandle::new(SemaphoreKind::Counting { max: 1, initial: 0 })
    }));
    SEMAPHORE_REFS.store(semaphores, Ordering::Release);
}

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
fn semaphore(core: usize) -> &'static SemaphoreHandle {
    let ptr = SEMAPHORE_REFS.load(Ordering::Acquire);
    assert!(!ptr.is_null());
    // SAFETY: initialized before either worker installs IRQs, and retained forever.
    unsafe { &(&*ptr)[core] }
}

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
fn wake_thread(core: usize) {
    let mut reschedule = false;
    semaphore(core).try_give_from_isr(Some(&mut reschedule));
    if reschedule {
        esp_radio_rtos_driver::yield_task_from_isr();
    }
}

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
fn wait(core: usize) {
    semaphore(core).take(None);
}
