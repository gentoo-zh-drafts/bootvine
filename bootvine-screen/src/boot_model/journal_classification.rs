use super::{JournalLine, LineSeverity};

const ERROR_MARKERS: [&str; 7] = [
    "ERROR", "ERR", "FATAL", "CRITICAL", "CRIT", "ALERT", "EMERG",
];
const WARNING_MARKERS: [&str; 2] = ["WARNING", "WARN"];
const OPENING_BRACKETS: [char; 3] = ['[', '(', '<'];
const CLOSING_MARKS: [char; 5] = ['!', ':', ']', ')', '>'];

struct SeverityMarker<'text> {
    severity: LineSeverity,
    rest: &'text str,
}

fn marker_rest<'text>(text: &'text str, marker: &str) -> Option<&'text str> {
    let after_bracket = text.strip_prefix(OPENING_BRACKETS).unwrap_or(text);
    let keyword = after_bracket.get(..marker.len())?;
    if !keyword.eq_ignore_ascii_case(marker) {
        return None;
    }
    let after_keyword = &after_bracket[marker.len()..];
    let closed = after_keyword.trim_start_matches(CLOSING_MARKS);
    if closed.len() < after_keyword.len() {
        return Some(closed);
    }
    let spelled_in_capitals = keyword == marker;
    (spelled_in_capitals && after_keyword.starts_with(' ')).then_some(after_keyword)
}

fn severity_marker(text: &str) -> Option<SeverityMarker<'_>> {
    let marked = |markers: &[&str], severity: LineSeverity| {
        markers
            .iter()
            .find_map(|marker| marker_rest(text, marker))
            .map(|rest| SeverityMarker { severity, rest })
    };
    marked(&ERROR_MARKERS, LineSeverity::Error)
        .or_else(|| marked(&WARNING_MARKERS, LineSeverity::Warning))
}

fn more_severe(reported: LineSeverity, marked: LineSeverity) -> LineSeverity {
    match (reported, marked) {
        (LineSeverity::Error, _) | (_, LineSeverity::Error) => LineSeverity::Error,
        (LineSeverity::Warning, _) | (_, LineSeverity::Warning) => LineSeverity::Warning,
        (LineSeverity::Other, LineSeverity::Other) => LineSeverity::Other,
    }
}

impl JournalLine {
    #[must_use]
    pub fn classified(text: &str, reported: LineSeverity) -> Self {
        match severity_marker(text) {
            Some(marker) if !marker.rest.trim().is_empty() => Self {
                severity: more_severe(reported, marker.severity),
                text: marker.rest.trim_start().to_owned(),
            },
            Some(_) | None => Self {
                severity: reported,
                text: text.to_owned(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classified(text: &str) -> JournalLine {
        JournalLine::classified(text, LineSeverity::Other)
    }

    #[test]
    fn severity_prefixes_become_the_severity_and_leave_the_text() {
        assert_eq!(
            classified("ERROR! Failed to get system power limits"),
            JournalLine {
                severity: LineSeverity::Error,
                text: "Failed to get system power limits".to_owned(),
            }
        );
        assert_eq!(
            classified("[WARN] disk almost full"),
            JournalLine {
                severity: LineSeverity::Warning,
                text: "disk almost full".to_owned(),
            }
        );
        assert_eq!(classified("error: missing key").text, "missing key");
        assert_eq!(classified("WARN retrying in 5s").text, "retrying in 5s");
    }

    #[test]
    fn sentences_that_start_with_a_severity_word_stay_whole() {
        assert_eq!(
            classified("error reading /etc/app.toml"),
            JournalLine {
                severity: LineSeverity::Other,
                text: "error reading /etc/app.toml".to_owned(),
            }
        );
        assert_eq!(classified("Errors were found").text, "Errors were found");
        assert_eq!(classified("WARNINGS: none").severity, LineSeverity::Other);
    }

    #[test]
    fn a_prefix_never_lowers_the_reported_severity() {
        assert_eq!(
            JournalLine::classified("WARN: lost uplink", LineSeverity::Error).severity,
            LineSeverity::Error
        );
    }
}
