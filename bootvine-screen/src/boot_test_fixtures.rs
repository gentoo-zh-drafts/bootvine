use std::time::Duration;

use crate::boot_model::{
    ActiveState, Activity, BootJobs, JobKind, ManagerVocabulary, Phase, TransitionTime,
    UnitDescription, UnitFacts, UnitKind, UnitTimeouts,
};

pub(crate) struct QueuedUnit {
    pub facts: UnitFacts,
    pub activity: Activity,
    pub kind: JobKind,
}

fn fixture_unit_kind(name: &str) -> UnitKind {
    match name.rsplit_once('.').map(|(_, suffix)| suffix) {
        Some("service") => UnitKind::Service,
        Some("target") => UnitKind::Target,
        Some("socket") => UnitKind::Socket,
        Some("mount") => UnitKind::Mount,
        Some("device") => UnitKind::Device,
        Some("swap") => UnitKind::Swap,
        Some("timer") => UnitKind::Timer,
        _ => UnitKind::Other,
    }
}

pub(crate) fn facts(name: &str, after: &[&str]) -> UnitFacts {
    let kind = fixture_unit_kind(name);
    let short_name = match kind {
        UnitKind::Target | UnitKind::Other => name.to_owned(),
        _ => name
            .rsplit_once('.')
            .map_or_else(|| name.to_owned(), |(stem, _)| stem.to_owned()),
    };
    UnitFacts {
        name: name.to_owned(),
        short_name,
        kind,
        description: UnitDescription::Missing,
        after: after.iter().map(ToString::to_string).collect(),
        before: Vec::new(),
        timeouts: UnitTimeouts::default(),
    }
}

pub(crate) fn activating(since: Duration) -> Activity {
    Activity {
        state: ActiveState::Activating,
        inactive_exit: TransitionTime::At(since),
        ..Activity::default()
    }
}

pub(crate) fn waiting(name: &str, after: &[&str]) -> QueuedUnit {
    QueuedUnit {
        facts: facts(name, after),
        activity: Activity::default(),
        kind: JobKind::BringsUp,
    }
}

pub(crate) fn running(name: &str, after: &[&str], since: Duration) -> QueuedUnit {
    QueuedUnit {
        activity: activating(since),
        ..waiting(name, after)
    }
}

pub(crate) const HANDOFF_UNIT: &str = "display-manager.service";

pub(crate) fn test_vocabulary() -> ManagerVocabulary {
    ManagerVocabulary {
        host_milestones: [
            "sysinit.target",
            "basic.target",
            "multi-user.target",
            "graphical.target",
        ]
        .map(str::to_owned)
        .to_vec(),
        shutdown_milestones: ["shutdown.target", "umount.target", "final.target"]
            .map(str::to_owned)
            .to_vec(),
        handoff_unit: HANDOFF_UNIT.to_owned(),
        shell_units: ["emergency.service", "rescue.service"]
            .map(str::to_owned)
            .to_vec(),
        shutdown_successor: "systemd-shutdown".to_owned(),
    }
}

pub(crate) fn queued_boot(
    phase: Phase,
    queued_at: Duration,
    units: impl IntoIterator<Item = QueuedUnit>,
) -> BootJobs {
    let mut state = BootJobs::new(phase, &test_vocabulary());
    units.into_iter().zip(1..).for_each(|(unit, id)| {
        if id == 1 {
            state.set_root(unit.facts.name.clone());
        }
        queue_unit(&mut state, id, unit, queued_at);
    });
    state
}

pub(crate) fn queue_unit(state: &mut BootJobs, id: u32, unit: QueuedUnit, queued_at: Duration) {
    let name = unit.facts.name.clone();
    state.track_unit(unit.facts, unit.activity);
    state.queue_job(id, &name, unit.kind, queued_at);
}
