use glide_ipc::keychain::SyncState;
use glide_sdk::Paint;
use glide_sdk::theme::{SP1, SP2, SP3, SP4, TextStyle};
use glide_sdk::widget::{self as ui, Severity, SyncLine, VaultState};
use iced::widget::{Column, Space, container};
use iced::{Element, Fill, Padding};

use super::{Labeled, labeled};
use crate::app::{App, Message};
use crate::i18n::{Key, plural};
use crate::icons::Icon;
use crate::model::{self, Section};

pub const SIDEBAR: f32 = 232.0;

fn section_label(section: Section) -> Key {
    match section {
        Section::All => Key::All,
        Section::Logins => Key::Logins,
        Section::Passkeys => Key::Passkeys,
        Section::Codes => Key::Codes,
        Section::Cards => Key::Cards,
        Section::Notes => Key::Notes,
        Section::Sends => Key::Sent,
        Section::Check => Key::Check,
        Section::Trash => Key::Trash,
    }
}

const fn section_icon(section: Section) -> Icon {
    match section {
        Section::All => Icon::Grid,
        Section::Logins => Icon::Key,
        Section::Passkeys => Icon::Passkey,
        Section::Codes => Icon::Timer,
        Section::Cards => Icon::Card,
        Section::Notes => Icon::Note,
        Section::Sends => Icon::Send,
        Section::Check => Icon::Shield,
        Section::Trash => Icon::Trash,
    }
}

fn count_text<'a>(paint: &Paint, count: usize) -> Element<'a, Message> {
    ui::text(count.to_string(), TextStyle { size_px: 11.0, line_height_px: 14.0, weight: 600, ..TextStyle::NUM })
        .color(paint.fg_3())
        .into()
}

pub(super) fn sidebar(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let mut vaults: Vec<Labeled<Option<String>>> = vec![labeled(None, app.t(Key::AllVaults).to_string())];
    vaults.extend(
        app.data
            .vaults
            .iter()
            .filter(|vault| vault.exists)
            .map(|vault| labeled(Some(vault.id.clone()), vault.name.clone())),
    );
    let chosen = vaults.iter().find(|choice| choice.0 == app.vault).cloned();
    let glyph = match app.vault.as_ref().and_then(|id| app.data.vaults.iter().find(|vault| &vault.id == id)) {
        None => Icon::Grid,
        Some(vault) if vault.kind == glide_ipc::keychain::VaultKind::Local => Icon::Drive,
        Some(vault) if vault.kind == glide_ipc::keychain::VaultKind::KeePass => Icon::Key,
        Some(_) => Icon::Cloud,
    };
    let total = model::count(&app.data.items, None, Section::All);
    let marks: Vec<(Option<String>, Option<iced::Color>, String)> = std::iter::once((None, None, total.to_string()))
        .chain(app.data.vaults.iter().filter(|vault| vault.exists).map(|vault| {
            let colour = match model::vault_state(vault) {
                VaultState::Synced => paint.ok(),
                VaultState::Pending => paint.warn(),
                _ => paint.fg_4(),
            };
            (Some(vault.id.clone()), Some(colour), vault.count.to_string())
        }))
        .collect();
    let picker = ui::dropdown_decorated(
        &paint,
        Some(ui::glyph_tile(&paint, glyph, 22.0, true)),
        TextStyle { weight: 600, ..TextStyle::CALL },
        vaults,
        chosen,
        |picked| Message::Vault(picked.0),
        move |option: &Labeled<Option<String>>| {
            marks
                .iter()
                .find(|(id, ..)| *id == option.0)
                .map_or((None, None), |(_, colour, count)| (*colour, Some(count.clone())))
        },
        Some(ui::MenuAction::new(ui::Icon::Plus, app.t(Key::AddVaultEllipsis), Message::OpenWizard)),
    );
    let mut column = Column::new().spacing(2).push(container(picker).padding(Padding::from([0.0, SP1]).bottom(SP1)));
    column = column.push(heading(&paint, app.t(Key::Categories), SP3));
    for section in Section::CATEGORIES {
        let count = if section == Section::Sends {
            app.data.sends.iter().filter(|send| app.vault.as_ref().is_none_or(|vault| &send.vault == vault)).count()
        } else {
            model::count(&app.data.items, app.vault.as_deref(), section)
        };
        column = column.push(
            ui::SidebarItem::new(&paint, app.t(section_label(section)))
                .glyph(section_icon(section))
                .accessory(count_text(&paint, count))
                .selected(app.section == section)
                .current(app.section == section)
                .on_press(Some(Message::Section(section))),
        );
    }
    column = column.push(heading(&paint, app.t(Key::Security), SP4));
    let problems = model::problems(&app.data.report, app.vault.as_deref());
    let flagged: Element<'_, Message> =
        if problems > 0 { ui::badge(&paint, problems.to_string(), Severity::Warn) } else { count_text(&paint, 0) };
    column = column.push(
        ui::SidebarItem::new(&paint, app.t(Key::Check))
            .glyph(Icon::Shield)
            .accessory(flagged)
            .selected(app.section == Section::Check)
            .current(app.section == Section::Check)
            .on_press(Some(Message::Section(Section::Check))),
    );
    column = column.push(
        ui::SidebarItem::new(&paint, app.t(Key::Trash))
            .glyph(Icon::Trash)
            .accessory(count_text(&paint, model::count(&app.data.items, app.vault.as_deref(), Section::Trash)))
            .selected(app.section == Section::Trash)
            .current(app.section == Section::Trash)
            .on_press(Some(Message::Section(Section::Trash))),
    );
    column = column.push(Space::new().height(Fill)).push(container(sync_card(app)).padding(Padding::from([0.0, SP1])));
    ui::pane(paint.sidebar_bg(), 0.0, container(column).padding(Padding::from([SP3, SP2])).height(Fill))
        .width(SIDEBAR)
        .into()
}

fn heading<'a>(paint: &Paint, label: &'a str, top: f32) -> Element<'a, Message> {
    container(ui::text(label, TextStyle::MICRO).color(paint.fg_3()))
        .padding(Padding::from([0.0, 14.0]).top(top).bottom(6.0))
        .into()
}

pub fn vault_dot<'a>(app: &App, vault: &str) -> Element<'a, Message> {
    let paint = app.paint;
    let colour = match app.data.vaults.iter().find(|known| known.id == vault).map(model::vault_state) {
        Some(VaultState::Synced) => paint.ok(),
        Some(VaultState::Pending) => paint.warn(),
        _ => paint.fg_4(),
    };
    ui::dot(colour, 8.0)
}

fn sync_card(app: &App) -> Element<'_, Message> {
    let mut vaults: Vec<&glide_ipc::keychain::Vault> = app.data.vaults.iter().filter(|vault| vault.exists).collect();
    vaults.sort_by_key(|vault| vault.id != app.data.default);
    let lines = vaults
        .into_iter()
        .map(|vault| {
            let state = model::vault_state(vault);
            let status = match (&vault.sync, vault.unlocked) {
                (_, false) => app.t(Key::LockedStatus),
                (SyncState::Local, true) => app.t(Key::OnDevice),
                (SyncState::Syncing, true) => app.t(Key::Syncing),
                (SyncState::Synced { .. }, true) => app.t(Key::JustNow),
                (SyncState::Offline { .. }, true) => app.t(Key::OfflineStatus),
                (SyncState::Failed { .. }, true) => app.t(Key::FailedStatus),
            };
            SyncLine { label: vault.name.clone().into(), status: status.into(), state }
        })
        .collect();
    let pending = model::pending(&app.data.vaults);
    let note = (pending > 0)
        .then(|| plural(app.lang, u64::from(pending), [Key::WaitingOne, Key::WaitingFew, Key::WaitingMany]).into());
    ui::sync_card(&app.paint, lines, note)
}
