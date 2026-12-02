use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveState {
    #[default]
    Unknown,
    Activating,
    Active,
    Deactivating,
    Reloading,
    Failed,
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobResult {
    Done,
    Skipped,
    Canceled,
    Collected,
    Timeout,
    Dependency,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeLimit {
    Within(Duration),
    #[default]
    Unlimited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunDeadline {
    At(Duration),
    Unlimited,
}

impl TimeLimit {
    pub(super) fn deadline_from(self, started_at: Duration) -> RunDeadline {
        match self {
            Self::Within(limit) => RunDeadline::At(started_at + limit),
            Self::Unlimited => RunDeadline::Unlimited,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionTime {
    At(Duration),
    #[default]
    Unreported,
}

impl TransitionTime {
    fn or(self, earlier_report: Self) -> Self {
        match self {
            Self::At(_) => self,
            Self::Unreported => earlier_report,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UnitDescription {
    Text(String),
    #[default]
    Missing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitTimeouts {
    pub start: TimeLimit,
    pub stop: TimeLimit,
    pub job: TimeLimit,
    pub job_running: TimeLimit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitFacts {
    pub name: String,
    pub short_name: String,
    pub kind: UnitKind,
    pub description: UnitDescription,
    pub after: Vec<String>,
    pub before: Vec<String>,
    pub timeouts: UnitTimeouts,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    pub state: ActiveState,
    pub inactive_exit: TransitionTime,
    pub active_enter: TransitionTime,
    pub active_exit: TransitionTime,
}

impl Activity {
    pub(super) fn merge(self, newer: Self) -> Self {
        Self {
            state: match newer.state {
                ActiveState::Unknown => self.state,
                known_state => known_state,
            },
            inactive_exit: newer.inactive_exit.or(self.inactive_exit),
            active_enter: newer.active_enter.or(self.active_enter),
            active_exit: newer.active_exit.or(self.active_exit),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    TakesDown,
    Unknown,
    BringsUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    Service,
    Target,
    Socket,
    Mount,
    Automount,
    Device,
    Swap,
    Path,
    Timer,
    Slice,
    Scope,
    Other,
}

impl UnitKind {
    #[must_use]
    pub fn tag(self) -> Option<&'static str> {
        match self {
            Self::Service | Self::Target | Self::Other => None,
            Self::Socket => Some("Socket"),
            Self::Mount => Some("Mount"),
            Self::Automount => Some("Automount"),
            Self::Device => Some("Device"),
            Self::Swap => Some("Swap"),
            Self::Path => Some("Path"),
            Self::Timer => Some("Timer"),
            Self::Slice => Some("Slice"),
            Self::Scope => Some("Scope"),
        }
    }
}

fn description_label(facts: &UnitFacts) -> Option<&String> {
    match (&facts.description, facts.kind) {
        (
            UnitDescription::Text(description),
            UnitKind::Device | UnitKind::Mount | UnitKind::Swap | UnitKind::Automount,
        ) => Some(description),
        _ => None,
    }
}

pub(super) fn display_label(facts: &UnitFacts) -> String {
    description_label(facts).map_or_else(|| facts.short_name.clone(), Clone::clone)
}

pub(super) fn summary(facts: &UnitFacts) -> UnitDescription {
    let UnitDescription::Text(description) = &facts.description else {
        return UnitDescription::Missing;
    };
    if description_label(facts).is_some()
        || *description == facts.name
        || description.eq_ignore_ascii_case(&display_label(facts))
    {
        return UnitDescription::Missing;
    }
    facts.description.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_test_fixtures::{facts, waiting};

    #[test]
    fn labels_use_the_short_name_unless_a_device_is_described() {
        assert_eq!(display_label(&facts("docker.socket", &[])), "docker");
        assert_eq!(display_label(&facts("basic.target", &[])), "basic.target");
        assert_eq!(
            display_label(
                &waiting("dev-sda.device", &[])
                    .described("Samsung SSD")
                    .facts
            ),
            "Samsung SSD"
        );
        assert_eq!(UnitKind::Socket.tag(), Some("Socket"));
        assert_eq!(UnitKind::Target.tag(), None);
    }

    #[test]
    fn descriptions_that_repeat_the_label_are_dropped() {
        let described = |name: &str, description: &str| {
            summary(&waiting(name, &[]).described(description).facts)
        };
        assert_eq!(
            described("multi-user.target", "Multi-User System"),
            UnitDescription::Text("Multi-User System".to_owned())
        );
        assert_eq!(
            described("greetd.service", "greetd.service"),
            UnitDescription::Missing
        );
        assert_eq!(
            described("greetd.service", "Greetd"),
            UnitDescription::Missing
        );
        assert_eq!(
            described("dev-sda.device", "Samsung SSD"),
            UnitDescription::Missing
        );
        assert_eq!(described("demo.service", ""), UnitDescription::Missing);
    }
}
