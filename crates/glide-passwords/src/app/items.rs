use glide_ipc::keychain::{ItemKind, ItemRef, Request, Response, SecretKind};
use glide_sdk::{Shell, Tone};
use iced::Task;

use super::{App, Copied, Generating, Message, ask, open_detached, with_scheme};
use crate::client;
use crate::editor::Editor;
use crate::i18n::Key;
use crate::model::Section;

impl App {
    pub fn open_editor(&self, item: Option<&ItemRef>, kind: ItemKind) -> Task<Message> {
        let vault = self.default_vault();
        let Some(item) = item.cloned() else {
            let editor = Editor::blank(kind, vault);
            return Task::done(Message::EditorLoaded(Box::new(editor)));
        };
        let Some(detail) = self.detail.clone().filter(|detail| detail.summary.item == item) else {
            return Task::none();
        };
        Task::perform(
            async move {
                let read = |secret: SecretKind| {
                    let item = item.clone();
                    async move {
                        match client::call(Request::Secret { item, secret }).await {
                            Ok(Response::Secret { secret }) => Some(secret),
                            _ => None,
                        }
                    }
                };
                let password = read(SecretKind::Password).await?;
                let totp = read(SecretKind::Totp).await?;
                let mut hidden = Vec::new();
                for (index, field) in detail.fields.iter().enumerate() {
                    if field.hidden {
                        hidden.push((index, read(SecretKind::FieldAt(index)).await?));
                    }
                }
                Some(Box::new(Editor::from_detail(&detail, &password, &totp, &hidden)))
            },
            |editor| editor.map_or(Message::EditorUnavailable, Message::EditorLoaded),
        )
    }

    pub(super) fn new_item(&mut self, kind: ItemKind) -> Task<Message> {
        if self.section == Section::Sends || self.section == Section::Check || self.section == Section::Trash {
            self.section = Section::All;
        }
        self.open_editor(None, kind)
    }

    pub(super) fn editor_loaded(&mut self, editor: Box<Editor>) {
        if editor.item.is_some() && editor.item != self.selected {
            self.generate_on_edit = false;
            return;
        }
        self.editor = Some(*editor);
        self.generator = std::mem::take(&mut self.generate_on_edit).then(Generating::fresh);
    }

    pub(super) fn saved(&mut self, result: Result<Response, String>, shell: &mut Shell<Message>) -> Task<Message> {
        if let Ok(Response::Saved { item }) = result {
            if self.editor.as_ref().is_some_and(|editor| !editor.saving) {
                shell.toast(self.t(Key::Saved));
                return self.reload();
            }
            self.editor = None;
            self.generator = None;
            self.revealed = None;
            shell.toast(self.t(Key::Saved));
            self.selected = Some(item);
            return self.reload();
        }
        if let Some(editor) = self.editor.as_mut() {
            editor.saving = false;
        }
        self.after(&result, shell);
        Task::none()
    }

    pub(super) fn trash_target(&self) -> Option<ItemRef> {
        self.editor.as_ref().and_then(|editor| editor.item.clone()).or_else(|| self.selected.clone())
    }

    pub(super) fn trash(&mut self, shell: &mut Shell<Message>) -> Task<Message> {
        let Some(item) = self.trash_target() else {
            return Task::none();
        };
        self.editor = None;
        shell.toast(self.t(Key::MovedToTrash));
        ask(Request::Trash { item }, Message::Done)
    }

    pub(super) fn more_menu(&self, shell: &mut Shell<Message>) {
        let mut items = vec![
            glide_sdk::Item::action(self.t(Key::CopyUsername), Message::Copy(Copied::Username)),
            glide_sdk::Item::action(self.t(Key::CopyPassword), Message::Copy(Copied::Password)),
        ];
        if self.code.is_some() {
            items.push(glide_sdk::Item::action(self.t(Key::CopyCode), Message::Copy(Copied::Code)));
        }
        items.push(glide_sdk::Item::separator());
        items.push(glide_sdk::Item::action(self.t(Key::ToTrash), Message::Trash));
        shell.context_menu(items);
    }

    pub(super) fn ask_purge(&self, shell: &mut Shell<Message>) {
        let Some(detail) = self.detail.as_ref().filter(|detail| self.selected.as_ref() == Some(&detail.summary.item))
        else {
            return;
        };
        let item = detail.summary.item.clone();
        shell.dialog(
            glide_sdk::Dialog::new(
                self.t(Key::DeleteForeverTitle).replace("{name}", &detail.summary.name),
                self.t(Key::DeleteForeverBody),
            )
            .choice(self.t(Key::DeleteForever), Tone::Danger, Message::Purge(item))
            .cancel(self.t(Key::Cancel)),
        );
    }

    pub(super) fn purge(&mut self, item: ItemRef) -> Task<Message> {
        if self.selected.as_ref() == Some(&item) {
            self.selected = None;
        }
        ask(Request::Purge { item }, Message::Done)
    }

    pub(super) fn change_password_of(&mut self, item: ItemRef) -> Task<Message> {
        let site = self.summary(&item).and_then(|summary| summary.sites.first().cloned());
        self.section = Section::All;
        let select = self.select(item.clone());
        if let Some(site) = site {
            open_detached(with_scheme(&site));
        }
        self.edit_when_loaded = Some(item);
        self.generate_on_edit = true;
        select
    }
}
