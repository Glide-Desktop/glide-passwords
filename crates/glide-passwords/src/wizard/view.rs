use glide_ipc::keychain::{SyncState, TwoFactorMethod};
use glide_sdk::Paint;
use glide_sdk::theme::{SP1, SP2, SP3, SP4, SP5, TextStyle};
use glide_sdk::widget::{self as ui, CodeSize, ListRow, Tone};
use iced::widget::{Column, Row, Space, column, container, row, text_input};
use iced::{Alignment, Element, Fill};

use super::create::create_view;
use super::{ApiDraft, Event, Kind, Prompt, Server, Step, Wizard};
use crate::app::{App, Message};
use crate::i18n::Key;
use crate::icons::Icon;

fn dots<'a>(paint: &Paint, step: Step, total: usize) -> Element<'a, Message> {
    let current = step.number();
    let dots = (1..=total).map(|index| {
        let color = if index <= current { paint.acc_bg() } else { paint.fill_3() };
        let width = if index == current { 22.0 } else { 6.0 };
        container(Space::new().width(width).height(6))
            .style(move |_| glide_sdk::glide_iced::style::rounded(color, 4.0))
            .into()
    });
    Row::with_children(dots).spacing(6).into()
}

fn choice_card<'a>(
    paint: &Paint, glyph: Icon, title: &'a str, body: &'a str, selected: bool, message: Option<Message>,
) -> Element<'a, Message> {
    ui::option_card(paint, ui::glyph_tile(paint, glyph, 40.0, selected), title, body, selected, message)
}

pub fn labelled<'a>(paint: &Paint, label: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![ui::text(label, TextStyle { weight: 520, ..TextStyle::CAP }).color(paint.fg_2()), control.into()]
        .spacing(6)
        .into()
}

#[must_use]
pub fn view(app: &App) -> Option<Element<'_, Message>> {
    if let Some(form) = &app.create {
        return Some(create_view(app, form));
    }
    let wizard = app.wizard.as_ref()?;
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let head = row![
        ui::text(
            t(Key::StepOf)
                .replace("{n}", &wizard.step.number().to_string())
                .replace("{total}", &wizard.steps().to_string()),
            TextStyle::CAP
        )
        .color(paint.fg_3())
        .width(Fill),
        dots(&paint, wizard.step, wizard.steps()),
    ]
    .align_y(Alignment::Center);
    let body = match wizard.step {
        Step::Kind => kind_step(app, wizard),
        Step::Login => login_step(app, wizard),
        Step::TwoFactor => two_factor_step(app, wizard),
        Step::Sync => sync_step(app, wizard),
        Step::KeePass => keepass_step(app, wizard),
    };
    let content = column![head, body].spacing(SP5);
    Some(crate::view::dialog_frame(app, 560.0, content, Message::Wizard(Event::Close)))
}

pub(super) fn title<'a>(app: &App, key: Key, body: String) -> Element<'a, Message> {
    column![ui::text(key.text(app.lang), TextStyle::T2), ui::text(body, TextStyle::CALL).color(app.paint.fg_2())]
        .spacing(SP1)
        .into()
}

fn kind_step<'a>(app: &'a App, wizard: &'a Wizard) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut content = Column::new().spacing(SP5);
    {
        content = content.push(title(app, Key::AddVault, t(Key::AddVaultBody).to_string()));
        content = content.push(
            row![
                choice_card(
                    &paint,
                    Icon::Cloud,
                    t(Key::Bitwarden),
                    t(Key::BitwardenBody),
                    wizard.kind == Kind::Bitwarden,
                    Some(Message::Wizard(Event::Kind(Kind::Bitwarden)))
                ),
                choice_card(
                    &paint,
                    Icon::Drive,
                    t(Key::OnDeviceTitle),
                    t(Key::OnDeviceBody),
                    wizard.kind == Kind::Local,
                    Some(Message::Wizard(Event::Kind(Kind::Local)))
                ),
                choice_card(
                    &paint,
                    Icon::Note,
                    t(Key::KeePass),
                    t(Key::KeePassBody),
                    wizard.kind == Kind::KeePass,
                    Some(Message::Wizard(Event::Kind(Kind::KeePass)))
                ),
            ]
            .spacing(SP3),
        );
        content = content.push(
            row![
                Space::new().width(Fill),
                ui::secondary(&paint, t(Key::Cancel), Message::Wizard(Event::Close)),
                ui::primary(&paint, t(Key::Next), Message::Wizard(Event::Next)),
            ]
            .spacing(SP2),
        );
    }
    content
}

fn keepass_step<'a>(app: &'a App, wizard: &'a Wizard) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let path = wizard.file.as_deref().unwrap_or_else(|| std::path::Path::new(""));
    let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path.parent().map(|dir| dir.display().to_string()).unwrap_or_default();
    let file = ListRow::new(paint, file_name)
        .strong()
        .subtitle(folder)
        .prefix(ui::glyph_tile(&paint, Icon::Key, 32.0, true))
        .suffix(ui::sized_button(
            &paint,
            t(Key::OtherFile),
            Tone::Neutral,
            ui::Size::Small,
            Some(Message::Wizard(Event::Next)),
        ));
    let name = labelled(
        &paint,
        t(Key::VaultName),
        ui::field(
            &paint,
            text_input(t(Key::VaultName), &wizard.name).on_input(|value| Message::Wizard(Event::Name(value))),
        ),
    );
    let password = labelled(
        &paint,
        t(Key::MasterPassword),
        glide_sdk::anim::shake(
            wizard.shakes,
            ui::password_field(
                &paint,
                t(Key::MasterPassword),
                &wizard.password,
                wizard.shown,
                |value| Message::Wizard(Event::Password(value)),
                Message::Wizard(Event::TogglePassword),
            ),
        ),
    );
    let mut content = Column::new()
        .spacing(SP5)
        .push(title(app, Key::OpenKeePass, t(Key::OpenKeePassBody).to_string()))
        .push(ui::list(&paint, vec![file.into()]))
        .push(column![name, password].spacing(SP4));
    if let Some(error) = &wizard.error {
        content = content.push(ui::text(error.as_str(), TextStyle::CAP).color(paint.danger()));
    }
    let ready = !wizard.password.is_empty() && !wizard.busy;
    content.push(
        row![
            ui::secondary(&paint, t(Key::Back), Message::Wizard(Event::Back)),
            Space::new().width(Fill),
            ui::sized_button(
                &paint,
                t(Key::OpenAccept),
                Tone::Accent,
                ui::Size::Medium,
                ready.then_some(Message::Wizard(Event::OpenFile))
            ),
        ]
        .spacing(SP2),
    )
}

fn api_key_fields<'a>(app: &'a App, api: &'a ApiDraft) -> Element<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let id = labelled(
        &paint,
        "client_id",
        ui::field(
            &paint,
            text_input("user.xxxxxxxx-xxxx-…", &api.client_id)
                .on_input(|value| Message::Wizard(Event::ClientId(value)))
                .font(glide_sdk::glide_iced::font::TABULAR)
                .size(13),
        ),
    );
    let secret = labelled(
        &paint,
        "client_secret",
        ui::password_field(
            &paint,
            "client_secret",
            &api.client_secret,
            api.shown,
            |value| Message::Wizard(Event::ClientSecret(value)),
            Message::Wizard(Event::ToggleClientSecret),
        ),
    );
    column![row![id, secret].spacing(SP3), ui::text(t(Key::ApiKeyHint), TextStyle::CAP).color(paint.fg_3()),]
        .spacing(6)
        .into()
}

fn login_step<'a>(app: &'a App, wizard: &'a Wizard) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut content = Column::new().spacing(SP5);
    {
        content = content.push(title(app, Key::SignInBitwarden, t(Key::MasterNote).to_string()));
        let mut server = Column::new()
            .spacing(6)
            .push(ui::text(t(Key::Server), TextStyle { weight: 520, ..TextStyle::CAP }).color(paint.fg_2()));
        server = server.push(ui::segmented_fill(
            &paint,
            &[(Server::Us, "bitwarden.com"), (Server::Eu, "bitwarden.eu"), (Server::Own, t(Key::OwnServer))],
            wizard.server,
            |server| Message::Wizard(Event::Server(server)),
        ));
        if wizard.server == Server::Own {
            server = server.push(ui::field_with(
                &paint,
                Some(ui::icon(Icon::Server, 16.0, paint.fg_3())),
                text_input("https://vault.example.com", &wizard.url)
                    .on_input(|value| Message::Wizard(Event::Url(value)))
                    .font(glide_sdk::glide_iced::font::TABULAR)
                    .size(13),
                Vec::new(),
            ));
            server = server.push(ui::text(t(Key::ServerHint), TextStyle::CAP).color(paint.fg_3()));
        }
        content = content.push(server);
        content = content.push(labelled(
            &paint,
            t(Key::Email),
            ui::field(
                &paint,
                text_input("name@example.com", &wizard.email).on_input(|value| Message::Wizard(Event::Email(value))),
            ),
        ));
        content = content.push(labelled(
            &paint,
            t(Key::MasterPassword),
            ui::password_field(
                &paint,
                t(Key::MasterPassword),
                &wizard.password,
                wizard.shown,
                |value| Message::Wizard(Event::Password(value)),
                Message::Wizard(Event::TogglePassword),
            ),
        ));
        if let Some(api) = wizard.api.as_ref() {
            content = content.push(api_key_fields(app, api));
        }
        content = content.push(ui::link(
            &paint,
            t(if wizard.api.is_some() { Key::WithoutApiKey } else { Key::WithApiKey }),
            Some(Message::Wizard(Event::ApiKey(wizard.api.is_none()))),
        ));
        if let Some(error) = &wizard.error {
            content = content.push(ui::text(error.as_str(), TextStyle::CAP).color(paint.danger()));
        }
        let action: Element<'_, Message> = if wizard.busy {
            ui::busy_label(&paint, t(Key::SignIn))
        } else {
            ui::button(
                &paint,
                t(Key::SignIn),
                Tone::Accent,
                wizard.can_sign_in().then_some(Message::Wizard(Event::SignIn)),
            )
        };
        content = content.push(
            row![ui::ghost(&paint, t(Key::Back), Message::Wizard(Event::Back)), Space::new().width(Fill), action]
                .spacing(SP2)
                .align_y(Alignment::Center),
        );
    }
    content
}

fn two_factor_step<'a>(app: &'a App, wizard: &'a Wizard) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut content = Column::new().spacing(SP5);
    {
        let (heading, body) = if wizard.prompt == Prompt::Device {
            (Key::ConfirmDevice, Key::DeviceCodeBody)
        } else if wizard.method == Some(TwoFactorMethod::Email) {
            (Key::ConfirmSignIn, Key::EmailCodeBody)
        } else {
            (Key::ConfirmSignIn, Key::ConfirmBody)
        };
        content = content.push(title(app, heading, t(body).replace("{email}", wizard.email.trim())));
        content = content.push(
            container(
                ui::code_input(&paint, &wizard.code, 6, |value| Message::Wizard(Event::Code(value)))
                    .size(CodeSize::Large)
                    .invalid(wizard.error.is_some())
                    .shake(wizard.shakes)
                    .on_submit(Message::Wizard(Event::SignIn)),
            )
            .center_x(Fill),
        );
        if wizard.prompt == Prompt::TwoStep {
            content = content.push(
                row![
                    ui::text(t(Key::Remember), TextStyle::CALL).width(Fill),
                    ui::switch(&paint, wizard.remember, Some(|on| Message::Wizard(Event::Remember(on)))),
                ]
                .align_y(Alignment::Center),
            );
        }
        if wizard.methods.len() > 1 {
            content = content.push(ui::link(&paint, t(Key::OtherMethod), Some(Message::Wizard(Event::OtherMethod))));
        }
        if let Some(error) = &wizard.error {
            content = content.push(ui::text(error.as_str(), TextStyle::CAP).color(paint.danger()));
        }
        content = content.push(
            row![
                ui::ghost(&paint, t(Key::Back), Message::Wizard(Event::Back)),
                Space::new().width(Fill),
                ui::button(
                    &paint,
                    t(Key::Confirm),
                    Tone::Accent,
                    (wizard.code.len() == 6 && !wizard.busy).then_some(Message::Wizard(Event::SignIn))
                ),
            ]
            .spacing(SP2),
        );
    }
    content
}

fn sync_step<'a>(app: &'a App, wizard: &'a Wizard) -> Column<'a, Message> {
    let paint = app.paint;
    let t = |key: Key| key.text(app.lang);
    let mut content = Column::new().spacing(SP5);
    {
        let vault = wizard.vault.as_ref().and_then(|id| app.data.vaults.iter().find(|vault| &vault.id == id));
        let done = vault.is_some_and(|vault| matches!(vault.sync, SyncState::Synced { .. }));
        let count = vault.map_or(0, |vault| vault.count);
        content = content.push(title(app, Key::Loading, t(Key::LoadingBody).to_string()));
        content = content.push(ui::progress(&paint, if done { Some(1.0) } else { None }));
        let stages = [vault.is_some(), done, done, done];
        let first_open = stages.iter().position(|ok| !ok);
        let lead = |index: usize| -> Element<'_, Message> {
            if stages[index] {
                ui::icon(Icon::Check, 16.0, paint.ok())
            } else if first_open == Some(index) {
                ui::sized_spinner(&paint, 16.0)
            } else {
                container(ui::dot(paint.fg_4(), 8.0)).center(16).into()
            }
        };
        let waiting = |index: usize| !stages[index] && first_open != Some(index);
        content = content.push(ui::list(
            &paint,
            vec![
                ListRow::new(paint, t(Key::KeysDone)).prefix(lead(0)).into(),
                ListRow::new(paint, t(Key::ItemsLoaded))
                    .prefix(lead(1))
                    .dimmed(waiting(1))
                    .suffix(ui::text(count.to_string(), TextStyle::NUM).color(paint.fg_2()))
                    .into(),
                ListRow::new(paint, t(Key::FoldersLoaded)).prefix(lead(2)).dimmed(waiting(2)).into(),
                ListRow::new(paint, t(Key::SendsLoaded)).prefix(lead(3)).dimmed(waiting(3)).into(),
            ],
        ));
        content = content.push(labelled(
            &paint,
            t(Key::NameInApp),
            ui::field(
                &paint,
                text_input("Bitwarden", &wizard.name).on_input(|value| Message::Wizard(Event::Name(value))),
            ),
        ));
        content = content.push(row![
            Space::new().width(Fill),
            ui::button(&paint, t(Key::Done), Tone::Accent, done.then_some(Message::Wizard(Event::Finish)))
        ]);
    }
    content
}
