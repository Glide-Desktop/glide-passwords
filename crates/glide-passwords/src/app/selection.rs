use glide_ipc::keychain::{ItemRef, Request, Response, SecretKind};
use iced::Task;

use super::{App, Message, ask, unix_now};
use crate::model::Section;

impl App {
    pub(super) fn step_selection(&mut self, step: isize) -> Task<Message> {
        let visible = crate::model::visible(
            &self.data.items,
            self.vault.as_deref(),
            self.section,
            &self.query,
            self.prefs.sort_by_name,
        );
        let Some(last) = visible.len().checked_sub(1) else {
            return Task::none();
        };
        let current = self.selected.as_ref().and_then(|item| visible.iter().position(|summary| &summary.item == item));
        let next = match current {
            Some(index) => index.saturating_add_signed(step).min(last),
            None if step < 0 => last,
            None => 0,
        };
        let item = visible[next].item.clone();
        if current == Some(next) {
            return Task::none();
        }
        self.select(item)
    }

    pub(super) fn select(&mut self, item: ItemRef) -> Task<Message> {
        if self.edit_when_loaded.as_ref() != Some(&item) {
            self.forget_edit();
        }
        self.selected = Some(item.clone());
        self.revealed = None;
        self.code = None;
        self.detail = self.detail.take().filter(|detail| detail.summary.item == item);
        self.fetch(item)
    }

    fn forget_edit(&mut self) {
        self.edit_when_loaded = None;
        self.generate_on_edit = false;
    }

    pub(super) fn shows(&self, item: &ItemRef) -> bool {
        self.detail.as_ref().is_some_and(|detail| &detail.summary.item == item)
    }

    pub(super) fn fetch(&self, item: ItemRef) -> Task<Message> {
        let detail = ask(Request::Item { item: item.clone() }, {
            let item = item.clone();
            move |result| Message::Detail(item.clone(), result)
        });
        let code = if self.summary(&item).is_some_and(|summary| summary.has_totp) {
            ask(Request::Totp { item: item.clone() }, move |result| Message::CodeLoaded(item.clone(), result))
        } else {
            Task::none()
        };
        Task::batch([detail, code])
    }

    pub(super) fn keep_selection(&mut self) -> Task<Message> {
        let visible = crate::model::visible(
            &self.data.items,
            self.vault.as_deref(),
            self.section,
            &self.query,
            self.prefs.sort_by_name,
        );
        let still = self.selected.as_ref().is_some_and(|item| visible.iter().any(|summary| &summary.item == item));
        if still {
            let item = self.selected.clone().expect("checked above");
            return if self.shows(&item) { Task::none() } else { self.select(item) };
        }
        if let Some(first) = visible.first().map(|summary| summary.item.clone()) {
            return self.select(first);
        }
        self.selected = None;
        self.detail = None;
        self.code = None;
        Task::none()
    }

    pub(super) fn show_section(&mut self, section: Section) -> Task<Message> {
        self.section = section;
        self.editor = None;
        self.revealed = None;
        self.now = unix_now();
        if section == Section::Check {
            return self.check_leaks();
        }
        self.keep_selection()
    }

    pub(super) fn detail_ready(&mut self, item: &ItemRef, result: Result<Response, String>) -> Task<Message> {
        if self.selected.as_ref() != Some(item) {
            return Task::none();
        }
        let Ok(Response::Item { detail }) = result else {
            self.forget_edit();
            return Task::none();
        };
        let kind = detail.summary.kind;
        self.detail = Some(*detail);
        if self.edit_when_loaded.take().is_some() { self.open_editor(Some(item), kind) } else { Task::none() }
    }

    pub(super) fn reveal(&mut self) -> Task<Message> {
        if self.revealed.take().is_some() {
            return Task::none();
        }
        let Some(item) = self.selected.clone() else {
            return Task::none();
        };
        ask(Request::Secret { item: item.clone(), secret: SecretKind::Password }, move |result| {
            Message::Revealed(item.clone(), result)
        })
    }

    pub(super) fn secret_ready(&mut self, item: &ItemRef, result: Result<Response, String>) {
        if self.selected.as_ref() == Some(item)
            && let Ok(Response::Secret { secret }) = result
        {
            self.revealed = Some(secret);
        }
    }
}
