// Exercise the original activity assertions across the fixture's second boundary.
// §FS-rhei-run-headless.2.2
mod clock_boundary_tests {
    use super::*;

    const SETUP: u64 = 1_796_533_860;

    thread_local! {
        static ADVANCE_AFTER_OBSERVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    struct ClockBoundary {
        previous_clock: Option<u64>,
        previous_boundary: bool,
    }

    impl ClockBoundary {
        fn start() -> Self {
            Self {
                previous_clock: HELD_UNIX_SECS.with(|held| held.replace(Some(SETUP))),
                previous_boundary: ADVANCE_AFTER_OBSERVE.with(|advance| advance.replace(true)),
            }
        }
    }

    impl Drop for ClockBoundary {
        fn drop(&mut self) {
            HELD_UNIX_SECS.with(|held| held.set(self.previous_clock));
            ADVANCE_AFTER_OBSERVE.with(|advance| advance.set(self.previous_boundary));
        }
    }

    // Called only after the real observation, before the caller builds expectations.
    // §FS-rhei-run-headless.2.2
    pub(super) fn after_observe() {
        if ADVANCE_AFTER_OBSERVE.with(std::cell::Cell::get) {
            HELD_UNIX_SECS.with(|held| held.set(Some(SETUP + 1)));
        }
    }

    #[test]
    #[ignore = "red until #849: gate and poll expectations retain the setup instant; implement removes this"]
    fn gate_and_poll_keep_exact_deadlines_across_a_second_boundary() {
        let _clock = ClockBoundary::start();
        a_gate_beside_a_poll_is_waiting_with_both_rows_in_plan_order();
    }

    #[test]
    #[ignore = "red until #849: active work and wait expectations retain the setup instant; implement removes this"]
    fn active_work_and_wait_keep_exact_deadlines_across_a_second_boundary() {
        let _clock = ClockBoundary::start();
        work_beside_a_wait_is_active_and_still_lists_the_wait();
    }

    #[test]
    #[ignore = "red until #849: earliest poll expectations retain the setup instant; implement removes this"]
    fn unlabelled_poll_keeps_the_exact_earliest_deadline_across_a_second_boundary() {
        let _clock = ClockBoundary::start();
        an_unlabelled_poll_reads_poll_backoff_and_the_earliest_deadline_leads();
    }
}
