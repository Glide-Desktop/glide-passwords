use glide_ipc::keychain::{ItemKind, Summary};
use glide_sdk::theme::{SP2, SP3, SP4};
use glide_sdk::widget::{self as ui, VaultState};
use iced::widget::{Column, column, container, row, text_input};
use iced::{Alignment, Element, Fill, Padding};

use super::SEARCH_ID;
use crate::app::{App, Message};
use crate::i18n::Key;
use crate::icons::Icon;
use crate::model::{self, Section};

pub const LIST: f32 = 344.0;

pub(super) fn list_column(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let total = model::count(&app.data.items, app.vault.as_deref(), app.section);
    let phrase = match app.section {
        Section::Logins => Key::SearchLogins,
        Section::Passkeys => Key::SearchPasskeys,
        Section::Codes => Key::SearchCodes,
        Section::Cards => Key::SearchCards,
        Section::Notes => Key::SearchNotes,
        Section::Trash => Key::SearchTrash,
        _ => Key::SearchIn,
    };
    let placeholder = app.t(phrase).replace("{n}", &total.to_string());
    let input = text_input(&placeholder, &app.query).id(SEARCH_ID).on_input(Message::Query);
    let search = ui::search_input(&paint, input, (!app.query.is_empty()).then_some(Message::ClearQuery), "");
    let top = row![
        container(search).width(Fill),
        ui::icon_button(&paint, Icon::Sort, app.t(Key::Sorting), Some(Message::ToggleSort), app.prefs.sort_by_name),
    ]
    .spacing(SP2)
    .align_y(Alignment::Center);
    let (current, other) = if app.prefs.sort_by_name { (Key::ByName, Key::Recent) } else { (Key::Recent, Key::ByName) };
    let items = model::visible(&app.data.items, app.vault.as_deref(), app.section, &app.query, app.prefs.sort_by_name);
    let body: Element<'_, Message> = if items.is_empty() {
        let (title, text) = if app.query.is_empty() {
            (app.t(Key::NothingHere), app.t(Key::NothingHereBody))
        } else {
            (app.t(Key::NoMatches), "")
        };
        container(ui::empty_note(&paint, Icon::Search, title, text)).padding(SP4).into()
    } else {
        let rows: Vec<Element<'_, Message>> = items.into_iter().map(|summary| entry(app, summary)).collect();
        ui::scrollable(&paint, Column::with_children(rows).spacing(2).padding(Padding::from([0.0, SP2])))
            .height(Fill)
            .into()
    };
    let column = column![
        container(top).padding(Padding::from([SP3, SP3]).bottom(SP2)),
        container(ui::caption_row(&paint, app.t(current), app.t(other))).padding(Padding::from([0.0, SP3])),
        body,
    ];
    ui::pane(paint.view_bg(), 0.0, column).width(LIST).into()
}

fn entry<'a>(app: &'a App, summary: &'a Summary) -> Element<'a, Message> {
    let paint = app.paint;
    let selected = app.selected.as_ref() == Some(&summary.item);
    let mut trailing: Vec<Element<'a, Message>> = Vec::new();
    if summary.has_totp {
        trailing.push(ui::icon(Icon::Timer, 14.0, paint.fg_3()));
    }
    if summary.has_passkey {
        trailing.push(ui::icon(Icon::Passkey, 14.0, paint.fg_3()));
    }
    let vault = app.data.vaults.iter().find(|vault| vault.id == summary.item.vault);
    let dot = match vault.map(model::vault_state) {
        Some(VaultState::Synced) => paint.ok(),
        Some(VaultState::Pending) => paint.warn(),
        _ => paint.fg_4(),
    };
    trailing.push(ui::dot(dot, 6.0));
    let subtitle = match summary.kind {
        ItemKind::Login | ItemKind::Identity => summary.username.clone(),
        ItemKind::Card | ItemKind::Note => summary.folder.clone(),
    };
    let lead: Element<'a, Message> = match summary.kind {
        ItemKind::Note => ui::glyph_tile(&paint, Icon::Note, 32.0, selected),
        ItemKind::Card => ui::glyph_tile(&paint, Icon::Card, 32.0, selected),
        _ => ui::mark_tile(&paint, &summary.name, 32.0, selected),
    };
    ui::entry_row(
        &paint,
        lead,
        summary.name.as_str(),
        subtitle,
        trailing,
        selected,
        Message::Select(summary.item.clone()),
    )
}
