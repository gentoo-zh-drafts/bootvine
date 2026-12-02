use std::str::{self, Utf8Error};

use bootvine_screen::boot_model::{Phase, UnknownPhaseLabel};
use sdjournal::{EntryRef, Journal};

use crate::journal_tail::{JournalReadError, current_boot_id};

pub const STARTING_MESSAGE: &str = "starting bootvine";
pub(crate) const WATCHING_MESSAGE: &str = "watching the boot";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoggedVersion {
    Logged(String),
    Unlogged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootvineRun {
    pub phase: Phase,
    pub version: LoggedVersion,
}

enum RunRecord {
    Started { process_id: String, version: String },
    Watching { process_id: String, phase: Phase },
}

#[derive(Debug, thiserror::Error)]
pub enum RunRecordError {
    #[error("a run record has no {field}")]
    MissingField { field: &'static str },
    #[error("{field} of a run record is not UTF-8: {source}")]
    UnreadableField {
        field: &'static str,
        source: Utf8Error,
    },
    #[error("the phase of a run record: {0}")]
    Phase(#[from] UnknownPhaseLabel),
}

fn field_text<'entry>(
    entry: &'entry EntryRef,
    field: &'static str,
) -> Result<&'entry str, RunRecordError> {
    let Some(field_bytes) = entry.get(field) else {
        return Err(RunRecordError::MissingField { field });
    };
    str::from_utf8(field_bytes).map_err(|source| RunRecordError::UnreadableField { field, source })
}

impl TryFrom<&EntryRef> for RunRecord {
    type Error = RunRecordError;

    fn try_from(entry: &EntryRef) -> Result<Self, RunRecordError> {
        let process_id = field_text(entry, "_PID")?.to_owned();
        if entry.get("MESSAGE") == Some(STARTING_MESSAGE.as_bytes()) {
            Ok(Self::Started {
                process_id,
                version: field_text(entry, "VERSION")?.to_owned(),
            })
        } else {
            Ok(Self::Watching {
                process_id,
                phase: field_text(entry, "PHASE")?.parse()?,
            })
        }
    }
}

fn version_started_by(run_records: &[RunRecord], watching_process: &str) -> LoggedVersion {
    run_records
        .iter()
        .find_map(|run_record| match run_record {
            RunRecord::Started {
                process_id,
                version,
            } if process_id == watching_process => Some(LoggedVersion::Logged(version.clone())),
            RunRecord::Started { .. } | RunRecord::Watching { .. } => None,
        })
        .unwrap_or(LoggedVersion::Unlogged)
}

fn runs_from_records(run_records: &[RunRecord]) -> Vec<BootvineRun> {
    run_records
        .iter()
        .filter_map(|run_record| match run_record {
            RunRecord::Watching { process_id, phase } => Some(BootvineRun {
                phase: *phase,
                version: version_started_by(run_records, process_id),
            }),
            RunRecord::Started { .. } => None,
        })
        .collect()
}

pub fn this_boot_bootvine_runs() -> Result<Vec<BootvineRun>, JournalReadError> {
    let boot_id = current_boot_id()?;
    let journal = Journal::open_default()?;
    let mut query = journal.query();
    [STARTING_MESSAGE, WATCHING_MESSAGE]
        .iter()
        .for_each(|message| {
            query.or_group(|group| {
                group.match_exact("MESSAGE", message.as_bytes());
                group.match_exact("_BOOT_ID", boot_id.as_bytes());
            });
        });
    let run_records = query
        .iter()?
        .map(|entry| Ok(RunRecord::try_from(&entry?)?))
        .collect::<Result<Vec<_>, JournalReadError>>()?;
    Ok(runs_from_records(&run_records))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(process_id: &str, version: &str) -> RunRecord {
        RunRecord::Started {
            process_id: process_id.to_owned(),
            version: version.to_owned(),
        }
    }

    fn watching(process_id: &str, phase: Phase) -> RunRecord {
        RunRecord::Watching {
            process_id: process_id.to_owned(),
            phase,
        }
    }

    #[test]
    fn runs_take_the_version_logged_by_the_same_process() {
        let runs = runs_from_records(&[
            started("70", "0.2.0"),
            watching("70", Phase::Initrd),
            watching("70", Phase::Host),
            watching("412", Phase::Shutdown),
        ]);
        assert_eq!(
            runs,
            vec![
                BootvineRun {
                    phase: Phase::Initrd,
                    version: LoggedVersion::Logged("0.2.0".to_owned()),
                },
                BootvineRun {
                    phase: Phase::Host,
                    version: LoggedVersion::Logged("0.2.0".to_owned()),
                },
                BootvineRun {
                    phase: Phase::Shutdown,
                    version: LoggedVersion::Unlogged,
                },
            ]
        );
    }
}
