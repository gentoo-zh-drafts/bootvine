use std::time::Duration;

use bootvine_screen::boot_model::{
    ActiveState, Activity, TimeLimit, TransitionTime, UnitDescription, UnitFacts, UnitKind,
    UnitTimeouts,
};
use zbus::{DeserializeDict, Type};

use crate::systemd_names::{active_state_from, systemd_unit_facts, unit_kind_of};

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
    let timeouts = timeouts_from(unit_kind_of(&id), &properties, kind_properties);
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::{Message, Variant};

    use super::*;

    #[test]
    fn unit_properties_decode_from_a_dictionary_of_variants() {
        let properties_changed = Message::signal(
            "/org/freedesktop/systemd1",
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
        )
        .build(&HashMap::from([
            ("Id", Variant::from("slow.service")),
            (
                "After",
                Variant::from(vec!["basic.target", "network.target"]),
            ),
            ("JobTimeoutUSec", Variant::from(u64::MAX)),
            (
                "ActiveEnterTimestampMonotonic",
                Variant::from(4_000_000_u64),
            ),
            ("Unrelated", Variant::from(true)),
        ]))
        .expect("a dictionary of variants builds");
        let properties: UnitProperties = properties_changed
            .body()
            .deserialize()
            .expect("the dictionary decodes");
        assert_eq!(properties.id.as_deref(), Some("slow.service"));
        assert_eq!(
            properties.after,
            Some(vec!["basic.target".to_owned(), "network.target".to_owned()])
        );
        assert_eq!(properties.job_timeout_u_sec, Some(u64::MAX));
        assert_eq!(
            Activity::from(&properties).active_enter,
            TransitionTime::At(Duration::from_secs(4))
        );
        assert_eq!(properties.description, None);
    }

    #[test]
    fn unlimited_timeouts_are_absent() {
        let unit = UnitProperties {
            job_timeout_u_sec: Some(u64::MAX),
            job_running_timeout_u_sec: Some(0),
            ..UnitProperties::default()
        };
        let service = UnitKindProperties {
            timeout_start_u_sec: Some(u64::MAX),
            timeout_stop_u_sec: Some(90_000_000),
            ..UnitKindProperties::default()
        };
        assert_eq!(
            timeouts_from(UnitKind::Service, &unit, &service),
            UnitTimeouts {
                stop: TimeLimit::Within(Duration::from_secs(90)),
                ..UnitTimeouts::default()
            }
        );
    }

    #[test]
    fn mounts_use_one_timeout_for_both_directions() {
        let mount = UnitKindProperties {
            timeout_u_sec: Some(20_000_000),
            ..UnitKindProperties::default()
        };
        let timeouts = timeouts_from(UnitKind::Mount, &UnitProperties::default(), &mount);
        assert_eq!(timeouts.start, TimeLimit::Within(Duration::from_secs(20)));
        assert_eq!(timeouts.stop, TimeLimit::Within(Duration::from_secs(20)));
    }
}
