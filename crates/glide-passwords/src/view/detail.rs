use glide_ipc::keychain::{ItemKind, Matching, Summary};
use glide_sdk::theme::{SP1, SP2, SP3, SP4, SP5, SP6, TextStyle};
use glide_sdk::widget::{self as ui, ListRow, Severity, Size, Tone, VaultState};
use iced::widget::{Column, column, container, row};
use iced::{Alignment, Element, Fill, Padding};

use super::{strength, strength_name};
use crate::app::{App, Copied, Message};
use crate::i18n::{Key, plural};
use crate::icons::Icon;
use crate::model;

fn summary_strength_text(app: &App, summary: &Summary, length: u32) -> String {
    let Some(strength) = strength(summary.strength) else {
        return String::new();
    };
    let tail = if summary.reused > 0 {
        app.t(Key::ReusedIn).replace("{n}", &(summary.reused + 1).to_string())
    } else {
        plural(app.lang, u64::from(length), [Key::CharsOne, Key::CharsFew, Key::CharsMany])
    };
    format!("{} · {tail}", strength_name(app.lang, strength))
}

pub(super) fn detail(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let Some(detail) = app.detail.as_ref().filter(|detail| Some(&detail.summary.item) == app.selected.as_ref()) else {
        return container(ui::empty_note(&paint, Icon::Key, app.t(Key::SelectItem), "")).center(Fill).into();
    };
    let summary = &detail.summary;
    let t = |key: Key| key.text(app.lang);
    let mut page = Column::new().spacing(SP5).push(detail_head(app, detail));
    let rows = detail_rows(app, detail);
    if !rows.is_empty() {
        page = page.push(ui::list(&paint, rows));
    }
    if matches!(summary.kind, ItemKind::Login | ItemKind::Identity) {
        page = page.push(detail_links(app, detail));
    }
    if !detail.notes.trim().is_empty() {
        let notes = container(ui::text(detail.notes.as_str(), TextStyle::CALL).color(paint.fg_2()))
            .padding(Padding::from([SP2, SP3]))
            .width(Fill);
        page = page.push(ui::section(&paint, t(Key::Notes), ui::list(&paint, vec![notes.into()])));
    }
    let created = t(Key::Created).replace("{date}", &crate::i18n::date(app.lang, summary.created, app.now));
    let mut foot = row![ui::text(created, TextStyle::CAP).color(paint.fg_3())].spacing(SP4).align_y(Alignment::Center);
    if detail.history > 0 {
        foot = foot.push(
            ui::text(t(Key::HistoryCount).replace("{n}", &detail.history.to_string()), TextStyle::CAP)
                .color(paint.acc_text()),
        );
    }
    page = page.push(foot);
    ui::scrollable(&paint, container(page).padding(Padding::from([SP5, SP6])).width(Fill)).height(Fill).into()
}

fn detail_head<'a>(app: &'a App, detail: &'a glide_ipc::keychain::Detail) -> Element<'a, Message> {
    let paint = app.paint;
    let summary = &detail.summary;
    let t = |key: Key| key.text(app.lang);
    let vault = app.data.vaults.iter().find(|vault| vault.id == summary.item.vault);
    let chip_state = vault.map_or(VaultState::Local, model::vault_state);
    let vault_label = if summary.folder.is_empty() {
        app.vault_name(&summary.item.vault).to_string()
    } else {
        format!("{} · {}", app.vault_name(&summary.item.vault), summary.folder)
    };
    let mut meta = row![ui::vault_chip(&paint, vault_label, chip_state)].spacing(SP2).align_y(Alignment::Center);
    meta = meta.push(
        ui::text(
            t(Key::Changed).replace("{date}", &crate::i18n::date(app.lang, summary.modified, app.now)),
            TextStyle::CAP,
        )
        .color(paint.fg_3()),
    );
    let tile: Element<'_, Message> = match summary.kind {
        ItemKind::Note => ui::glyph_tile(&paint, Icon::Note, 56.0, true),
        ItemKind::Card => ui::glyph_tile(&paint, Icon::Card, 56.0, true),
        _ => ui::mark_tile(&paint, &summary.name, 56.0, true),
    };
    let mut head = row![tile, column![ui::text(summary.name.as_str(), TextStyle::T2), meta].spacing(SP1).width(Fill)]
        .spacing(SP4)
        .align_y(Alignment::Center);
    if summary.deleted {
        head = head
            .push(ui::glyph_button(
                &paint,
                Icon::Restore,
                t(Key::Restore),
                Tone::Outline,
                Size::Small,
                Some(Message::Restore),
            ))
            .push(ui::sized_button(&paint, t(Key::DeleteForever), Tone::Danger, Size::Small, Some(Message::AskPurge)));
    } else {
        head = head
            .push(ui::glyph_button(
                &paint,
                Icon::Edit,
                t(Key::EditItem),
                Tone::Outline,
                Size::Small,
                Some(Message::Edit),
            ))
            .push(ui::icon_button(&paint, Icon::More, t(Key::More), Some(Message::MoreMenu), false));
    }
    head.into()
}

fn detail_rows<'a>(app: &'a App, detail: &'a glide_ipc::keychain::Detail) -> Vec<Element<'a, Message>> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if matches!(detail.summary.kind, ItemKind::Login | ItemKind::Identity) {
        rows.extend(login_rows(app, detail));
    }
    if let Some(card) = &detail.card {
        rows.extend(card_rows(app, card));
    }
    for (index, field) in detail.fields.iter().enumerate() {
        let value = if field.hidden { ui::masked("••••••••") } else { field.value.clone() };
        let copy = ui::copy_button(&paint, t(Key::CopyField), Message::Copy(Copied::Field(index)));
        rows.push(ui::field_row(&paint, field.name.as_str(), ui::text(value, TextStyle::BODY), vec![copy]));
    }
    rows
}

fn login_rows<'a>(app: &'a App, detail: &'a glide_ipc::keychain::Detail) -> Vec<Element<'a, Message>> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let summary = &detail.summary;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    rows.push(ui::field_row(
        &paint,
        t(Key::Username),
        ui::text(summary.username.as_str(), TextStyle::BODY),
        vec![ui::copy_button(&paint, t(Key::CopyUsername), Message::Copy(Copied::Username))],
    ));
    if summary.has_password {
        let shown = match &app.revealed {
            Some(secret) => secret.expose().to_string(),
            None => ui::masked(&"•".repeat(detail.password_length as usize)),
        };
        let mut value = Column::new().spacing(6).push(ui::text(shown, ui::SECRET).wrapping(ui::Wrapping::None));
        if let Some(level) = strength(summary.strength) {
            value = value.push(ui::strength_line(
                &paint,
                level,
                summary_strength_text(app, summary, detail.password_length),
            ));
        }
        let (glyph, label) = if app.revealed.is_some() {
            (Icon::EyeOff, t(Key::HidePassword))
        } else {
            (Icon::Eye, t(Key::ShowPassword))
        };
        rows.push(ui::field_row(
            &paint,
            t(Key::Password),
            value,
            vec![
                ui::icon_button(&paint, glyph, label, Some(Message::Reveal), false),
                ui::copy_button(&paint, t(Key::CopyPassword), Message::Copy(Copied::Password)),
            ],
        ));
    }
    if let Some(code) = app.code.as_ref().filter(|_| summary.has_totp) {
        let urgent = code.seconds_left <= 5;
        rows.push(ui::field_row(
            &paint,
            t(Key::Code),
            ui::text(ui::grouped_code(&code.code), ui::CODE)
                .font(glide_sdk::glide_iced::font::TABULAR)
                .color(if urgent { paint.danger() } else { paint.acc_text() }),
            vec![
                ui::countdown_ring(&paint, code.seconds_left, code.period),
                ui::copy_button(&paint, t(Key::CopyCode), Message::Copy(Copied::Code)),
            ],
        ));
    }
    for passkey in &detail.passkeys {
        let created = crate::i18n::date(app.lang, passkey.created, app.now);
        rows.push(
            ListRow::new(paint, t(Key::Passkey))
                .strong()
                .subtitle(t(Key::PasskeyCreated).replace("{site}", &passkey.rp_id).replace("{date}", &created))
                .prefix(ui::glyph_tile(&paint, Icon::Passkey, 32.0, true))
                .suffix(ui::badge(&paint, t(Key::PasskeySynced), Severity::Accent))
                .into(),
        );
    }
    rows
}

fn card_rows<'a>(app: &'a App, card: &'a glide_ipc::keychain::Card) -> Vec<Element<'a, Message>> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    vec![
        ui::field_row(&paint, t(Key::CardHolder), ui::text(card.holder.as_str(), TextStyle::BODY), Vec::new()),
        ui::field_row(
            &paint,
            t(Key::CardNumber),
            ui::text(format!("•••• {}", card.last_digits), ui::SECRET),
            vec![ui::copy_button(&paint, t(Key::CopyCardNumber), Message::Copy(Copied::CardNumber))],
        ),
        ui::field_row(
            &paint,
            t(Key::CardCode),
            ui::text(ui::masked("•••"), ui::SECRET),
            vec![ui::copy_button(&paint, t(Key::CopyCardCode), Message::Copy(Copied::CardCode))],
        ),
        ui::field_row(&paint, t(Key::CardExpiry), ui::text(card.expiry.as_str(), TextStyle::BODY), Vec::new()),
    ]
}

fn detail_links<'a>(app: &'a App, detail: &'a glide_ipc::keychain::Detail) -> Element<'a, Message> {
    let paint = app.paint;
    let summary = &detail.summary;
    let t = |key: Key| key.text(app.lang);
    let mut links: Vec<Element<'a, Message>> = Vec::new();
    for site in &detail.sites {
        let kind = match site.matching {
            Matching::Domain => t(Key::Domain),
            Matching::Host => t(Key::MatchHost),
            Matching::StartsWith => t(Key::MatchStarts),
            Matching::Exact => t(Key::MatchExact),
            Matching::Regex => t(Key::MatchRegex),
            Matching::Never => t(Key::MatchNever),
        };
        links.push(
            ListRow::new(paint, site.uri.clone())
                .prefix(ui::icon(Icon::Globe, 18.0, paint.fg_3()))
                .suffix(
                    row![
                        ui::text(kind, TextStyle::CAP).color(paint.fg_3()),
                        ui::icon_button(
                            &paint,
                            Icon::External,
                            t(Key::OpenSite),
                            Some(Message::OpenLink(site.uri.clone())),
                            false
                        ),
                    ]
                    .spacing(SP2)
                    .align_y(Alignment::Center),
                )
                .into(),
        );
    }
    for link in &detail.apps {
        let name = if link.name.is_empty() { link.app_id.clone() } else { link.name.clone() };
        links.push(
            ListRow::new(paint, name)
                .beside(
                    ui::text(link.app_id.clone(), TextStyle::CAP)
                        .font(glide_sdk::glide_iced::font::TABULAR)
                        .color(paint.fg_3()),
                )
                .prefix(ui::icon(Icon::App, 18.0, paint.fg_3()))
                .suffix(ui::text(t(Key::AppKind), TextStyle::CAP).color(paint.fg_3()))
                .into(),
        );
    }
    if !summary.deleted {
        links.push(
            ListRow::new(paint, t(Key::Bind))
                .accent()
                .prefix(ui::icon(Icon::Plus, 18.0, paint.acc_text()))
                .on_press(Message::Edit)
                .into(),
        );
    }
    ui::section(&paint, t(Key::SitesApps), ui::list(&paint, links))
}
