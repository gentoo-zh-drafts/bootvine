use std::{
    fmt,
    path::{Path, PathBuf},
};

use tracing::info;
use zeroize::Zeroizing;

use crate::{
    boot_view::{PasswordPrompt, ShownPrompt},
    screen_components::{
        passphrase_input::{self, KeyEffect, KeyPress},
        password_request::{PasswordRequest, TypingDisplay},
    },
};

#[derive(Clone, PartialEq, Eq)]
pub struct Passphrase(Zeroizing<String>);

impl Passphrase {
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Passphrase {
    fn from(text: &str) -> Self {
        Self(Zeroizing::new(text.to_owned()))
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Passphrase(<hidden>)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerState {
    Typing,
    Sent,
    Rejected,
}

pub struct AskedRequest {
    pub request: PasswordRequest,
    typed: Zeroizing<String>,
    answer: AnswerState,
}

pub enum ShownRequest {
    Asking(AskedRequest),
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitRequest {
    Quit,
    Continue,
}

pub enum TypedKey {
    Submitted {
        request: PasswordRequest,
        passphrase: Passphrase,
    },
    Absorbed,
}

pub struct Prompt {
    pub shown: ShownRequest,
    waiting: Vec<PasswordRequest>,
}

impl Default for Prompt {
    fn default() -> Self {
        Self {
            shown: ShownRequest::Idle,
            waiting: Vec::new(),
        }
    }
}

impl AskedRequest {
    fn open(request: PasswordRequest) -> Self {
        info!(path = %request.file.display(), "asking for a password");
        Self {
            request,
            typed: passphrase_input::empty(),
            answer: AnswerState::Typing,
        }
    }
}

impl Prompt {
    #[must_use]
    pub fn asked(&self) -> Option<&AskedRequest> {
        match &self.shown {
            ShownRequest::Asking(asked) => Some(asked),
            ShownRequest::Idle => None,
        }
    }

    #[must_use]
    pub fn quit_request(&self, key: KeyPress) -> QuitRequest {
        match (key, &self.shown) {
            (KeyPress::Escape, _)
            | (KeyPress::Character('q') | KeyPress::Interrupt, ShownRequest::Idle) => {
                QuitRequest::Quit
            }
            (KeyPress::Character('q') | KeyPress::Interrupt, ShownRequest::Asking(_))
            | (
                KeyPress::Character(_)
                | KeyPress::Enter
                | KeyPress::Backspace
                | KeyPress::ClearLine
                | KeyPress::Other,
                _,
            ) => QuitRequest::Continue,
        }
    }

    pub fn follow(&mut self, listed: Vec<PasswordRequest>) {
        self.waiting = listed;
        let still_listed = |file: &Path| self.waiting.iter().any(|request| request.file == file);
        if let ShownRequest::Asking(asked) = &self.shown
            && still_listed(&asked.request.file)
        {
            return;
        }
        self.open_next();
    }

    pub fn hide(&mut self, listed: Vec<PasswordRequest>) {
        self.waiting = listed;
        self.shown = ShownRequest::Idle;
    }

    pub fn abandon(&mut self, file: &Path) {
        self.waiting.retain(|request| request.file != file);
        if self.asked().is_some_and(|asked| asked.request.file == file) {
            self.open_next();
        }
    }

    fn open_next(&mut self) {
        self.shown = match self.waiting.first() {
            Some(request) => ShownRequest::Asking(AskedRequest::open(request.clone())),
            None => ShownRequest::Idle,
        };
    }

    pub fn type_key(&mut self, key: KeyPress) -> TypedKey {
        let ShownRequest::Asking(asked) = &mut self.shown else {
            return TypedKey::Absorbed;
        };
        if asked.answer == AnswerState::Sent {
            return TypedKey::Absorbed;
        }
        match passphrase_input::type_key(&mut asked.typed, key) {
            KeyEffect::Submitted(submitted) => TypedKey::Submitted {
                request: asked.request.clone(),
                passphrase: Passphrase(submitted),
            },
            KeyEffect::Edited => TypedKey::Absorbed,
        }
    }

    pub fn mark_answer(&mut self, file: &Path, answer: AnswerState) {
        if let ShownRequest::Asking(asked) = &mut self.shown
            && asked.request.file == file
        {
            asked.answer = answer;
        }
    }

    #[must_use]
    pub fn view(&self) -> ShownPrompt<'_> {
        let ShownRequest::Asking(asked) = &self.shown else {
            return ShownPrompt::Hidden;
        };
        let request = &asked.request;
        ShownPrompt::Asking(PasswordPrompt {
            message: &request.message,
            hint: &request.hint,
            input: match request.typing_display {
                TypingDisplay::Silent => String::new(),
                TypingDisplay::Plain => asked.typed.to_string(),
                TypingDisplay::Masked => passphrase_input::masked(&asked.typed),
            },
            answer: asked.answer,
        })
    }

    #[must_use]
    pub fn shown_file(&self) -> Option<PathBuf> {
        self.asked().map(|asked| asked.request.file.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen_components::password_request::tests::cryptsetup_request;

    fn asked_prompt(prompt: &Prompt) -> PasswordPrompt<'_> {
        match prompt.view() {
            ShownPrompt::Asking(asking) => asking,
            ShownPrompt::Hidden => panic!("no request is shown"),
        }
    }

    fn type_text(prompt: &mut Prompt, text: &str) {
        text.chars().for_each(|character| {
            let _ = prompt.type_key(KeyPress::Character(character));
        });
    }

    #[test]
    fn follows_the_oldest_request_and_keeps_it_while_listed() {
        let mut prompt = Prompt::default();
        prompt.follow(vec![
            cryptsetup_request("ask.a"),
            cryptsetup_request("ask.b"),
        ]);
        type_text(&mut prompt, "sec");
        prompt.follow(vec![
            cryptsetup_request("ask.a"),
            cryptsetup_request("ask.b"),
        ]);
        assert_eq!(prompt.shown_file(), Some(PathBuf::from("ask.a")));
        assert_eq!(asked_prompt(&prompt).input, "***");
        prompt.follow(vec![cryptsetup_request("ask.b")]);
        assert_eq!(prompt.shown_file(), Some(PathBuf::from("ask.b")));
        prompt.follow(Vec::new());
        assert!(matches!(prompt.shown, ShownRequest::Idle));
    }

    #[test]
    fn hides_what_is_typed_and_submits_on_enter() {
        let mut prompt = Prompt::default();
        prompt.follow(vec![cryptsetup_request("ask.x")]);
        type_text(&mut prompt, "secret");
        let _ = prompt.type_key(KeyPress::Backspace);
        assert_eq!(asked_prompt(&prompt).input, "*****");
        let TypedKey::Submitted {
            request,
            passphrase,
        } = prompt.type_key(KeyPress::Enter)
        else {
            panic!("enter submits the typed passphrase");
        };
        assert_eq!(request.file, PathBuf::from("ask.x"));
        assert_eq!(passphrase.expose(), "secre");
    }

    #[test]
    fn a_sent_answer_blocks_typing_and_a_rejected_one_allows_it_again() {
        let mut prompt = Prompt::default();
        prompt.follow(vec![cryptsetup_request("ask.x")]);
        prompt.mark_answer(Path::new("ask.x"), AnswerState::Sent);
        type_text(&mut prompt, "more");
        assert_eq!(asked_prompt(&prompt).input, "");
        assert_eq!(asked_prompt(&prompt).answer, AnswerState::Sent);
        prompt.mark_answer(Path::new("ask.x"), AnswerState::Rejected);
        type_text(&mut prompt, "again");
        assert_eq!(asked_prompt(&prompt).input, "*****");
        assert_eq!(asked_prompt(&prompt).answer, AnswerState::Rejected);
    }

    #[test]
    fn an_abandoned_request_gives_way_to_the_next() {
        let mut prompt = Prompt::default();
        prompt.follow(vec![
            cryptsetup_request("ask.a"),
            cryptsetup_request("ask.b"),
        ]);
        prompt.abandon(Path::new("ask.a"));
        assert_eq!(prompt.shown_file(), Some(PathBuf::from("ask.b")));
        prompt.abandon(Path::new("ask.b"));
        assert!(matches!(prompt.shown, ShownRequest::Idle));
    }

    #[test]
    fn quit_keys_count_only_outside_a_prompt_except_escape() {
        let mut prompt = Prompt::default();
        assert_eq!(
            prompt.quit_request(KeyPress::Character('q')),
            QuitRequest::Quit
        );
        assert_eq!(prompt.quit_request(KeyPress::Interrupt), QuitRequest::Quit);
        prompt.follow(vec![cryptsetup_request("ask.x")]);
        assert_eq!(prompt.quit_request(KeyPress::Escape), QuitRequest::Quit);
        assert_eq!(
            prompt.quit_request(KeyPress::Character('q')),
            QuitRequest::Continue
        );
        assert_eq!(
            prompt.quit_request(KeyPress::Interrupt),
            QuitRequest::Continue
        );
    }

    #[test]
    fn the_passphrase_stays_out_of_debug_output() {
        assert_eq!(
            format!("{:?}", Passphrase::from("secret")),
            "Passphrase(<hidden>)"
        );
    }
}
