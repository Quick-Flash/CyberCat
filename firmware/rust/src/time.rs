//! ESP32 Embassy clock. LACT is the monotonic counter and TIMG0 timer 0
//! delivers the earliest pending deadline to the core that initializes it.

use core::{cell::RefCell, task::Waker};

use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embassy_time_driver::Driver;
use embassy_time_queue_utils::Queue;
use esp_hal::{
    interrupt::{InterruptHandler, Priority},
    time::{Duration, Instant},
    timer::{Timer, timg},
};

struct State {
    alarm: Option<timg::Timer<'static>>,
    queue: Queue,
}

struct TimeDriver(Mutex<CriticalSectionRawMutex, RefCell<State>>);

embassy_time_driver::time_driver_impl!(static DRIVER: TimeDriver = TimeDriver(
    Mutex::new(RefCell::new(State { alarm: None, queue: Queue::new() }))
));

pub fn init(alarm: timg::Timer<'static>) {
    alarm.stop();
    alarm.enable_interrupt(false);
    alarm.enable_auto_reload(false);
    alarm.clear_interrupt();
    Timer::set_interrupt_handler(
        &alarm,
        InterruptHandler::new(alarm_fired, Priority::Priority1),
    );
    DRIVER
        .0
        .lock(|state| state.borrow_mut().alarm = Some(alarm));
}

#[cfg(any(feature = "radio-probe", feature = "network-services"))]
pub fn ready() -> bool {
    DRIVER.0.lock(|state| state.borrow().alarm.is_some())
}

impl State {
    // A single cross-core critical section covers both the task queue and
    // comparator. HAL's LACT read has its own short register latch lock.
    fn rearm(&mut self) {
        let alarm = self
            .alarm
            .as_ref()
            .expect("initialize time driver before starting tasks");
        alarm.stop();
        alarm.enable_interrupt(false);
        alarm.clear_interrupt();

        loop {
            let next = self.queue.next_expiration(DRIVER.now());
            if next == u64::MAX {
                return;
            }
            let remaining = next.saturating_sub(DRIVER.now());
            if remaining != 0 {
                // Long deadlines can rearm in chunks within the counter range.
                alarm
                    .load_value(Duration::from_micros(remaining.min(1 << 40)))
                    .unwrap();
                alarm.enable_interrupt(true);
                alarm.start();
                return;
            }
        }
    }
}

impl Driver for TimeDriver {
    fn now(&self) -> u64 {
        Instant::now().duration_since_epoch().as_micros()
    }

    fn schedule_wake(&self, at: u64, waker: &Waker) {
        self.0.lock(|state| {
            let mut state = state.borrow_mut();
            if state.queue.schedule_wake(at, waker) {
                state.rearm();
            }
        });
    }
}

extern "C" fn alarm_fired() {
    DRIVER.0.lock(|state| state.borrow_mut().rearm());
}
