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

#[derive(Debug, PartialEq, Eq)]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Zeroizing<String> {
        let mut typed = empty();
        text.chars().for_each(|character| {
            assert_eq!(
                type_key(&mut typed, KeyPress::Character(character)),
                KeyEffect::Edited
            );
        });
        typed
    }

    #[test]
    fn hides_what_is_typed() {
        let mut typed = typed("secret");
        type_key(&mut typed, KeyPress::Backspace);
        assert_eq!(masked(&typed), "*****");
    }

    #[test]
    fn clearing_the_line_empties_it() {
        let mut typed = typed("secret");
        type_key(&mut typed, KeyPress::ClearLine);
        assert_eq!(typed.as_str(), "");
    }

    #[test]
    fn enter_hands_over_what_was_typed() {
        let mut typed = typed("secret");
        let submitted = type_key(&mut typed, KeyPress::Enter);
        assert_eq!(
            submitted,
            KeyEffect::Submitted(Zeroizing::new("secret".to_owned()))
        );
        assert_eq!(typed.as_str(), "");
    }
}
