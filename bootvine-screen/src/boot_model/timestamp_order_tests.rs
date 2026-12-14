use std::time::Duration;

use super::{BootChange, BootJobs, Phase, RunEnding};
use crate::boot_test_fixtures::{queued_boot, running, test_vocabulary, waiting};

const ORIGIN: Duration = Duration::from_secs(20);
const BEFORE_ORIGIN: Duration = Duration::from_secs(5);

#[test]
fn a_manager_exit_reported_before_the_origin_is_kept_at_the_origin() {
    let mut state = BootJobs::new(Phase::Shutdown, &test_vocabulary());
    state.update(BootChange::SetOrigin(ORIGIN));
    state.update(BootChange::ManagerExited { at: BEFORE_ORIGIN });
    assert_eq!(state.run_ending, RunEnding::ManagerExited { at: ORIGIN });
}

#[test]
fn a_root_switch_reported_before_the_origin_is_reached_at_the_origin() {
    let mut state = BootJobs::new(Phase::Initrd, &test_vocabulary());
    state.update(BootChange::SetOrigin(ORIGIN));
    state.update(BootChange::SwitchRoot { at: BEFORE_ORIGIN });
    let switched_stage = state
        .finished_stages
        .last()
        .expect("switching root finishes a stage");
    assert_eq!(
        (switched_stage.started_at, switched_stage.reached_at),
        (ORIGIN, ORIGIN)
    );
}

#[test]
fn the_screen_clock_catches_up_with_every_reported_timestamp() {
    let state = queued_boot(
        Phase::Host,
        Duration::from_secs(30),
        [
            waiting("multi-user.target", &["docker.service"]),
            running("docker.service", &[], Duration::from_secs(45)),
        ],
    );
    assert_eq!(
        state.screen_clock(Duration::from_secs(10)),
        Duration::from_secs(45)
    );
    assert_eq!(
        state.screen_clock(Duration::from_secs(60)),
        Duration::from_secs(60)
    );
}
