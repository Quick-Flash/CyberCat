//! Watermark the inactive part of each worker's stack at worker entry.

use core::{
    arch::asm,
    sync::atomic::{AtomicU32, Ordering},
};

use esp_hal::system::Stack;

const GUARD_RESERVE: u32 = 256;
const LIVE_FRAME_RESERVE: u32 = 256;
const MARKER: u32 = 0xa5c3_3c5a;

static LOW: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static TOP: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static PAINT_END: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

pub fn register_app<const N: usize>(stack: &mut Stack<N>) {
    LOW[1].store(stack.bottom() as u32, Ordering::Relaxed);
    TOP[1].store(stack.top() as u32, Ordering::Relaxed);
}

pub fn paint(core: usize) {
    if core == 0 {
        unsafe extern "C" {
            static _stack_end_cpu0: u32;
            static _stack_start_cpu0: u32;
        }
        LOW[0].store((&raw const _stack_end_cpu0) as u32, Ordering::Relaxed);
        TOP[0].store((&raw const _stack_start_cpu0) as u32, Ordering::Relaxed);
    }

    let low = LOW[core].load(Ordering::Relaxed) + GUARD_RESERVE;
    let limit: u32;
    // SAFETY: called once by the owning worker before it starts tasks. A1 is
    // the Xtensa stack pointer. Paint only below its active frame and register
    // spill area, above the HAL guard, with local interrupts masked.
    unsafe {
        asm!(
            "rsil {ps}, 15",
            "sub {limit}, a1, {reserve}",
            "mov {cursor}, {low}",
            "2:",
            "bgeu {cursor}, {limit}, 3f",
            "s32i {pattern}, {cursor}, 0",
            "addi {cursor}, {cursor}, 4",
            "j 2b",
            "3:",
            "wsr.ps {ps}",
            "rsync",
            ps = out(reg) _,
            cursor = out(reg) _,
            limit = out(reg) limit,
            reserve = in(reg) LIVE_FRAME_RESERVE,
            low = in(reg) low,
            pattern = in(reg) MARKER,
            options(nostack),
        );
    }
    PAINT_END[core].store(limit, Ordering::Relaxed);
}

pub fn watermark(core: usize) -> (u32, u32) {
    let bottom = LOW[core].load(Ordering::Relaxed);
    let top = TOP[core].load(Ordering::Relaxed);
    let end = PAINT_END[core].load(Ordering::Relaxed);
    let low = bottom + GUARD_RESERVE;
    assert!(low < end && end <= top);
    let first_dirty: u32;
    // SAFETY: this runs on the owner. The assembly scans the initialized
    // watermark area without using the stack or allowing local preemption.
    unsafe {
        asm!(
            "rsil {ps}, 15",
            "mov {cursor}, {low}",
            "2:",
            "bgeu {cursor}, {end}, 3f",
            "l32i {word}, {cursor}, 0",
            "bne {word}, {pattern}, 3f",
            "addi {cursor}, {cursor}, 4",
            "j 2b",
            "3:",
            "wsr.ps {ps}",
            "rsync",
            ps = out(reg) _,
            cursor = out(reg) first_dirty,
            word = out(reg) _,
            low = in(reg) low,
            end = in(reg) end,
            pattern = in(reg) MARKER,
            options(nostack),
        );
    }
    assert!(
        first_dirty > low,
        "worker reached stack watermark guard reserve"
    );
    (top - first_dirty, top - bottom)
}
