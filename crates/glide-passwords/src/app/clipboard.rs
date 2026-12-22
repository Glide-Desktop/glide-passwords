use std::time::Duration;

use glide_ipc::keychain::{Code, Hidden, ItemRef, Request, SecretKind};
use glide_sdk::Shell;
use iced::Task;

use super::{App, Message, ask};
use crate::i18n::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    Username,
    Password,
    Code,
    Link,
    Field(usize),
    CardNumber,
    CardCode,
}

impl Copied {
    const fn is_secret(self) -> bool {
        !matches!(self, Self::Username | Self::Link)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Placed,
    Refused,
    Absent,
}

#[must_use]
pub fn placement(result: &zbus::Result<()>) -> Placement {
    match result {
        Ok(()) => Placement::Placed,
        Err(zbus::Error::MethodError(name, ..)) if name.as_str() == ACCESS_DENIED => Placement::Refused,
        Err(zbus::Error::FDO(inner)) if matches!(**inner, zbus::fdo::Error::AccessDenied(_)) => Placement::Refused,
        Err(_) => Placement::Absent,
    }
}

pub(super) const ACCESS_DENIED: &str = "org.freedesktop.DBus.Error.AccessDenied";

fn copy_here(text: String, token: u64, clears: u32) -> Task<Message> {
    let write = iced::clipboard::write(text);
    if clears == 0 {
        return write;
    }
    let wait =
        Task::perform(async move { tokio::time::sleep(Duration::from_secs(u64::from(clears))).await }, move |()| {
            Message::ClipboardCheck(token)
        });
    Task::batch([write, wait])
}

impl App {
    pub(crate) fn copy(&mut self, what: Copied, secret: Hidden, shell: &mut Shell<Message>) -> Task<Message> {
        self.clipboard += 1;
        let token = self.clipboard;
        let text = secret.expose().to_string();
        self.copied = Some(secret);
        let label = match what {
            Copied::Username => Key::CopiedUsername,
            Copied::Password => Key::CopiedPassword,
            Copied::Code => Key::CopiedCode,
            Copied::Link => Key::CopiedLink,
            Copied::Field(_) | Copied::CardNumber | Copied::CardCode => Key::CopiedSecret,
        };
        let clears = self.prefs.clear_after;
        let note = if clears > 0 && what != Copied::Link {
            format!("{} · {}", self.t(label), self.t(Key::ClearsIn).replace("{n}", &clears.to_string()))
        } else {
            self.t(label).to_string()
        };
        shell.toast_with(note, self.t(Key::Okay), Message::Ignored);
        if what.is_secret() {
            let secret = zeroize::Zeroizing::new(text);
            return Task::perform(
                async move { placement(&glide_sdk::system::copy_secret(&secret, clears)) },
                move |placed| Message::ShellCopied(token, placed),
            );
        }
        copy_here(text, token, if what == Copied::Link { 0 } else { clears })
    }

    pub(super) fn copy_fresh_code(&mut self, item: &ItemRef, code: Code, shell: &mut Shell<Message>) -> Task<Message> {
        let text = Hidden::new(code.code.clone());
        if self.selected.as_ref() == Some(item) {
            self.set_code(code);
        }
        self.copy(Copied::Code, text, shell)
    }

    pub(super) fn copy_selected(&mut self, what: Copied, shell: &mut Shell<Message>) -> Task<Message> {
        let Some(item) = self.selected.clone() else {
            return Task::none();
        };
        match what {
            Copied::Username => {
                let name = self
                    .detail
                    .as_ref()
                    .filter(|detail| detail.summary.item == item)
                    .map(|detail| detail.summary.username.clone())
                    .unwrap_or_default();
                if name.is_empty() {
                    return Task::none();
                }
                self.copy(what, Hidden::new(name), shell)
            }
            Copied::Code => {
                let code = self.code.as_ref().map(|code| code.code.clone()).unwrap_or_default();
                if code.is_empty() {
                    return Task::none();
                }
                if self.code_left() == 0 {
                    return Self::code_for(item, Message::CodeForCopy);
                }
                self.copy(what, Hidden::new(code), shell)
            }
            Copied::Password | Copied::CardNumber | Copied::CardCode | Copied::Field(_) => {
                let secret = match what {
                    Copied::CardNumber => SecretKind::CardNumber,
                    Copied::CardCode => SecretKind::CardCode,
                    Copied::Field(index) => {
                        let Some(field) = self.detail.as_ref().and_then(|detail| detail.fields.get(index)) else {
                            return Task::none();
                        };
                        if !field.hidden {
                            return self.copy(what, Hidden::new(field.value.clone()), shell);
                        }
                        SecretKind::FieldAt(index)
                    }
                    _ => SecretKind::Password,
                };
                ask(Request::Secret { item, secret }, move |result| Message::CopyText(what, result))
            }
            Copied::Link => Task::none(),
        }
    }

    pub(super) fn shell_copied(&mut self, token: u64, placed: Placement, shell: &mut Shell<Message>) -> Task<Message> {
        if token != self.clipboard {
            return Task::none();
        }
        match placed {
            Placement::Placed => Task::none(),
            Placement::Absent => match &self.copied {
                Some(secret) => copy_here(secret.expose().to_string(), token, self.prefs.clear_after),
                None => Task::none(),
            },
            Placement::Refused => {
                self.copied = None;
                shell.toast(self.t(Key::CopyRefused));
                Task::none()
            }
        }
    }

    pub(super) fn clipboard_read(&mut self, token: u64, text: Option<&str>) -> Task<Message> {
        let ours = self.copied.as_ref().is_some_and(|copied| text == Some(copied.expose()));
        if token == self.clipboard && ours {
            self.copied = None;
            return iced::clipboard::write(String::new());
        }
        Task::none()
    }
}
