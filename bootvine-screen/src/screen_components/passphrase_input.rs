use std::{mem::take, time::Duration};

use zeroize::Zeroizing;

use crate::screen_components::{
    component::{Component, Viewed},
    password_request::TypingDisplay,
};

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

pub struct PassphraseInput {
    typed_passphrase: Zeroizing<String>,
    typing_display: TypingDisplay,
}

impl From<TypingDisplay> for PassphraseInput {
    fn from(display: TypingDisplay) -> Self {
        Self {
            typed_passphrase: Zeroizing::new(String::with_capacity(ROOM_FOR_TYPING)),
            typing_display: display,
        }
    }
}

#[derive(Debug)]
pub enum KeyEffect {
    Submitted(Zeroizing<String>),
    Edited,
}

impl Component for PassphraseInput {
    type Message = KeyPress;
    type Action = KeyEffect;

    fn update(&mut self, key: KeyPress, _now: Duration) -> KeyEffect {
        match key {
            KeyPress::Enter => {
                return KeyEffect::Submitted(Zeroizing::new(take(&mut *self.typed_passphrase)));
            }
            KeyPress::Backspace => {
                self.typed_passphrase.pop();
            }
            KeyPress::ClearLine => self.typed_passphrase.clear(),
            KeyPress::Character(character)
                if self.typed_passphrase.len() + character.len_utf8() <= ROOM_FOR_TYPING =>
            {
                self.typed_passphrase.push(character);
            }
            KeyPress::Character(_) | KeyPress::Escape | KeyPress::Interrupt | KeyPress::Other => {}
        }
        KeyEffect::Edited
    }
}

impl Viewed for PassphraseInput {
    type View<'view> = String;

    fn view(&self, _now: Duration) -> String {
        match self.typing_display {
            TypingDisplay::Silent => String::new(),
            TypingDisplay::Plain => self.typed_passphrase.to_string(),
            TypingDisplay::Masked => "*".repeat(self.typed_passphrase.chars().count()),
        }
    }
}
