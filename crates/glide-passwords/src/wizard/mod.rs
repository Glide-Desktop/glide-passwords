mod create;
#[cfg(test)]
mod tests;
mod view;

use glide_ipc::keychain::{ApiKey, Hidden, Login, Request, Response, TwoFactor, TwoFactorMethod};
use glide_sdk::chooser::{self, Ask, Chosen, Purpose};
use glide_sdk::widget as ui;
use glide_sdk::{Lang, Shell};
use iced::Task;

use crate::app::{App, Message, ask};
use crate::i18n::Key;

pub use create::{Create, CreateEvent, create};
pub use view::{labelled, view};

pub const US: &str = "https://vault.bitwarden.com";
pub const EU: &str = "https://vault.bitwarden.eu";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Kind,
    Login,
    TwoFactor,
    Sync,
    KeePass,
}

impl Step {
    const fn number(self) -> usize {
        match self {
            Self::Kind => 1,
            Self::Login | Self::KeePass => 2,
            Self::TwoFactor => 3,
            Self::Sync => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Bitwarden,
    Local,
    KeePass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Server {
    #[default]
    Us,
    Eu,
    Own,
}

#[derive(Debug, Clone, Default)]
pub struct Wizard {
    pub step: Step,
    pub kind: Kind,
    pub server: Server,
    pub url: String,
    pub email: String,
    pub password: String,
    pub shown: bool,
    pub code: String,
    pub method: Option<TwoFactorMethod>,
    pub methods: Vec<TwoFactorMethod>,
    pub remember: bool,
    pub name: String,
    pub busy: bool,
    pub error: Option<String>,
    pub shakes: u32,
    pub vault: Option<String>,
    pub api: Option<ApiDraft>,
    pub prompt: Prompt,
    pub file: Option<std::path::PathBuf>,
    pub ticket: u64,
}

static TICKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn ticket(wizard: &mut Wizard) -> u64 {
    wizard.ticket = TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    wizard.ticket
}

impl Wizard {
    const fn steps(&self) -> usize {
        if matches!(self.kind, Kind::KeePass) { 2 } else { 4 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Prompt {
    #[default]
    TwoStep,
    Device,
}

#[derive(Debug, Clone, Default)]
pub struct ApiDraft {
    pub client_id: String,
    pub client_secret: String,
    pub shown: bool,
}

fn api_event(wizard: &mut Wizard, event: Event) {
    match event {
        Event::ApiKey(on) => {
            wizard.api = on.then(ApiDraft::default);
            wizard.error = None;
        }
        Event::ToggleClientSecret => {
            if let Some(api) = wizard.api.as_mut() {
                api.shown = !api.shown;
            }
        }
        Event::ClientId(value) => {
            if let Some(api) = wizard.api.as_mut() {
                api.client_id = value;
            }
        }
        Event::ClientSecret(value) => {
            if let Some(api) = wizard.api.as_mut() {
                api.client_secret = value;
            }
        }
        _ => {}
    }
}

impl Wizard {
    #[must_use]
    pub fn server_url(&self) -> String {
        match self.server {
            Server::Us => US.to_string(),
            Server::Eu => EU.to_string(),
            Server::Own => self.url.trim().trim_end_matches('/').to_string(),
        }
    }

    #[must_use]
    pub fn login(&self) -> Login {
        Login {
            server: self.server_url(),
            email: self.email.trim().to_string(),
            password: Hidden::new(self.password.clone()),
            name: if self.name.trim().is_empty() { "Bitwarden".to_string() } else { self.name.trim().to_string() },
            two_factor: self
                .method
                .filter(|_| !self.code.is_empty() && self.prompt == Prompt::TwoStep)
                .map(|method| TwoFactor { method, code: self.code.clone(), remember: self.remember }),
            device_code: (self.prompt == Prompt::Device && !self.code.is_empty()).then(|| self.code.clone()),
            api_key: self.api.as_ref().map(|api| ApiKey {
                client_id: api.client_id.trim().to_string(),
                client_secret: Hidden::new(api.client_secret.trim().to_string()),
            }),
        }
    }

    #[must_use]
    pub fn can_sign_in(&self) -> bool {
        let address = self.server != Server::Own
            || self.url.trim().starts_with("https://")
            || self.url.trim().starts_with("http://localhost");
        let key = self
            .api
            .as_ref()
            .is_none_or(|api| api.client_id.trim().starts_with("user.") && !api.client_secret.trim().is_empty());
        address && key && self.email.contains('@') && !self.password.is_empty() && !self.busy
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Kind(Kind),
    Next,
    Back,
    Server(Server),
    Url(String),
    Email(String),
    Password(String),
    TogglePassword,
    SignIn,
    Reply(u64, Result<Response, String>),
    EmailSent(Result<Response, String>),
    Code(String),
    Remember(bool),
    OtherMethod,
    Name(String),
    Finish,
    Close,
    ApiKey(bool),
    ClientId(String),
    ClientSecret(String),
    ToggleClientSecret,
    FileChosen(Chosen),
    OpenFile,
}

fn keepass_event(wizard: &mut Wizard, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    match event {
        Event::FileChosen(Chosen::Paths(paths)) => {
            if let Some(path) = paths.into_iter().next() {
                if wizard.name.trim().is_empty() {
                    wizard.name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
                }
                wizard.file = Some(path);
                wizard.password.clear();
                wizard.shown = false;
                wizard.error = None;
                wizard.step = Step::KeePass;
            }
        }
        Event::FileChosen(Chosen::Failed(message)) => shell.toast(message),
        Event::OpenFile => {
            let Some(path) = wizard.file.as_ref().filter(|_| !wizard.password.is_empty() && !wizard.busy) else {
                return Task::none();
            };
            let request = Request::AddKeePass {
                path: glide_config::uri::file_uri(path),
                password: Hidden::new(wizard.password.clone()),
                name: wizard.name.trim().to_string(),
            };
            wizard.busy = true;
            wizard.error = None;
            let ticket = ticket(wizard);
            return ask(request, move |result| Message::Wizard(Event::Reply(ticket, result)));
        }
        _ => {}
    }
    Task::none()
}

fn choose_file(lang: Lang) -> Task<Message> {
    let ask = Ask {
        purpose: Purpose::Open,
        title: Key::OpenKeePass.text(lang).to_string(),
        accept: Key::OpenAccept.text(lang).to_string(),
        name: None,
        folder: glide_config::home(),
    };
    Task::perform(chooser::spawn(ask), |chosen| Message::Wizard(Event::FileChosen(chosen.unwrap_or(Chosen::Cancelled))))
}

fn reply(app: &mut App, result: Result<Response, String>) -> Task<Message> {
    let lang = app.lang;
    let Some(wizard) = app.wizard.as_mut() else {
        return Task::none();
    };
    wizard.busy = false;
    let retried = wizard.step == Step::TwoFactor && !wizard.code.is_empty();
    match result {
        Ok(Response::NeedsTwoFactor { .. }) if retried && wizard.prompt == Prompt::TwoStep => {
            wizard.error = Some(Key::WrongCode.text(lang).into());
            wizard.shakes += 1;
            wizard.code.clear();
        }
        Ok(Response::NeedsTwoFactor { methods }) => {
            wizard.method = methods
                .iter()
                .copied()
                .find(|method| *method == TwoFactorMethod::Authenticator)
                .or_else(|| methods.first().copied());
            wizard.methods = methods;
            wizard.code.clear();
            wizard.remember |= wizard.step != Step::TwoFactor;
            wizard.prompt = Prompt::TwoStep;
            wizard.step = Step::TwoFactor;
        }
        Ok(Response::NeedsDeviceCode) => {
            if retried && wizard.prompt == Prompt::Device {
                wizard.error = Some(Key::WrongCode.text(lang).into());
                wizard.shakes += 1;
            }
            wizard.prompt = Prompt::Device;
            wizard.method = None;
            wizard.methods.clear();
            wizard.code.clear();
            wizard.step = Step::TwoFactor;
        }
        Ok(Response::VaultAdded { .. }) if wizard.kind == Kind::KeePass => {
            app.wizard = None;
            return app.reload();
        }
        Ok(Response::VaultAdded { vault }) => {
            wizard.vault = Some(vault);
            if wizard.name.trim().is_empty() {
                wizard.name = "Bitwarden".to_string();
            }
            wizard.step = Step::Sync;
            wizard.password.clear();
            return app.reload();
        }
        Ok(Response::WrongPassword) if wizard.kind == Kind::KeePass => {
            wizard.error = Some(lang.pick("Майстер-пароль не підійшов", "The master password is wrong").into());
            wizard.password.clear();
            wizard.shakes += 1;
        }
        Ok(Response::WrongPassword) => {
            wizard.error = Some(
                lang.pick("Пошта або майстер-пароль не підходять", "The email or master password is wrong").into(),
            );
        }
        Ok(Response::Unsupported) => {
            wizard.error = Some(
                lang.pick("Немає теки даних, де зберегти акаунт", "There is no data folder to keep the account in")
                    .into(),
            );
        }
        Ok(Response::Error { message }) | Err(message) => wizard.error = Some(crate::app::humane(lang, &message)),
        Ok(_) => {}
    }
    Task::none()
}

pub fn update(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let Some(wizard) = app.wizard.as_mut() else {
        return Task::none();
    };
    match event {
        Event::Kind(kind) => wizard.kind = kind,
        Event::Next => match wizard.kind {
            Kind::Local => {
                app.wizard = None;
                return Task::done(Message::CreateVault(CreateEvent::Open));
            }
            Kind::KeePass => return choose_file(app.lang),
            Kind::Bitwarden => wizard.step = Step::Login,
        },
        event @ (Event::FileChosen(_) | Event::OpenFile) => return keepass_event(wizard, event, shell),
        Event::Back => {
            wizard.error = None;
            wizard.shown = false;
            wizard.step = match wizard.step {
                Step::Login | Step::KeePass => Step::Kind,
                Step::TwoFactor => Step::Login,
                other => other,
            };
            wizard.prompt = Prompt::TwoStep;
            wizard.code.clear();
        }
        Event::Server(server) => wizard.server = server,
        Event::Url(value) => wizard.url = value,
        Event::Email(value) => wizard.email = value,
        Event::Password(value) => wizard.password = value,
        Event::TogglePassword => wizard.shown = !wizard.shown,
        event @ (Event::ApiKey(_) | Event::ClientId(_) | Event::ClientSecret(_) | Event::ToggleClientSecret) => {
            api_event(wizard, event);
        }
        Event::SignIn => {
            if wizard.busy || (wizard.step == Step::TwoFactor && wizard.code.len() != 6) {
                return Task::none();
            }
            wizard.busy = true;
            wizard.error = None;
            let login = wizard.login();
            let ticket = ticket(wizard);
            return ask(Request::AddBitwarden { login: Box::new(login) }, move |result| {
                Message::Wizard(Event::Reply(ticket, result))
            });
        }
        Event::Reply(ticket, result) => {
            if app.wizard.as_ref().is_some_and(|wizard| wizard.ticket == ticket) {
                return reply(app, result);
            }
        }
        Event::Code(value) => {
            wizard.code = ui::only_digits(&value, 6);
            if wizard.code.len() == 6 && !wizard.busy {
                return Task::done(Message::Wizard(Event::SignIn));
            }
        }
        Event::Remember(on) => wizard.remember = on,
        Event::OtherMethod => {
            let next = wizard.methods.iter().copied().find(|method| Some(*method) != wizard.method);
            if let Some(method) = next {
                wizard.method = Some(method);
                wizard.code.clear();
                wizard.error = None;
                if method == TwoFactorMethod::Email {
                    let login = Box::new(wizard.login());
                    return ask(Request::SendLoginEmail { login }, |result| Message::Wizard(Event::EmailSent(result)));
                }
            }
        }
        Event::EmailSent(result) => match result {
            Ok(Response::Done) => shell.toast(Key::EmailSent.text(app.lang)),
            Ok(Response::Error { message }) | Err(message) => {
                wizard.error = Some(crate::app::humane(app.lang, &message));
            }
            Ok(_) => {}
        },
        Event::Name(value) => wizard.name = value,
        Event::Finish => {
            if let (Some(vault), false) = (wizard.vault.clone(), wizard.name.trim().is_empty()) {
                let name = wizard.name.trim().to_string();
                app.wizard = None;
                return ask(Request::RenameVault { vault, name }, Message::Done);
            }
            app.wizard = None;
        }
        Event::Close => app.wizard = None,
    }
    Task::none()
}
