use std::{
    fs, io, iter,
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use bootvine_screen::boot_model::{JournalLine, LineSeverity};
use sdjournal::{EntryRef, Journal, JournalConfig, LiveJournal, LiveSubscription, SdJournalError};

use crate::bootvine_runs::RunRecordError;

const BOOT_ID_PATH: &str = "/proc/sys/kernel/random/boot_id";
const UNIT_FIELDS: [&str; 4] = ["_SYSTEMD_UNIT", "UNIT", "_SYSTEMD_USER_UNIT", "USER_UNIT"];
const MANAGER_SUMMARY_MESSAGE_IDS: [&str; 10] = [
    "7d4958e842da4a758f6c1cdc7b36dcc5",
    "39f53479d3a045ac8e11786248231fbf",
    "7ad2d189f7e94e70a38c781354912448",
    "5eb03494b6584870a536b337290809b3",
    "be02cf6855d2428ba40df7e9d022f03d",
    "de5b426a63be47a7b6ac3eaac82e2f6f",
    "9d1aaa27d60140bd96365438aad20286",
    "ae8f7b866b0347b9af31fe1c80b127c0",
    "d9b373ed55a64feb8242e02dbe79a49c",
    "98e322203f7a4ed290d09fe03c09fe15",
];
const ENTRIES_SCANNED: usize = 200;
const MANAGER_IDENTIFIER: &str = "systemd";
const JOURNAL_WAKE_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, thiserror::Error)]
pub enum JournalReadError {
    #[error("reading the boot id: {0}")]
    BootId(#[from] io::Error),
    #[error("reading the journal: {0}")]
    Journal(#[from] SdJournalError),
    #[error(transparent)]
    RunRecord(#[from] RunRecordError),
}

enum ManagerSummary {
    Logged,
    NotYetLogged,
}

struct UnitMessages {
    oldest_first: Vec<JournalLine>,
    manager_summary: ManagerSummary,
}

enum JournalGrowth {
    Grew,
    DeadlinePassed,
}

pub(crate) fn settled_unit_messages(
    unit: &str,
    wanted: usize,
    patience: Duration,
) -> Result<Vec<JournalLine>, JournalReadError> {
    read_settled_messages(unit, wanted, Instant::now() + patience)
}

fn read_settled_messages(
    unit: &str,
    wanted: usize,
    deadline: Instant,
) -> Result<Vec<JournalLine>, JournalReadError> {
    let boot_id = current_boot_id()?;
    let mut live_journal = woken_journal()?;
    let mut unit_filter = live_journal.filter();
    UNIT_FIELDS.iter().for_each(|field| {
        unit_filter.or_group(|group| {
            group.match_exact(field, unit.as_bytes());
            group.match_exact("_BOOT_ID", boot_id.as_bytes());
        });
    });
    let new_unit_entries = live_journal.subscribe(unit_filter)?;
    loop {
        let unit_messages =
            scan_newest_messages(&Journal::open_default()?, unit, &boot_id, wanted)?;
        match unit_messages.manager_summary {
            ManagerSummary::Logged => return Ok(unit_messages.oldest_first),
            ManagerSummary::NotYetLogged => {}
        }
        match wait_for_new_entries(&mut live_journal, &new_unit_entries, deadline)? {
            JournalGrowth::Grew => {}
            JournalGrowth::DeadlinePassed => return Ok(unit_messages.oldest_first),
        }
    }
}

pub(crate) fn current_boot_id() -> Result<String, JournalReadError> {
    Ok(fs::read_to_string(BOOT_ID_PATH)?.trim().replace('-', ""))
}

fn woken_journal() -> Result<LiveJournal, SdJournalError> {
    Journal::open_default_with_config(JournalConfig {
        poll_interval: JOURNAL_WAKE_INTERVAL,
        ..JournalConfig::default()
    })?
    .live()
}

fn wait_for_new_entries(
    live_journal: &mut LiveJournal,
    new_entries: &LiveSubscription,
    deadline: Instant,
) -> Result<JournalGrowth, SdJournalError> {
    let journal_growth =
        iter::from_fn(|| (Instant::now() < deadline).then(|| live_journal.poll_once()))
            .find_map(|delivered_count| match delivered_count {
                Ok(0) => None,
                Ok(_) => Some(Ok(JournalGrowth::Grew)),
                Err(error) => Some(Err(error)),
            })
            .unwrap_or(Ok(JournalGrowth::DeadlinePassed))?;
    match journal_growth {
        JournalGrowth::Grew => iter::from_fn(|| match new_entries.try_recv() {
            Ok(delivered_entry) => Some(delivered_entry),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                unreachable!("the live journal outlives its subscriptions while it is polled")
            }
        })
        .try_for_each(|delivered_entry| delivered_entry.map(drop))?,
        JournalGrowth::DeadlinePassed => {}
    }
    Ok(journal_growth)
}

fn scan_newest_messages(
    journal: &Journal,
    unit: &str,
    boot_id: &str,
    wanted: usize,
) -> Result<UnitMessages, SdJournalError> {
    let mut query = journal.query();
    UNIT_FIELDS.iter().for_each(|field| {
        query.or_group(|group| {
            group.match_exact(field, unit.as_bytes());
            group.match_exact("_BOOT_ID", boot_id.as_bytes());
        });
    });
    query.seek_tail().limit(ENTRIES_SCANNED);
    query.iter()?.try_fold(
        UnitMessages {
            oldest_first: Vec::new(),
            manager_summary: ManagerSummary::NotYetLogged,
        },
        |mut unit_messages, entry| {
            let entry = entry?;
            match EntryRole::from(&entry) {
                EntryRole::ManagerSummary => {
                    unit_messages.manager_summary = ManagerSummary::Logged;
                }
                EntryRole::UnitMessage(message) if unit_messages.oldest_first.len() < wanted => {
                    unit_messages.oldest_first.insert(0, message);
                }
                EntryRole::UnitMessage(_) | EntryRole::ManagerMessage | EntryRole::Blank => {}
            }
            Ok(unit_messages)
        },
    )
}

enum EntryRole {
    ManagerSummary,
    UnitMessage(JournalLine),
    ManagerMessage,
    Blank,
}

impl From<&EntryRef> for EntryRole {
    fn from(entry: &EntryRef) -> Self {
        let summarises = entry.get("MESSAGE_ID").is_some_and(|message_id| {
            MANAGER_SUMMARY_MESSAGE_IDS
                .iter()
                .any(|summary_id| summary_id.as_bytes() == message_id)
        });
        if summarises {
            return Self::ManagerSummary;
        }
        if entry.get("SYSLOG_IDENTIFIER") == Some(MANAGER_IDENTIFIER.as_bytes()) {
            return Self::ManagerMessage;
        }
        let Some(message) = entry.get("MESSAGE") else {
            return Self::Blank;
        };
        #[expect(
            clippy::disallowed_methods,
            reason = "journal fields may hold arbitrary bytes and are only shown on screen, so a replacement character beats dropping the message"
        )]
        let shown_message = String::from_utf8_lossy(message);
        match printable_line(&shown_message) {
            blank if blank.is_empty() => Self::Blank,
            text => Self::UnitMessage(JournalLine::classified(
                &text,
                entry
                    .get("PRIORITY")
                    .map_or(LineSeverity::Other, journal_line_severity),
            )),
        }
    }
}

fn journal_line_severity(priority_field: &[u8]) -> LineSeverity {
    match priority_field {
        b"0" | b"1" | b"2" | b"3" => LineSeverity::Error,
        b"4" => LineSeverity::Warning,
        _ => LineSeverity::Other,
    }
}

fn printable_line(message: &str) -> String {
    let printable: String =
        strip_ansi_escapes::strip_str(message.lines().next().unwrap_or_default())
            .chars()
            .filter(|character| !character.is_control())
            .collect();
    printable.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_priorities_become_line_severities() {
        assert_eq!(journal_line_severity(b"3"), LineSeverity::Error);
        assert_eq!(journal_line_severity(b"0"), LineSeverity::Error);
        assert_eq!(journal_line_severity(b"4"), LineSeverity::Warning);
        assert_eq!(journal_line_severity(b"6"), LineSeverity::Other);
    }
}
