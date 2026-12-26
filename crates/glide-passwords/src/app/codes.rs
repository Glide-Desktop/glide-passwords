use std::time::Duration;

use glide_ipc::keychain::{Code, ItemRef, Request, Response};
use iced::Task;

use super::{App, Message, ask, unix_now};
use crate::model::Section;

#[must_use]
pub fn seconds_until(expires: u64, now: u64, period: u32) -> u32 {
    u32::try_from(expires.saturating_sub(now)).unwrap_or(u32::MAX).min(period)
}

impl App {
    pub(super) fn set_code(&mut self, code: Code) {
        self.code_expires = unix_now() + u64::from(code.seconds_left);
        self.code = Some(code);
    }

    pub(super) fn code_left(&self) -> u32 {
        self.code.as_ref().map_or(0, |code| seconds_until(self.code_expires, unix_now(), code.period))
    }

    pub(super) fn code_for(item: ItemRef, done: fn(ItemRef, Result<Response, String>) -> Message) -> Task<Message> {
        ask(Request::Totp { item: item.clone() }, move |result| done(item.clone(), result))
    }

    pub(super) fn code_ready(&mut self, item: &ItemRef, result: Result<Response, String>) {
        if self.selected.as_ref() == Some(item)
            && let Ok(Response::Code { code }) = result
        {
            self.set_code(code);
        }
    }

    pub(super) fn tick_period(&self) -> Option<Duration> {
        if self.code.is_some() || self.send.link_copied(self.now) {
            return Some(Duration::from_secs(1));
        }
        (self.section == Section::Sends).then_some(Duration::from_mins(1))
    }

    pub(super) fn tick(&mut self) -> Task<Message> {
        self.now = unix_now();
        let left = self.code_left();
        let Some(code) = self.code.as_mut() else {
            return Task::none();
        };
        code.seconds_left = left;
        if left > 0 {
            return Task::none();
        }
        let Some(item) = self.selected.clone() else {
            return Task::none();
        };
        Self::code_for(item, Message::CodeLoaded)
    }
}
