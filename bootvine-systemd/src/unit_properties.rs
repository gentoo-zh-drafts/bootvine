use std::time::Duration;

use bootvine_screen::boot_model::{
    ActiveState, Activity, TimeLimit, TransitionTime, UnitDescription, UnitFacts, UnitKind,
    UnitTimeouts,
};
use zbus::{DeserializeDict, Type};

use crate::systemd_names::{active_state_from, systemd_unit_facts, systemd_unit_kind};

const SERVICE_INTERFACE: &str = "org.freedesktop.systemd1.Service";
const MOUNT_INTERFACE: &str = "org.freedesktop.systemd1.Mount";
const SWAP_INTERFACE: &str = "org.freedesktop.systemd1.Swap";
const SOCKET_INTERFACE: &str = "org.freedesktop.systemd1.Socket";

#[derive(Debug, Default, DeserializeDict, Type)]
#[zbus(signature = "dict", rename_all = "PascalCase")]
pub(crate) struct UnitProperties {
    pub(crate) id: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) after: Option<Vec<String>>,
    pub(crate) before: Option<Vec<String>>,
    pub(crate) active_state: Option<String>,
    pub(crate) inactive_exit_timestamp_monotonic: Option<u64>,
    pub(crate) active_enter_timestamp_monotonic: Option<u64>,
    pub(crate) active_exit_timestamp_monotonic: Option<u64>,
    pub(crate) job_timeout_u_sec: Option<u64>,
    pub(crate) job_running_timeout_u_sec: Option<u64>,
}

#[derive(Debug, Default, DeserializeDict, Type)]
#[zbus(signature = "dict", rename_all = "PascalCase")]
pub(crate) struct UnitKindProperties {
    pub(crate) timeout_start_u_sec: Option<u64>,
    pub(crate) timeout_stop_u_sec: Option<u64>,
    pub(crate) timeout_u_sec: Option<u64>,
    pub(crate) result: Option<String>,
    pub(crate) exec_main_status: Option<i32>,
    pub(crate) status_text: Option<String>,
}

pub(crate) fn unit_id(name: &str, properties: &UnitProperties) -> String {
    properties.id.clone().unwrap_or_else(|| name.to_owned())
}

pub(crate) fn kind_interface(kind: UnitKind) -> Option<&'static str> {
    match kind {
        UnitKind::Service => Some(SERVICE_INTERFACE),
        UnitKind::Mount => Some(MOUNT_INTERFACE),
        UnitKind::Swap => Some(SWAP_INTERFACE),
        UnitKind::Socket => Some(SOCKET_INTERFACE),
        _ => None,
    }
}

fn time_limit(micros: u64) -> TimeLimit {
    match micros {
        0 | u64::MAX => TimeLimit::Unlimited,
        limited => TimeLimit::Within(Duration::from_micros(limited)),
    }
}

fn transition_time(micros: u64) -> TransitionTime {
    match micros {
        0 => TransitionTime::Unreported,
        reported => TransitionTime::At(Duration::from_micros(reported)),
    }
}

fn timeouts_from(
    kind: UnitKind,
    unit: &UnitProperties,
    kind_specific: &UnitKindProperties,
) -> UnitTimeouts {
    let (start, stop) = if kind == UnitKind::Service {
        (
            kind_specific.timeout_start_u_sec,
            kind_specific.timeout_stop_u_sec,
        )
    } else {
        (kind_specific.timeout_u_sec, kind_specific.timeout_u_sec)
    };
    UnitTimeouts {
        start: start.map_or(TimeLimit::Unlimited, time_limit),
        stop: stop.map_or(TimeLimit::Unlimited, time_limit),
        job: unit
            .job_timeout_u_sec
            .map_or(TimeLimit::Unlimited, time_limit),
        job_running: unit
            .job_running_timeout_u_sec
            .map_or(TimeLimit::Unlimited, time_limit),
    }
}

pub(crate) fn unit_facts_from(
    name: &str,
    properties: UnitProperties,
    kind_properties: &UnitKindProperties,
) -> UnitFacts {
    let id = unit_id(name, &properties);
    let timeouts = timeouts_from(systemd_unit_kind(&id), &properties, kind_properties);
    systemd_unit_facts(
        id,
        match properties.description.as_deref() {
            None | Some("") => UnitDescription::Missing,
            Some(description) => UnitDescription::Text(description.to_owned()),
        },
        properties.after.unwrap_or_default(),
        properties.before.unwrap_or_default(),
        timeouts,
    )
}

impl From<&UnitProperties> for Activity {
    fn from(properties: &UnitProperties) -> Self {
        Activity {
            state: properties
                .active_state
                .as_deref()
                .map_or(ActiveState::Unknown, active_state_from),
            inactive_exit: properties
                .inactive_exit_timestamp_monotonic
                .map_or(TransitionTime::Unreported, transition_time),
            active_enter: properties
                .active_enter_timestamp_monotonic
                .map_or(TransitionTime::Unreported, transition_time),
            active_exit: properties
                .active_exit_timestamp_monotonic
                .map_or(TransitionTime::Unreported, transition_time),
        }
    }
}
