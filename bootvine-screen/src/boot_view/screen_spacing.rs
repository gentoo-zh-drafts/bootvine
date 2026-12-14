use unicode_width::UnicodeWidthStr;

pub(super) const TEXT_ROW_HEIGHT: u16 = 1;
pub(super) const RULED_ROW_HEIGHT: u16 = 2;
pub(super) const PANEL_MINIMUM_HEIGHT: u16 = 4;
pub(super) const COLUMN_GAP_WIDTH: u16 = 1;
pub(super) const ANNOTATION_COLUMN_WIDTH: u16 = 9;
pub(super) const TIMELINE_LABEL_WIDTH: u16 = 28;
pub(super) const TALLY_GAP_WIDTH: u16 = 2;

pub(super) fn text_width(text: &str) -> u16 {
    u16::try_from(text.width()).expect("text on one line is narrower than u16::MAX columns")
}
