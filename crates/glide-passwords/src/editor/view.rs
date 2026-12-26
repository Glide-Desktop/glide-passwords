use glide_ipc::keychain::{ItemKind, Matching};
use glide_sdk::Paint;
use glide_sdk::theme::{SP2, SP3, SP4, SP5, SP6, TextStyle};
use glide_sdk::widget::{self as ui, Size, Tone};
use iced::widget::{Column, Row, Space, column, container, row, text_input};
use iced::{Alignment, Element, Fill, Length, Padding};

use super::{Editor, Event};
use crate::app::{App, Message};
use crate::i18n::Key;
use crate::icons::Icon;
use crate::view::{Labeled, labeled};

fn labelled<'a>(label: &'a str, control: impl Into<Element<'a, Message>>, paint: &Paint) -> Element<'a, Message> {
    column![text_label(paint, label), control.into()].spacing(6).width(Fill).into()
}

pub(super) fn totp_shown(editor: &Editor) -> &str {
    &editor.totp
}

pub(super) fn totp_typed(value: String) -> Message {
    Message::Editor(Event::Totp(value))
}

fn text_label<'a>(paint: &Paint, label: &'a str) -> Element<'a, Message> {
    ui::text(label, TextStyle { weight: 520, ..TextStyle::CAP }).color(paint.fg_2()).into()
}

fn input<'a>(
    paint: &Paint, placeholder: &'a str, value: &'a str, on_input: impl Fn(String) -> Event + 'a,
) -> Element<'a, Message> {
    ui::field(paint, text_input(placeholder, value).on_input(move |value| Message::Editor(on_input(value))))
}

fn secret_input<'a>(
    paint: &Paint, placeholder: &'a str, value: &'a str, shown: bool, on_input: impl Fn(String) -> Event + 'a,
) -> Element<'a, Message> {
    ui::secret_input(
        paint,
        text_input(placeholder, value).on_input(move |value| Message::Editor(on_input(value))),
        shown,
        Message::Editor(Event::TogglePassword),
        ui::Validity::Neutral,
    )
}

fn remove_button<'a>(app: &App, event: Event) -> Element<'a, Message> {
    ui::icon_button(&app.paint, Icon::Close, Key::Remove.text(app.lang), Some(Message::Editor(event)), false)
}

fn plain_button<'a>(paint: &Paint, glyph: Icon, label: &'a str, message: Message) -> Element<'a, Message> {
    ui::glyph_button(paint, glyph, label, Tone::Neutral, Size::Small, Some(message))
}

pub fn view(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let Some(editor) = app.editor.as_ref() else {
        return Space::new().into();
    };
    let t = |key: Key| key.text(app.lang);
    let title = if editor.item.is_some() { t(Key::EditTitle) } else { t(Key::NewTitle) };
    let head = row![
        ui::text(title, TextStyle::T3).width(Fill),
        ui::text(t(Key::EditHint), TextStyle::CAP).color(paint.fg_3()),
    ]
    .align_y(Alignment::Center);
    let mut form = Column::new().spacing(SP4).push(name_row(app, editor)).push(
        row![
            labelled(t(Key::Vault), vault_pick(app, editor), &paint),
            labelled(t(Key::Folder), folder_pick(app, editor), &paint)
        ]
        .spacing(SP4),
    );

    form = match editor.kind {
        ItemKind::Login | ItemKind::Identity => login_rows(app, editor, form),
        ItemKind::Card => card_rows(app, editor, form),
        ItemKind::Note => form,
    };
    for (index, field) in editor.fields.iter().enumerate() {
        form = form.push(field_row(app, editor, index, field));
    }
    let notes = ui::text_area(&paint, &editor.notes)
        .placeholder(t(Key::NotesPlaceholder))
        .on_action(|action| Message::Editor(Event::Notes(action)))
        .size(TextStyle::BODY.size_px)
        .height(if editor.kind == ItemKind::Note { 260.0 } else { 84.0 })
        .padding(Padding::from([SP2, SP3]));
    form = form.push(labelled(t(Key::NotesPlaceholder), ui::resting_caret(notes), &paint));

    let body = ui::scrollable(&paint, container(form).padding(Padding::from([SP5, SP6])).width(Fill)).height(Fill);
    column![bar(app, head), ui::separator(&paint), body, ui::separator(&paint), bar(app, actions(app, editor))]
        .height(Fill)
        .into()
}

fn bar<'a>(app: &App, content: Row<'a, Message>) -> Element<'a, Message> {
    let paint = app.paint;
    container(content)
        .padding(Padding::from([0.0, SP6]))
        .height(64)
        .center_y(64)
        .width(Fill)
        .style(move |_| glide_sdk::glide_iced::style::rounded(paint.bar_bg(), 0.0))
        .into()
}

fn name_row<'a>(app: &'a App, editor: &'a Editor) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let name_field = ui::validated_field(
        &paint,
        text_input(t(Key::Name), &editor.name).on_input(|value| Message::Editor(Event::Name(value))).size(16),
        if editor.invalid { ui::Validity::Invalid } else { ui::Validity::Neutral },
    );
    row![
        ui::mark_tile(&paint, if editor.name.is_empty() { "?" } else { &editor.name }, 56.0, true),
        labelled(t(Key::Name), name_field, &paint),
    ]
    .spacing(SP4)
    .align_y(Alignment::End)
    .into()
}

fn vault_pick<'a>(app: &'a App, editor: &'a Editor) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let vaults: Vec<Labeled<String>> = app
        .data
        .vaults
        .iter()
        .filter(|vault| vault.unlocked)
        .map(|vault| labeled(vault.id.clone(), vault.name.clone()))
        .collect();
    let chosen = vaults.iter().find(|vault| vault.0 == editor.vault).cloned();
    ui::dropdown_with(
        &paint,
        Some(crate::view::vault_dot(app, &editor.vault)),
        TextStyle::CALL,
        vaults,
        chosen,
        t(Key::Vault),
        |picked| Message::Editor(Event::Vault(picked.0)),
    )
}

fn folder_pick<'a>(app: &'a App, editor: &'a Editor) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut folders: Vec<Labeled<String>> = vec![labeled(String::new(), t(Key::NoFolder).to_string())];
    for folder in app.data.folders.iter().filter(|folder| folder.vault == editor.vault) {
        if !folders.iter().any(|known| known.0 == folder.name) {
            folders.push(labeled(folder.name.clone(), folder.name.clone()));
        }
    }
    if !editor.folder.is_empty() && !folders.iter().any(|known| known.0 == editor.folder) {
        folders.push(labeled(editor.folder.clone(), editor.folder.clone()));
    }
    let folder_chosen = folders.iter().find(|folder| folder.0 == editor.folder).cloned();
    ui::dropdown_with(
        &paint,
        Some(ui::icon(Icon::Folder, 14.0, paint.fg_3())),
        TextStyle::CALL,
        folders,
        folder_chosen,
        t(Key::Folder),
        |picked| Message::Editor(Event::Folder(picked.0)),
    )
}

fn login_rows<'a>(app: &'a App, editor: &'a Editor, form: Column<'a, Message>) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let user = labelled(t(Key::Username), input(&paint, t(Key::Username), &editor.username, Event::Username), &paint);
    let totp = labelled(
        t(Key::TotpKey),
        ui::secret_input_with(
            &paint,
            text_input("JBSW Y3DP EHPK 3PXP", totp_shown(editor)).on_input(totp_typed).size(13),
            editor.shown,
            Message::Editor(Event::TogglePassword),
            ui::Validity::Neutral,
            vec![ui::icon_button(&paint, Icon::Qr, t(Key::ScanQr), Some(Message::Editor(Event::ScanQr)), false)],
        ),
        &paint,
    );
    form.push(row![user, totp].spacing(SP4)).push(password_block(app, editor)).push(links_block(app, editor))
}

fn card_rows<'a>(app: &'a App, editor: &'a Editor, form: Column<'a, Message>) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    form.push(
        row![
            labelled(t(Key::CardHolder), input(&paint, t(Key::CardHolder), &editor.holder, Event::Holder), &paint),
            labelled(t(Key::CardBrand), input(&paint, "Visa", &editor.brand, Event::Brand), &paint),
        ]
        .spacing(SP4),
    )
    .push(
        row![
            labelled(
                t(Key::CardNumber),
                secret_input(&paint, "•••• •••• •••• ••••", &editor.number, editor.shown, Event::Number),
                &paint
            ),
            labelled(t(Key::CardExpiry), input(&paint, "MM/YY", &editor.expiry, Event::Expiry), &paint),
            labelled(t(Key::CardCode), secret_input(&paint, "•••", &editor.code, editor.shown, Event::Code), &paint),
        ]
        .spacing(SP4),
    )
}

fn field_row<'a>(
    app: &'a App, editor: &'a Editor, index: usize, field: &'a (String, String, bool),
) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let (name, value, hidden) = field;
    let value_input = if *hidden {
        secret_input(&paint, t(Key::FieldValue), value, editor.shown, move |value| Event::FieldValue(index, value))
    } else {
        input(&paint, t(Key::FieldValue), value, move |value| Event::FieldValue(index, value))
    };
    row![
        container(input(&paint, t(Key::FieldName), name, move |value| Event::FieldName(index, value))).width(200),
        container(value_input).width(Fill),
        remove_button(app, Event::RemoveField(index)),
    ]
    .spacing(SP2)
    .align_y(Alignment::Center)
    .into()
}

fn actions<'a>(app: &'a App, editor: &Editor) -> Row<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut footer = row![].spacing(SP2).align_y(Alignment::Center);
    if editor.item.is_some() {
        footer = footer.push(ui::glyph_button(
            &paint,
            Icon::Trash,
            t(Key::ToTrash),
            Tone::Danger,
            Size::Small,
            Some(Message::Trash),
        ));
    }
    footer
        .push(Space::new().width(Fill))
        .push(ui::secondary(&paint, t(Key::Cancel), Message::Editor(Event::Cancel)))
        .push(ui::button(&paint, t(Key::Save), Tone::Accent, (!editor.saving).then_some(Message::Editor(Event::Save))))
}

fn password_block<'a>(app: &'a App, editor: &'a Editor) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let generate = ui::glyph_button(
        &paint,
        Icon::Wand,
        t(Key::Generate),
        Tone::Tonal,
        Size::Small,
        Some(Message::Editor(Event::Generate)),
    );
    let input = text_input(t(Key::Password), &editor.password)
        .size(14.0)
        .on_input(|value| Message::Editor(Event::Password(value)));
    let field = ui::secret_input_with(
        &paint,
        input,
        editor.shown,
        Message::Editor(Event::TogglePassword),
        ui::Validity::Neutral,
        vec![generate],
    );
    let bits = glide_ipc::keychain::strength(&editor.password);
    let mut column = Column::new().spacing(6).push(text_label(&paint, t(Key::Password))).push(field);
    if let Some(strength) = crate::view::strength(bits) {
        let mut line =
            row![ui::strength_line(&paint, strength, crate::view::strength_text(app, strength, &editor.password))]
                .spacing(SP2)
                .align_y(Alignment::Center);
        if editor.item.is_some() && editor.password != editor.original_password && !editor.original_password.is_empty()
        {
            line = line
                .push(Space::new().width(Fill))
                .push(ui::text(t(Key::GoesToHistory), TextStyle::CAP).color(paint.fg_3()));
        }
        column = column.push(line);
    }
    if app.generator.is_some() {
        column = column.push(crate::generator::view(app));
    }
    column.into()
}

fn links_block<'a>(app: &'a App, editor: &'a Editor) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let matchings: Vec<Labeled<Matching>> = [
        (Matching::Domain, Key::Domain),
        (Matching::Host, Key::MatchHost),
        (Matching::StartsWith, Key::MatchStarts),
        (Matching::Exact, Key::MatchExact),
        (Matching::Regex, Key::MatchRegex),
        (Matching::Never, Key::MatchNever),
    ]
    .into_iter()
    .map(|(value, key)| labeled(value, t(key).to_string()))
    .collect();
    let mut column = Column::new().spacing(SP2).push(text_label(&paint, t(Key::SitesApps)));
    for (index, site) in editor.sites.iter().enumerate() {
        let chosen = matchings.iter().find(|choice| choice.0 == site.matching).cloned();
        column = column.push(
            row![
                ui::field_with(
                    &paint,
                    Some(ui::icon(Icon::Globe, 16.0, paint.fg_3())),
                    text_input("example.com", &site.uri)
                        .on_input(move |value| Message::Editor(Event::SiteUri(index, value))),
                    Vec::new(),
                ),
                container(ui::dropdown(&paint, matchings.clone(), chosen, t(Key::Domain), move |picked| {
                    Message::Editor(Event::SiteMatch(index, picked.0))
                }))
                .width(150),
                remove_button(app, Event::RemoveSite(index)),
            ]
            .spacing(SP2)
            .align_y(Alignment::Center),
        );
    }
    for (index, link) in editor.apps.iter().enumerate() {
        column = column.push(
            row![
                ui::field_with(
                    &paint,
                    Some(ui::icon(Icon::App, 16.0, paint.fg_3())),
                    text_input(t(Key::AppTitle), &link.name)
                        .on_input(move |value| Message::Editor(Event::AppName(index, value))),
                    vec![
                        container(
                            text_input("org.example.App", &link.app_id)
                                .on_input(move |value| Message::Editor(Event::AppId(index, value)))
                                .font(glide_sdk::glide_iced::font::TABULAR)
                                .align_x(iced::alignment::Horizontal::Right)
                                .size(12)
                                .style(move |_, status| ui::input_style(&paint, status)),
                        )
                        .width(Fill)
                        .into(),
                    ],
                ),
                container(ui::text(t(Key::AppKind), TextStyle::CALL).color(paint.fg_3()))
                    .width(150)
                    .height(glide_sdk::theme::component::CONTROL)
                    .center_y(glide_sdk::theme::component::CONTROL)
                    .padding(Padding::from([0.0, SP3]))
                    .style(move |_| glide_sdk::glide_iced::style::rounded(paint.fill_1(), glide_sdk::theme::R2)),
                remove_button(app, Event::RemoveApp(index)),
            ]
            .spacing(SP2)
            .align_y(Alignment::Center),
        );
    }
    column = column.push(
        row![
            plain_button(&paint, Icon::Plus, t(Key::Site), Message::Editor(Event::AddSite)),
            plain_button(&paint, Icon::Plus, t(Key::AddApp), Message::Editor(Event::AddApp)),
            plain_button(&paint, Icon::Plus, t(Key::AddField), Message::Editor(Event::AddField)),
        ]
        .spacing(SP2),
    );
    column.width(Length::Fill).into()
}
