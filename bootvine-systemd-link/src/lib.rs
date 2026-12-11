#![deny(unreachable_pub)]

mod boot_feed;
mod bootvine_runs;
mod descriptor_streams;
mod failure_reason;
mod journal_tail;
mod link_error;
mod monotonic_clock;
mod password_agent;
mod private_socket;
mod stable_descriptor_registration;
mod status_output;
mod switch_root;
mod systemd_bus;
mod systemd_install;
mod systemd_link;
mod systemd_names;
mod systemd_vocabulary;
mod unit_properties;

pub use crate::{
    bootvine_runs::{
        BootvineRun, LoggedVersion, RunRecordError, STARTING_MESSAGE, this_boot_bootvine_runs,
    },
    journal_tail::JournalReadError,
    link_error::LinkError,
    systemd_install::{SystemdHealthFinding, SystemdInstallError, health_findings},
    systemd_link::SystemdLink,
    systemd_names::systemd_unit_facts,
    systemd_vocabulary::systemd_vocabulary,
};
