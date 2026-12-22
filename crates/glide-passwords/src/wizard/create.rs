use glide_ipc::keychain::{Hidden, Request, Response};
use glide_sdk::Shell;
use glide_sdk::theme::{SP1, SP2, SP4, TextStyle};
use glide_sdk::widget::{self as ui, Tone};
use iced::widget::{Column, Space, column, row};
use iced::{Element, Fill, Task};

use super::labelled;
use crate::app::{App, Message, ask};
use crate::i18n::Key;

#[derive(Debug, Clone, Default)]
pub struct Create {
    pub password: String,
    pub repeat: String,
    pub mismatch: bool,
    pub busy: bool,
    pub shown: bool,
}

#[derive(Debug, Clone)]
pub enum CreateEvent {
    Open,
    Password(String),
    Repeat(String),
    Reveal,
    Submit,
    Reply(Result<Response, String>),
    Close,
}

pub fn create(app: &mut App, event: CreateEvent, shell: &mut Shell<Message>) -> Task<Message> {
    if let CreateEvent::Open = event {
        app.create = Some(Create::default());
        return Task::none();
    }
    let Some(form) = app.create.as_mut() else {
        return Task::none();
    };
    match event {
        CreateEvent::Open => {}
        CreateEvent::Password(value) => {
            form.password = value;
            form.mismatch = false;
        }
        CreateEvent::Repeat(value) => {
            form.repeat = value;
            form.mismatch = false;
        }
        CreateEvent::Reveal => form.shown = !form.shown,
        CreateEvent::Submit => {
            if form.password.is_empty() || form.password != form.repeat {
                form.mismatch = true;
                return Task::none();
            }
            form.busy = true;
            let password = Hidden::new(form.password.clone());
            return ask(Request::Create { password }, |result| Message::CreateVault(CreateEvent::Reply(result)));
        }
        CreateEvent::Reply(Ok(Response::Done)) => {
            app.create = None;
            return app.reload();
        }
        CreateEvent::Reply(result) => {
            form.busy = false;
            match result {
                Ok(Response::Error { message }) => shell.toast(crate::app::humane(app.lang, &message)),
                Err(err) => shell.toast(crate::app::humane(app.lang, &err)),
                _ => {}
            }
        }
        CreateEvent::Close => app.create = None,
    }
    Task::none()
}

pub(super) fn create_view<'a>(app: &'a App, form: &'a Create) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut content = Column::new()
        .spacing(SP4)
        .push(
            column![
                ui::text(t(Key::CreateVault), TextStyle::T2),
                ui::text(t(Key::CreateVaultBody), TextStyle::CALL).color(paint.fg_2())
            ]
            .spacing(SP1),
        )
        .push(labelled(
            &paint,
            t(Key::VaultPassword),
            ui::password_field(
                &paint,
                t(Key::VaultPassword),
                &form.password,
                form.shown,
                |value| Message::CreateVault(CreateEvent::Password(value)),
                Message::CreateVault(CreateEvent::Reveal),
            ),
        ))
        .push(labelled(
            &paint,
            t(Key::RepeatPassword),
            ui::password_field(
                &paint,
                t(Key::RepeatPassword),
                &form.repeat,
                form.shown,
                |value| Message::CreateVault(CreateEvent::Repeat(value)),
                Message::CreateVault(CreateEvent::Reveal),
            ),
        ));
    if !form.password.is_empty() {
        let level = glide_ipc::keychain::strength(&form.password);
        if let Some(strength) = crate::view::strength(level) {
            content = content.push(ui::strength_line(
                &paint,
                strength,
                crate::view::strength_text(app, strength, &form.password),
            ));
        }
    }
    if form.mismatch {
        content = content.push(ui::text(t(Key::Mismatch), TextStyle::CAP).color(paint.danger()));
    }
    content = content.push(
        row![
            Space::new().width(Fill),
            ui::secondary(&paint, t(Key::Cancel), Message::CreateVault(CreateEvent::Close)),
            ui::button(
                &paint,
                t(Key::CreateVault),
                Tone::Accent,
                (!form.busy).then_some(Message::CreateVault(CreateEvent::Submit))
            ),
        ]
        .spacing(SP2),
    );
    crate::view::dialog_frame(app, 480.0, content, Message::CreateVault(CreateEvent::Close))
}
