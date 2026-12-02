use std::fmt::{self, Display, Formatter};

use crate::unit_properties::UnitKindProperties;

enum ExitSignal {
    Named(&'static str),
    Numbered(i32),
}

impl From<i32> for ExitSignal {
    fn from(number: i32) -> Self {
        match number {
            1 => Self::Named("SIGHUP"),
            2 => Self::Named("SIGINT"),
            3 => Self::Named("SIGQUIT"),
            4 => Self::Named("SIGILL"),
            5 => Self::Named("SIGTRAP"),
            6 => Self::Named("SIGABRT"),
            7 => Self::Named("SIGBUS"),
            8 => Self::Named("SIGFPE"),
            9 => Self::Named("SIGKILL"),
            11 => Self::Named("SIGSEGV"),
            13 => Self::Named("SIGPIPE"),
            14 => Self::Named("SIGALRM"),
            15 => Self::Named("SIGTERM"),
            other => Self::Numbered(other),
        }
    }
}

impl Display for ExitSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => formatter.write_str(name),
            Self::Numbered(number) => write!(formatter, "signal {number}"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FailureReason {
    Explained(String),
    Unexplained,
}

impl From<&UnitKindProperties> for FailureReason {
    fn from(properties: &UnitKindProperties) -> Self {
        let Some(result) = properties
            .result
            .as_deref()
            .filter(|result| *result != "success")
        else {
            return Self::Unexplained;
        };
        let reason = match (result, properties.exec_main_status) {
            ("exit-code", Some(status)) if status != 0 => format!("exited with status {status}"),
            ("exit-code", _) => "exited with an error".to_owned(),
            ("signal", Some(signal)) => format!("killed by {}", ExitSignal::from(signal)),
            ("core-dump", Some(signal)) => format!("dumped core on {}", ExitSignal::from(signal)),
            ("timeout", _) => "timed out".to_owned(),
            ("watchdog", _) => "stopped answering the watchdog".to_owned(),
            ("start-limit-hit", _) => "restarted too often".to_owned(),
            ("oom-kill", _) => "killed for running out of memory".to_owned(),
            ("resources", _) => "could not set up its resources".to_owned(),
            ("protocol", _) => "broke the start-up protocol".to_owned(),
            (other, _) => other.to_owned(),
        };
        Self::Explained(
            match properties
                .status_text
                .as_deref()
                .filter(|text| !text.is_empty())
            {
                Some(status_text) => format!("{reason}: {status_text}"),
                None => reason,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason_properties(result: &str, status: i32, status_text: &str) -> UnitKindProperties {
        UnitKindProperties {
            result: Some(result.to_owned()),
            exec_main_status: Some(status),
            status_text: Some(status_text.to_owned()),
            ..UnitKindProperties::default()
        }
    }

    #[test]
    fn exit_codes_and_signals_become_a_reason() {
        assert_eq!(
            FailureReason::from(&reason_properties("exit-code", 1, "")),
            FailureReason::Explained("exited with status 1".to_owned())
        );
        assert_eq!(
            FailureReason::from(&reason_properties("signal", 11, "")),
            FailureReason::Explained("killed by SIGSEGV".to_owned())
        );
    }

    #[test]
    fn unnamed_signals_keep_their_number() {
        assert_eq!(
            FailureReason::from(&reason_properties("signal", 42, "")),
            FailureReason::Explained("killed by signal 42".to_owned())
        );
    }

    #[test]
    fn status_text_follows_the_reason() {
        assert_eq!(
            FailureReason::from(&reason_properties("timeout", 0, "waiting for the disk")),
            FailureReason::Explained("timed out: waiting for the disk".to_owned())
        );
    }

    #[test]
    fn success_has_no_reason() {
        assert_eq!(
            FailureReason::from(&reason_properties("success", 0, "")),
            FailureReason::Unexplained
        );
    }
}
