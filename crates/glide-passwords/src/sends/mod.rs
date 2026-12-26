#[cfg(test)]
mod tests;
mod view;

use glide_ipc::keychain::{Hidden, Request, Response, Send, SendDraft, Vault, VaultKind};
use glide_sdk::Shell;
use iced::Task;
use iced::widget::text_editor;

use crate::app::{App, Message, ask, unix_now};
use crate::i18n::Key;

pub use view::view;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifetime {
    Hour,
    Day,
    Week,
    Month,
    Custom(u32),
}

pub const CUSTOM_DAYS: (u32, u32) = (1, 31);

impl Lifetime {
    #[must_use]
    pub const fn hours(self) -> u32 {
        match self {
            Self::Hour => 1,
            Self::Day => 24,
            Self::Week => 24 * 7,
            Self::Month => 24 * 30,
            Self::Custom(days) => 24 * days,
        }
    }
}

#[allow(clippy::struct_excessive_bools)] // The form's switches, one field each
pub struct SendForm {
    pub open: bool,
    pub name: String,
    pub text: text_editor::Content,
    pub lifetime: Lifetime,
    pub opens: u32,
    pub protect: bool,
    pub password: String,
    pub shown: bool,
    pub hide_text: bool,
    pub hide_email: bool,
    pub vault: String,
    pub created: Option<Send>,
    pub selected: Option<(String, String)>,
    pub query: String,
    pub busy: bool,
    pub copied_at: Option<u64>,
    pub editing: Option<String>,
    pub had_password: bool,
    pub unlimited: bool,
    pub kept_hours: Option<u32>,
}

const COPIED_HOLD: u64 = 2;

impl Default for SendForm {
    fn default() -> Self {
        Self {
            open: true,
            name: String::new(),
            text: text_editor::Content::new(),
            lifetime: Lifetime::Day,
            opens: 5,
            protect: false,
            password: String::new(),
            shown: false,
            hide_text: true,
            hide_email: true,
            vault: String::new(),
            created: None,
            selected: None,
            query: String::new(),
            busy: false,
            copied_at: None,
            editing: None,
            had_password: false,
            unlimited: false,
            kept_hours: None,
        }
    }
}

fn unlocked_servers(vaults: &[Vault]) -> Vec<&Vault> {
    vaults.iter().filter(|vault| vault.kind == VaultKind::Bitwarden && vault.unlocked).collect()
}

fn chosen_server<'a>(servers: &[&'a Vault], wanted: &str) -> Option<&'a Vault> {
    servers.iter().copied().find(|server| server.id == wanted).or_else(|| servers.first().copied())
}

impl SendForm {
    #[must_use]
    pub fn link_copied(&self, now: u64) -> bool {
        self.copied_at.is_some_and(|at| now < at + COPIED_HOLD)
    }

    fn target(&self, vaults: &[Vault]) -> String {
        if self.editing.is_some() && !self.vault.is_empty() {
            return self.vault.clone();
        }
        chosen_server(&unlocked_servers(vaults), &self.vault).map(|server| server.id.clone()).unwrap_or_default()
    }

    fn request(&self, vaults: &[Vault]) -> Request {
        let draft = Box::new(SendDraft {
            vault: self.target(vaults),
            name: self.name.trim().to_string(),
            text: Hidden::new(self.text.text().trim_end().to_string()),
            lifetime_hours: self.kept_hours.filter(|_| self.editing.is_some()).unwrap_or_else(|| self.lifetime.hours()),
            max_access: (!(self.unlimited && self.editing.is_some())).then_some(self.opens),
            password: (self.protect && !self.password.is_empty()).then(|| Hidden::new(self.password.clone())),
            hide_text: self.hide_text,
            hide_email: self.hide_email,
        });
        match self.editing.clone() {
            Some(id) => Request::EditSend { id, keep_password: self.protect && self.password.is_empty(), draft },
            None => Request::CreateSend { draft },
        }
    }

    fn edit(&mut self, send: Send, text: &str, now: u64) {
        self.name.clone_from(&send.name);
        self.text = text_editor::Content::with_text(text);
        self.lifetime = lifetime_left(&send, now);
        let left = send.expires.unwrap_or(send.deletion).saturating_sub(now).div_ceil(3600).max(1);
        self.kept_hours = Some(u32::try_from(left).unwrap_or(u32::MAX));
        self.opens = send.max_access.unwrap_or(5).clamp(1, 99);
        self.unlimited = send.max_access.is_none();
        self.protect = send.has_password;
        self.had_password = send.has_password;
        self.password.clear();
        self.shown = false;
        self.hide_text = send.hide_text;
        self.hide_email = send.hide_email;
        self.vault = send.vault;
        self.editing = Some(send.id);
        self.open = true;
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    New,
    Name(String),
    Text(text_editor::Action),
    Lifetime(Lifetime),
    Opens(u32),
    Protect(bool),
    Password(String),
    Reveal,
    HideText(bool),
    HideEmail(bool),
    Vault(String),
    Create,
    Created(Result<Response, String>),
    Select(String, String),
    CopyLink,
    Mail,
    Disable,
    Edit,
    EditLoaded(String, String, Result<Response, String>),
    StopEditing,
    Delete,
    Done,
    Query(String),
    ClearQuery,
}

#[must_use]
pub fn lifetime_left(send: &Send, now: u64) -> Lifetime {
    let hours = send.expires.unwrap_or(send.deletion).saturating_sub(now).div_ceil(3600);
    match hours {
        0..=1 => Lifetime::Hour,
        2..=24 => Lifetime::Day,
        _ => match u32::try_from(hours.div_ceil(24)).unwrap_or(CUSTOM_DAYS.1) {
            7 => Lifetime::Week,
            30 => Lifetime::Month,
            days => Lifetime::Custom(days.clamp(CUSTOM_DAYS.0, CUSTOM_DAYS.1)),
        },
    }
}

fn failure_notice(app: &App, result: &Result<Response, String>) -> Option<String> {
    match result {
        Ok(Response::Unsupported) => Some(app.t(Key::NeedsServer).to_string()),
        other => app.reply_notice(other),
    }
}

pub fn update(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let form = &mut app.send;
    match event {
        Event::New | Event::Done => {
            let vault = std::mem::take(&mut form.vault);
            *form = SendForm { vault, ..SendForm::default() };
        }
        Event::Name(value) => form.name = value,
        Event::Text(action) => form.text.perform(action),
        Event::Lifetime(value) => {
            form.lifetime = value;
            form.kept_hours = None;
        }
        Event::Opens(value) => {
            form.opens = value.clamp(1, 99);
            form.unlimited = false;
        }
        Event::Protect(on) => form.protect = on,
        Event::Password(value) => form.password = value,
        Event::Reveal => form.shown = !form.shown,
        Event::HideText(on) => form.hide_text = on,
        Event::HideEmail(on) => form.hide_email = on,
        Event::Vault(value) => form.vault = value,
        Event::Create => {
            form.busy = true;
            return ask(form.request(&app.data.vaults), |result| Message::Sends(Event::Created(result)));
        }
        Event::Created(Ok(Response::SendCreated { send })) => {
            form.busy = false;
            form.open = false;
            form.editing = None;
            form.password.clear();
            form.shown = false;
            form.selected = Some((send.vault.clone(), send.id.clone()));
            form.created = Some(*send);
            return app.reload();
        }
        Event::Created(result) => {
            form.busy = false;
            if let Some(text) = failure_notice(app, &result) {
                shell.toast(text);
            }
        }
        Event::Select(vault, id) => {
            form.open = false;
            form.editing = None;
            form.password.clear();
            form.shown = false;
            form.created = app.data.sends.iter().find(|send| send.vault == vault && send.id == id).cloned();
            form.selected = Some((vault, id));
        }
        Event::CopyLink => {
            if let Some(send) = &form.created {
                let link = send.link.clone();
                app.now = unix_now();
                form.copied_at = Some(app.now);
                return iced::clipboard::write(link);
            }
        }
        Event::Mail => {
            if let Some(send) = &form.created {
                let link = format!("mailto:?subject={}&body={}", encode(&send.name), encode(&send.link));
                crate::app::open_detached(link);
            }
        }
        Event::Disable => {
            if let Some(send) = &form.created {
                return ask(Request::DisableSend { vault: send.vault.clone(), id: send.id.clone() }, Message::Done);
            }
        }
        Event::Edit | Event::EditLoaded(..) | Event::StopEditing => return editing(app, event, shell),
        Event::Delete => {
            if let Some(send) = form.created.take() {
                let (vault, query) = (std::mem::take(&mut form.vault), std::mem::take(&mut form.query));
                *form = SendForm { vault, query, ..SendForm::default() };
                return ask(Request::DeleteSend { vault: send.vault, id: send.id }, Message::Done);
            }
        }
        Event::Query(value) => form.query = value,
        Event::ClearQuery => form.query.clear(),
    }
    Task::none()
}

fn editing(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let now = app.now.max(unix_now());
    let form = &mut app.send;
    match event {
        Event::Edit => {
            if let Some(send) = &form.created {
                form.busy = true;
                let (vault, id) = (send.vault.clone(), send.id.clone());
                let request = Request::SendText { vault: vault.clone(), id: id.clone() };
                return ask(request, move |result| {
                    Message::Sends(Event::EditLoaded(vault.clone(), id.clone(), result))
                });
            }
        }
        Event::EditLoaded(vault, id, result) => {
            form.busy = false;
            let asked = form.created.clone().filter(|send| send.vault == vault && send.id == id);
            match (result, asked) {
                (Ok(Response::Secret { secret }), Some(send)) => form.edit(send, secret.expose(), now),
                (Ok(Response::Error { message }) | Err(message), _) => {
                    shell.toast(crate::app::humane(app.lang, &message));
                }
                _ => {}
            }
        }
        Event::StopEditing => {
            form.editing = None;
            form.open = false;
            form.password.clear();
            form.shown = false;
        }
        _ => {}
    }
    Task::none()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}
