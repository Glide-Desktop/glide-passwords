#[cfg(test)]
mod tests;
mod view;

use glide_ipc::keychain::{Hidden, Request, SyncState, VaultKind};
use glide_sdk::widget::Tone;
use glide_sdk::{Dialog, Item, Shell};
use iced::Task;

use crate::app::{App, Message, ask};
use crate::i18n::{Key, plural};
use crate::prefs::{ClickAction, Prefs};

pub use view::view;

#[derive(Debug, Clone)]
pub enum Event {
    Click(ClickAction),
    Offer(bool),
    TypeFallback(bool),
    ClearAfter(u32),
    PrivateClipboard(bool),
    LockWithScreen(bool),
    LockAfter(u32),
    SecretService(bool),
    LeakCheck(bool),
    Default(String),
    VaultMenu(String),
    Sync(String),
    Remove(String),
    ConfirmRemove(String),
    ChangePassword(String),
    Old(String),
    New(String),
    Repeat(String),
    ToggleSecrets,
    SubmitPassword,
    CancelPassword,
    Soon,
}

#[derive(Debug, Clone, Default)]
pub struct PasswordChange {
    pub vault: String,
    pub old: String,
    pub new: String,
    pub repeat: String,
    pub shown: bool,
}

type Change = Box<dyn Fn(&mut Prefs)>;

fn preference(event: &Event) -> Option<Change> {
    Some(match *event {
        Event::Click(action) => Box::new(move |prefs: &mut Prefs| prefs.click = action),
        Event::Offer(on) => Box::new(move |prefs: &mut Prefs| prefs.offer = on),
        Event::TypeFallback(on) => Box::new(move |prefs: &mut Prefs| prefs.type_fallback = on),
        Event::ClearAfter(seconds) => Box::new(move |prefs: &mut Prefs| prefs.clear_after = seconds),
        Event::PrivateClipboard(on) => Box::new(move |prefs: &mut Prefs| prefs.private_clipboard = on),
        Event::LockWithScreen(on) => Box::new(move |prefs: &mut Prefs| prefs.lock_with_screen = on),
        Event::LockAfter(minutes) => Box::new(move |prefs: &mut Prefs| prefs.lock_after = minutes),
        Event::SecretService(on) => Box::new(move |prefs: &mut Prefs| prefs.secret_service = on),
        Event::LeakCheck(on) => Box::new(move |prefs: &mut Prefs| prefs.leak_check = on),
        _ => return None,
    })
}

pub fn update(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let change = preference(&event);
    let leak_check_turned_on = matches!(event, Event::LeakCheck(true)) && !app.prefs.leak_check;
    let secret_service = match event {
        Event::SecretService(on) if on != app.prefs.secret_service => Some(on),
        _ => None,
    };
    match event {
        Event::Click(_)
        | Event::Offer(_)
        | Event::TypeFallback(_)
        | Event::ClearAfter(_)
        | Event::PrivateClipboard(_)
        | Event::LockWithScreen(_)
        | Event::LockAfter(_)
        | Event::SecretService(_)
        | Event::LeakCheck(_) => {}
        Event::Default(vault) => return ask(Request::SetDefault { vault }, Message::Done),
        Event::VaultMenu(vault) => shell.context_menu(vault_menu(app, vault)),
        Event::Sync(vault) => return ask(Request::Sync { vault: Some(vault) }, Message::Done),
        Event::Remove(vault) => match remove_dialog(app, &vault) {
            Some(dialog) => shell.dialog(dialog),
            None => return ask(Request::RemoveVault { vault }, Message::Done),
        },
        Event::ConfirmRemove(vault) => return ask(Request::RemoveVault { vault }, Message::Done),
        Event::ChangePassword(vault) => {
            app.password_change = Some(PasswordChange { vault, ..PasswordChange::default() });
        }
        Event::Old(value) => {
            if let Some(change) = app.password_change.as_mut() {
                change.old = value;
            }
        }
        Event::New(value) => {
            if let Some(change) = app.password_change.as_mut() {
                change.new = value;
            }
        }
        Event::Repeat(value) => {
            if let Some(change) = app.password_change.as_mut() {
                change.repeat = value;
            }
        }
        Event::ToggleSecrets => {
            if let Some(change) = app.password_change.as_mut() {
                change.shown = !change.shown;
            }
        }
        Event::SubmitPassword => {
            let Some(change) = app.password_change.take() else {
                return Task::none();
            };
            if change.new != change.repeat || change.new.is_empty() {
                shell.toast(app.t(Key::Mismatch));
                app.password_change = Some(change);
                return Task::none();
            }
            return ask(
                Request::ChangePassword {
                    vault: change.vault,
                    old: Hidden::new(change.old),
                    new: Hidden::new(change.new),
                },
                Message::Done,
            );
        }
        Event::CancelPassword => app.password_change = None,
        Event::Soon => shell.toast(app.t(Key::Soon)),
    }
    if let Some(change) = change {
        app.change_prefs(change);
        if leak_check_turned_on {
            return app.check_leaks();
        }
        if let Some(enabled) = secret_service {
            if !enabled {
                shell.toast(app.t(Key::SecretServiceOff));
            }
            return ask(Request::SecretService { enabled }, Message::Done);
        }
    }
    Task::none()
}

fn remove_dialog(app: &App, vault: &str) -> Option<Dialog<Message>> {
    let known = app.data.vaults.iter().find(|known| known.id == vault);
    if known.is_some_and(|known| known.kind == VaultKind::KeePass) {
        return None;
    }
    let name = known.map_or(vault, |known| known.name.as_str());
    let mut body = app.t(Key::RemoveVaultBody).to_string();
    if let Some(SyncState::Offline { pending }) = known.map(|known| &known.sync)
        && *pending > 0
    {
        let queued = plural(app.lang, u64::from(*pending), [Key::QueuedOne, Key::QueuedFew, Key::QueuedMany]);
        body = format!("{body}\n\n{}", app.t(Key::RemoveVaultPending).replace("{queued}", &queued));
    }
    Some(
        Dialog::new(app.t(Key::RemoveVaultTitle).replace("{name}", name), body)
            .choice(app.t(Key::RemoveVault), Tone::Danger, Message::Settings(Event::ConfirmRemove(vault.to_string())))
            .cancel(app.t(Key::Cancel)),
    )
}

fn vault_menu(app: &App, vault: String) -> Vec<Item<Message>> {
    if app.data.vaults.iter().any(|known| known.id == vault && known.kind == VaultKind::KeePass) {
        return vec![
            Item::action(app.t(Key::Reread), Message::Settings(Event::Sync(vault.clone()))),
            Item::separator(),
            Item::action(app.t(Key::ForgetFile), Message::Settings(Event::Remove(vault))),
        ];
    }
    vec![
        Item::action(app.t(Key::Sync), Message::Settings(Event::Sync(vault.clone()))),
        Item::action(app.t(Key::ChangeVaultPassword), Message::Settings(Event::ChangePassword(vault.clone()))),
        Item::separator(),
        Item::action(app.t(Key::RemoveVault), Message::Settings(Event::Remove(vault))),
    ]
}
