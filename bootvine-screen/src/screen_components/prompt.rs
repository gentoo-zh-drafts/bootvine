use std::{
    fmt,
    path::{Path, PathBuf},
    time::Duration,
};

use tracing::info;
use zeroize::Zeroizing;

use crate::{
    boot_view::{PasswordPrompt, ShownPrompt},
    screen_components::{
        component::{Component, Viewed},
        passphrase_input::{KeyEffect, KeyPress, PassphraseInput},
        password_request::PasswordRequest,
        screen_application::Subscription,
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
    pub password_request: PasswordRequest,
    passphrase_input: PassphraseInput,
    answer_state: AnswerState,
}

pub enum ShownRequest {
    Asking(AskedRequest),
    Idle,
}

#[derive(Debug)]
pub enum PromptMessage {
    KeyPressed(KeyPress),
    RequestsListed(Vec<PasswordRequest>),
    RequestsHidden(Vec<PasswordRequest>),
    Abandoned(PathBuf),
    AnswerDelivered(PathBuf),
    AnswerUndelivered(PathBuf),
    AnswerRejected(PathBuf),
}

pub enum PromptAction {
    Quit,
    Submitted {
        request: PasswordRequest,
        passphrase: Passphrase,
    },
    Absorbed,
}

pub struct Prompt {
    pub shown_request: ShownRequest,
    waiting_requests: Vec<PasswordRequest>,
}

impl Default for Prompt {
    fn default() -> Self {
        Self {
            shown_request: ShownRequest::Idle,
            waiting_requests: Vec::new(),
        }
    }
}

impl AskedRequest {
    fn open(request: PasswordRequest) -> Self {
        info!(path = %request.file.display(), "asking for a password");
        Self {
            passphrase_input: PassphraseInput::from(request.typing_display),
            password_request: request,
            answer_state: AnswerState::Typing,
        }
    }
}

impl Component for Prompt {
    type Message = PromptMessage;
    type Action = PromptAction;

    fn update(&mut self, message: PromptMessage, now: Duration) -> PromptAction {
        match message {
            PromptMessage::KeyPressed(key) => return self.press_key(key, now),
            PromptMessage::RequestsListed(listed) => self.follow(listed),
            PromptMessage::RequestsHidden(listed) => {
                self.waiting_requests = listed;
                self.shown_request = ShownRequest::Idle;
            }
            PromptMessage::Abandoned(file) => self.abandon(&file),
            PromptMessage::AnswerDelivered(file) => self.mark_answer(&file, AnswerState::Sent),
            PromptMessage::AnswerRejected(file) => self.mark_answer(&file, AnswerState::Rejected),
            PromptMessage::AnswerUndelivered(file) => {
                self.mark_answer(&file, AnswerState::Typing);
            }
        }
        PromptAction::Absorbed
    }
}

impl Viewed for Prompt {
    type View<'view> = ShownPrompt<'view>;

    fn view(&self, now: Duration) -> ShownPrompt<'_> {
        let ShownRequest::Asking(asked) = &self.shown_request else {
            return ShownPrompt::Hidden;
        };
        ShownPrompt::Asking(PasswordPrompt {
            message: &asked.password_request.message,
            hint: &asked.password_request.hint,
            input: asked.passphrase_input.view(now),
            answer: asked.answer_state,
        })
    }
}

impl Prompt {
    #[must_use]
    pub fn asked(&self) -> Option<&AskedRequest> {
        match &self.shown_request {
            ShownRequest::Asking(asked) => Some(asked),
            ShownRequest::Idle => None,
        }
    }

    pub fn subscriptions(&self) -> impl Iterator<Item = Subscription> + use<> {
        self.asked()
            .map(|asked| Subscription::AbandonmentOf {
                file: asked.password_request.file.clone(),
                deadline: asked.password_request.not_after,
                asker: asked.password_request.asker,
            })
            .into_iter()
    }

    fn press_key(&mut self, key: KeyPress, now: Duration) -> PromptAction {
        let asked = match (&mut self.shown_request, key) {
            (_, KeyPress::Escape)
            | (ShownRequest::Idle, KeyPress::Character('q') | KeyPress::Interrupt) => {
                return PromptAction::Quit;
            }
            (ShownRequest::Idle, _) => return PromptAction::Absorbed,
            (ShownRequest::Asking(asked), _) => asked,
        };
        if asked.answer_state == AnswerState::Sent {
            return PromptAction::Absorbed;
        }
        match asked.passphrase_input.update(key, now) {
            KeyEffect::Submitted(submitted) => {
                asked.answer_state = AnswerState::Sent;
                PromptAction::Submitted {
                    request: asked.password_request.clone(),
                    passphrase: Passphrase(submitted),
                }
            }
            KeyEffect::Edited => PromptAction::Absorbed,
        }
    }

    fn follow(&mut self, listed: Vec<PasswordRequest>) {
        self.waiting_requests = listed;
        let still_listed = |file: &Path| {
            self.waiting_requests
                .iter()
                .any(|request| request.file == file)
        };
        if let ShownRequest::Asking(asked) = &self.shown_request
            && still_listed(&asked.password_request.file)
        {
            return;
        }
        self.open_next();
    }

    fn abandon(&mut self, file: &Path) {
        self.waiting_requests.retain(|request| request.file != file);
        if self
            .asked()
            .is_some_and(|asked| asked.password_request.file == file)
        {
            self.open_next();
        }
    }

    fn open_next(&mut self) {
        self.shown_request = match self.waiting_requests.first() {
            Some(request) => ShownRequest::Asking(AskedRequest::open(request.clone())),
            None => ShownRequest::Idle,
        };
    }

    fn mark_answer(&mut self, file: &Path, answer: AnswerState) {
        if let ShownRequest::Asking(asked) = &mut self.shown_request
            && asked.password_request.file == file
        {
            asked.answer_state = answer;
        }
    }
}
