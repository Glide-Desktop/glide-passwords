use glide_ipc::keychain::ItemKind;
use iced::{Task, keyboard};

use super::{App, Copied, Message};
use crate::{editor, generator, wizard};

const PAGE: isize = 8;

impl App {
    pub fn key(&mut self, event: &keyboard::Event, captured: bool) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, physical_key, .. } = event else {
            return Task::none();
        };
        let letter = |code: keyboard::key::Code| matches!(physical_key, keyboard::key::Physical::Code(pressed) if *pressed == code);
        if modifiers.control() && !modifiers.alt() && !modifiers.logo() {
            if letter(keyboard::key::Code::KeyS) && self.editor.is_some() {
                return Task::done(Message::Editor(editor::Event::Save));
            }
            if letter(keyboard::key::Code::KeyN) {
                return Task::done(Message::New(ItemKind::Login));
            }
            if letter(keyboard::key::Code::KeyL) && !modifiers.shift() {
                return Task::done(Message::LockAll);
            }
            if letter(keyboard::key::Code::KeyC) && !captured && self.editor.is_none() && modifiers.shift() {
                return Task::done(Message::Copy(Copied::Password));
            }
            if letter(keyboard::key::Code::KeyB) && !captured && self.editor.is_none() {
                return Task::done(Message::Copy(Copied::Username));
            }
            if letter(keyboard::key::Code::KeyE) && self.editor.is_none() && self.selected.is_some() {
                return Task::done(Message::Edit);
            }
            if letter(keyboard::key::Code::KeyQ) {
                return Task::done(Message::Quit);
            }
            if letter(keyboard::key::Code::Comma) {
                return Task::done(Message::OpenSettings);
            }
        }
        if *key == keyboard::Key::Named(keyboard::key::Named::Escape) {
            if self.generator.is_some() {
                return Task::done(Message::Generator(generator::Event::Close));
            }
            if self.editor.is_some() {
                return Task::done(Message::Editor(editor::Event::Cancel));
            }
            if self.settings {
                return Task::done(Message::CloseSettings);
            }
            if self.wizard.is_some() {
                return Task::done(Message::Wizard(wizard::Event::Close));
            }
            if self.create.is_some() {
                return Task::done(Message::CreateVault(wizard::CreateEvent::Close));
            }
            if self.password_change.is_some() {
                return Task::done(Message::Settings(crate::settings::Event::CancelPassword));
            }
            if self.transfer.is_some() {
                return Task::done(Message::Transfer(crate::transfer::Event::Close));
            }
            if self.conflict_open {
                return Task::done(Message::CloseConflict);
            }
        }
        let browsing = !captured && self.editor.is_none() && !self.modal_shown() && self.generator.is_none();
        if modifiers.control() && !modifiers.alt() && letter(keyboard::key::Code::KeyF) && self.editor.is_none() {
            return Task::done(Message::FocusSearch);
        }
        if !browsing || modifiers.control() || modifiers.alt() || modifiers.logo() {
            return Task::none();
        }
        let keyboard::Key::Named(named) = key else {
            return Task::none();
        };
        match named {
            keyboard::key::Named::ArrowDown => Task::done(Message::Step(1)),
            keyboard::key::Named::ArrowUp => Task::done(Message::Step(-1)),
            keyboard::key::Named::PageDown => Task::done(Message::Step(PAGE)),
            keyboard::key::Named::PageUp => Task::done(Message::Step(-PAGE)),
            keyboard::key::Named::Home => Task::done(Message::Step(isize::MIN / 2)),
            keyboard::key::Named::End => Task::done(Message::Step(isize::MAX / 2)),
            keyboard::key::Named::Enter if self.selected.is_some() => Task::done(Message::Copy(Copied::Password)),
            keyboard::key::Named::Delete if self.selected.is_some() => Task::done(Message::Trash),
            _ => Task::none(),
        }
    }
}
