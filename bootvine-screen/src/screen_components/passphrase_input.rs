use std::mem::take;

use zeroize::Zeroizing;

const ROOM_FOR_TYPING: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPress {
    Character(char),
    Enter,
    Backspace,
    Escape,
    ClearLine,
    Interrupt,
    Other,
}

#[must_use]
pub fn empty() -> Zeroizing<String> {
    Zeroizing::new(String::with_capacity(ROOM_FOR_TYPING))
}

#[must_use]
pub fn masked(typed: &str) -> String {
    "*".repeat(typed.chars().count())
}

#[derive(Debug)]
pub enum KeyEffect {
    Submitted(Zeroizing<String>),
    Edited,
}

pub fn type_key(typed: &mut Zeroizing<String>, key: KeyPress) -> KeyEffect {
    match key {
        KeyPress::Enter => return KeyEffect::Submitted(Zeroizing::new(take(&mut **typed))),
        KeyPress::Backspace => {
            typed.pop();
        }
        KeyPress::ClearLine => typed.clear(),
        KeyPress::Character(character) if typed.len() + character.len_utf8() <= ROOM_FOR_TYPING => {
            typed.push(character);
        }
        KeyPress::Character(_) | KeyPress::Escape | KeyPress::Interrupt | KeyPress::Other => {}
    }
    KeyEffect::Edited
}
