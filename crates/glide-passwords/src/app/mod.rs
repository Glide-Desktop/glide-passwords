mod clipboard;
mod codes;
mod items;
mod keys;
mod messages;
mod selection;
mod snapshot;
#[cfg(test)]
mod tests;

use std::time::Duration;

use glide_ipc::keychain::{Code, Detail, Hidden, ItemKind, ItemRef, LOCAL, Request, Response, Summary, VaultKind};
use glide_sdk::window::Window;
use glide_sdk::{Lang, Paint, Shell};
use iced::{Subscription, Task, keyboard};

use crate::editor::Editor;
use crate::generator::{Recipe, System};
use crate::i18n::Key;
use crate::model::Section;
use crate::prefs::Prefs;
use crate::sends::SendForm;
use crate::wizard::Wizard;
use crate::{client, editor, generator, sends, settings, wizard};

pub use clipboard::{Copied, Placement, placement};
pub use codes::seconds_until;
pub use messages::Message;
pub use snapshot::{Snapshot, load};

const RETRY: Duration = Duration::from_secs(3);

#[must_use]
pub fn daemon_absent(failure: &str) -> bool {
    failure.contains("ServiceUnknown") || failure.contains("NameHasNoOwner") || failure.contains("not activatable")
}

#[derive(Debug, Clone, Default)]
pub struct Generating {
    pub recipe: Recipe,
    pub value: String,
    pub history: bool,
}

impl Generating {
    pub fn fresh() -> Self {
        let recipe = Recipe::default();
        let value = recipe.generate(&mut System);
        Self { recipe, value, history: false }
    }

    pub fn again(&mut self) {
        self.value = self.recipe.generate(&mut System);
    }
}

#[allow(clippy::struct_excessive_bools)] // Independent pieces of window state, each driven by its own message
pub struct App {
    pub lang: Lang,
    pub paint: Paint,
    pub window: Window,
    pub prefs: Prefs,
    pub data: Snapshot,
    pub loaded: bool,
    pub failure: Option<String>,
    pub vault: Option<String>,
    pub section: Section,
    pub query: String,
    pub selected: Option<ItemRef>,
    pub detail: Option<Detail>,
    pub revealed: Option<Hidden>,
    pub code: Option<Code>,
    pub code_expires: u64,
    pub editor: Option<Editor>,
    pub generator: Option<Generating>,
    pub generated: Vec<zeroize::Zeroizing<String>>,
    pub send: SendForm,
    pub wizard: Option<Wizard>,
    pub create: Option<wizard::Create>,
    pub settings: bool,
    pub transfer: Option<crate::transfer::Transfer>,
    pub password_change: Option<crate::settings::PasswordChange>,
    pub edit_when_loaded: Option<ItemRef>,
    pub generate_on_edit: bool,
    pub conflict_pick: usize,
    pub conflict_open: bool,
    pub check_filter: usize,
    pub clipboard: u64,
    pub copied: Option<Hidden>,
    pub now: u64,
    pub modal: glide_sdk::anim::Fade,
}

#[must_use]
pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

pub(crate) fn open_detached(link: String) {
    let _ = std::thread::Builder::new().name("glide-passwords-open".into()).spawn(move || {
        let _ = glide_sdk::system::open(&link, crate::APP_ID);
    });
}

pub const ITEM_ARGUMENT: &str = "--item";

#[must_use]
pub fn item_argument(mut args: impl Iterator<Item = String>) -> Option<ItemRef> {
    let value = loop {
        let arg = args.next()?;
        if arg == ITEM_ARGUMENT {
            break args.next()?;
        }
        if let Some(value) = arg.strip_prefix("--item=") {
            break value.to_string();
        }
    };
    let (vault, id) = value.split_once('/')?;
    (!vault.is_empty() && !id.is_empty()).then(|| ItemRef::new(vault, id))
}

pub fn ask(
    request: Request, done: impl Fn(Result<Response, String>) -> Message + std::marker::Send + 'static,
) -> Task<Message> {
    Task::perform(client::call(request), done)
}

impl App {
    #[must_use]
    pub fn new(shell: &Shell<Message>) -> Self {
        let prefs = Prefs::load();
        Self {
            lang: shell.lang(),
            paint: *shell.paint(),
            window: *shell.window(),
            data: Snapshot::default(),
            loaded: false,
            failure: None,
            vault: None,
            section: Section::Logins,
            query: String::new(),
            selected: item_argument(std::env::args().skip(1)),
            detail: None,
            revealed: None,
            code: None,
            code_expires: 0,
            editor: None,
            generator: None,
            generated: Vec::new(),
            send: SendForm::default(),
            wizard: None,
            create: None,
            settings: false,
            transfer: None,
            password_change: None,
            edit_when_loaded: None,
            generate_on_edit: false,
            conflict_pick: 1,
            conflict_open: false,
            check_filter: 1,
            clipboard: 0,
            copied: None,
            now: unix_now(),
            prefs,
            modal: glide_sdk::anim::Fade::asymmetric(
                false,
                glide_sdk::anim::Speed::EXPAND,
                glide_sdk::anim::Speed::FADE,
            ),
        }
    }

    pub fn t(&self, key: Key) -> &'static str {
        key.text(self.lang)
    }

    #[must_use]
    pub fn modal_shown(&self) -> bool {
        self.settings
            || self.wizard.is_some()
            || self.create.is_some()
            || self.transfer.is_some()
            || self.password_change.is_some()
            || self.conflict_open
    }

    #[must_use]
    pub fn modal_progress(&self) -> f32 {
        self.modal.progress(std::time::Instant::now())
    }

    #[must_use]
    pub fn any_vault(&self) -> bool {
        self.data.vaults.iter().any(|vault| vault.exists)
    }

    #[must_use]
    pub fn all_locked(&self) -> bool {
        self.any_vault() && !self.data.vaults.iter().any(|vault| vault.exists && vault.unlocked)
    }

    #[must_use]
    pub fn has_server(&self) -> bool {
        self.data.vaults.iter().any(|vault| vault.kind == VaultKind::Bitwarden && vault.unlocked)
    }

    #[must_use]
    pub fn summary(&self, item: &ItemRef) -> Option<&Summary> {
        self.data.items.iter().find(|summary| &summary.item == item)
    }

    #[must_use]
    pub fn vault_name<'a>(&'a self, id: &'a str) -> &'a str {
        crate::model::vault_name(&self.data.vaults, id)
    }

    #[must_use]
    pub fn default_vault(&self) -> String {
        let usable = |id: &str| self.data.vaults.iter().any(|vault| vault.id == id && vault.unlocked);
        if usable(&self.data.default) {
            return self.data.default.clone();
        }
        self.data.vaults.iter().find(|vault| vault.unlocked).map_or_else(|| LOCAL.to_string(), |vault| vault.id.clone())
    }

    pub(crate) fn change_prefs(&mut self, change: impl Fn(&mut Prefs)) {
        match Prefs::update(&change) {
            Ok(fresh) => self.prefs = fresh,
            Err(_) => change(&mut self.prefs),
        }
    }

    pub fn check_leaks(&self) -> Task<Message> {
        if self.prefs.leak_check { ask(Request::CheckLeaks, Message::Done) } else { Task::none() }
    }

    pub(crate) fn reply_notice(&self, result: &Result<Response, String>) -> Option<String> {
        match result {
            Ok(Response::WrongPassword) => Some(self.t(Key::WrongPassword).to_string()),
            Ok(Response::Unsupported) => Some(self.t(Key::NotAvailable).to_string()),
            Ok(Response::Error { message }) => Some(humane(self.lang, message)),
            Ok(Response::Locked) => Some(self.t(Key::VaultIsLocked).to_string()),
            Ok(_) => None,
            Err(err) => Some(format!("{}: {err}", self.t(Key::DaemonMissing))),
        }
    }

    fn after(&self, result: &Result<Response, String>, shell: &mut Shell<Message>) {
        if let Some(text) = self.reply_notice(result) {
            shell.toast(text);
        }
    }

    #[allow(clippy::too_many_lines)] // One arm per message; each arm is a short hand-off
    pub fn update(&mut self, message: Message, shell: &mut Shell<Message>) -> Task<Message> {
        match message {
            Message::Window(action) => shell.window_action(action),
            Message::Changed => return self.reload(),
            Message::CheckAgain => return Task::batch([self.check_leaks(), self.reload()]),
            Message::Loaded(Ok(snapshot)) => return self.loaded(snapshot),
            Message::Loaded(Err(err)) => {
                self.failure = Some(err);
                self.loaded = true;
            }
            Message::Reload => return Task::perform(load(), Message::Loaded),
            Message::Vault(vault) => {
                self.vault = vault;
                return self.keep_selection();
            }
            Message::Section(section) => return self.show_section(section),
            Message::Query(query) => {
                self.query = query;
                return self.keep_selection();
            }
            Message::ClearQuery => {
                self.query.clear();
                return self.keep_selection();
            }
            Message::ToggleSort => {
                let by_name = !self.prefs.sort_by_name;
                self.change_prefs(move |prefs| prefs.sort_by_name = by_name);
            }
            Message::Select(item) => {
                self.editor = None;
                return self.select(item);
            }
            Message::Detail(item, result) => return self.detail_ready(&item, result),
            Message::Reveal => return self.reveal(),
            Message::Revealed(item, result) => self.secret_ready(&item, result),
            Message::CodeLoaded(item, result) => self.code_ready(&item, result),
            Message::CodeForCopy(item, Ok(Response::Code { code })) => return self.copy_fresh_code(&item, code, shell),
            Message::Ignored | Message::Frame => {}
            Message::Step(step) => return self.step_selection(step),
            Message::FocusSearch => return iced::widget::operation::focus(crate::view::SEARCH_ID),
            Message::Copy(what) => return self.copy_selected(what, shell),
            Message::CopyText(what, Ok(Response::Secret { secret })) => return self.copy(what, secret, shell),
            Message::CodeForCopy(_, result) | Message::CopyText(_, result) | Message::Done(result) => {
                self.after(&result, shell);
            }
            Message::ShellCopied(token, placed) => return self.shell_copied(token, placed, shell),
            Message::ClipboardCheck(token) => {
                if token != self.clipboard {
                    return Task::none();
                }
                return iced::clipboard::read().map(move |text| Message::ClipboardRead(token, text));
            }
            Message::ClipboardRead(token, text) => return self.clipboard_read(token, text.as_deref()),
            Message::Tick => return self.tick(),
            Message::Sync => return ask(Request::Sync { vault: None }, Message::Done),
            Message::LockAll => return ask(Request::Lock { vault: None }, Message::Done),
            Message::RequestUnlock => return ask(Request::RequestUnlock { vault: None }, Message::Done),
            Message::New(kind) => return self.new_item(kind),
            Message::Edit => {
                let item = self.selected.clone();
                let kind = self.detail.as_ref().map_or(ItemKind::Login, |detail| detail.summary.kind);
                return self.open_editor(item.as_ref(), kind);
            }
            Message::EditorLoaded(editor) => self.editor_loaded(editor),
            Message::EditorUnavailable => {
                self.generate_on_edit = false;
                shell.toast(self.t(Key::EditorUnavailable));
            }
            Message::Editor(event) => return editor::update(self, event, shell),
            Message::Saved(result) => return self.saved(result, shell),
            Message::Trash => return self.trash(shell),
            Message::MoreMenu => self.more_menu(shell),
            Message::Restore => {
                return match self.selected.clone() {
                    Some(item) => ask(Request::Restore { item }, Message::Done),
                    None => Task::none(),
                };
            }
            Message::AskPurge => self.ask_purge(shell),
            Message::Purge(item) => return self.purge(item),
            Message::Generator(event) => return generator::update(self, event, shell),
            Message::Sends(event) => return sends::update(self, event, shell),
            Message::Wizard(event) => return wizard::update(self, event, shell),
            Message::Transfer(event) => return crate::transfer::update(self, event, shell),
            Message::OpenWizard => {
                self.settings = false;
                self.wizard = Some(Wizard::default());
            }
            Message::CreateVault(event) => return wizard::create(self, event, shell),
            Message::Settings(event) => return settings::update(self, event, shell),
            Message::ShowShortcuts => shell.dialog(
                glide_sdk::Dialog::new(self.t(Key::Shortcuts), self.t(Key::ShortcutsBody)).cancel(self.t(Key::Okay)),
            ),
            Message::OpenSettings => {
                self.prefs = Prefs::load();
                self.settings = true;
            }
            Message::CloseSettings => self.settings = false,
            Message::Resolve(item, keep) => {
                self.conflict_open = false;
                return ask(Request::Resolve { item, keep }, Message::Done);
            }
            Message::ConflictPick(index) => self.conflict_pick = index,
            Message::CloseConflict => self.conflict_open = false,
            Message::CheckFilter(index) => self.check_filter = index,
            Message::ChangePasswordOf(item) => return self.change_password_of(item),
            Message::OpenLink(link) => open_detached(with_scheme(&link)),
            Message::Quit => shell.exit(),
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![Subscription::run(client::changes).map(|()| Message::Changed)];
        if let Some(period) = self.tick_period() {
            subscriptions.push(iced::time::every(period).map(|_| Message::Tick));
        }
        if self.failure.is_some() {
            subscriptions.push(iced::time::every(RETRY).map(|_| Message::Reload));
        }
        if self.modal.is_animating(std::time::Instant::now()) {
            subscriptions.push(iced::window::frames().map(|_| Message::Frame));
        }
        Subscription::batch(subscriptions)
    }
}

#[must_use]
pub fn humane(lang: Lang, message: &str) -> String {
    match message.trim() {
        "no such item" => Key::ItemGone.text(lang).to_string(),
        "the vault is locked" => Key::VaultIsLocked.text(lang).to_string(),
        "" => Key::ActionFailed.text(lang).to_string(),
        detail => format!("{} ({detail})", Key::ActionFailed.text(lang)),
    }
}

#[must_use]
pub fn with_scheme(site: &str) -> String {
    if site.contains("://") { site.to_string() } else { format!("https://{site}") }
}

impl glide_sdk::App for App {
    type Message = Message;

    fn new(shell: &mut Shell<Message>) -> (Self, Task<Message>) {
        let app = Self::new(shell);
        let task = app.reload();
        (app, task)
    }

    fn title(&self, _: &Shell<Message>) -> String {
        self.t(Key::AppName).to_string()
    }

    fn update(&mut self, message: Message, shell: &mut Shell<Message>) -> Task<Message> {
        let task = Self::update(self, message, shell);
        let shown = self.modal_shown();
        self.modal.set(shown, std::time::Instant::now());
        task
    }

    fn view<'a>(&'a self, _: &'a Shell<Message>) -> iced::Element<'a, Message> {
        crate::view::view(self)
    }

    fn subscription(&self) -> Subscription<Message> {
        Self::subscription(self)
    }

    fn menus(&self, _: &Shell<Message>) -> Vec<glide_sdk::Menu<Message>> {
        crate::view::menus(self)
    }

    fn window_changed(&mut self, shell: &mut Shell<Message>) -> Task<Message> {
        self.window = *shell.window();
        Task::none()
    }

    fn key(&mut self, event: &keyboard::Event, captured: bool, _: &mut Shell<Message>) -> Task<Message> {
        Self::key(self, event, captured)
    }

    fn paint(&self, _: &Shell<Message>) -> Paint {
        self.paint
    }

    fn look_changed(&mut self, shell: &mut Shell<Message>) -> Task<Message> {
        self.lang = shell.lang();
        self.paint = *shell.paint();
        Task::none()
    }
}
