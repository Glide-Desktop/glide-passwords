mod detail;
mod list;
mod sidebar;

use std::fmt;

use glide_ipc::keychain::ItemKind;
use glide_sdk::theme::{R3, SP2, SP5, TextStyle};
use glide_sdk::widget::{self as ui, Size, Strength, Tone};
use glide_sdk::window::{Header, header};
use glide_sdk::{Item, Lang, Menu};
use iced::widget::{column, container, row, stack};
use iced::{Alignment, Element, Fill, Length};

use crate::app::{App, Copied, Message};
use crate::i18n::{Key, plural};
use crate::icons::Icon;
use crate::model::{self, Section};
use detail::detail;
use list::list_column;
use sidebar::sidebar;

pub use list::LIST;
pub use sidebar::{SIDEBAR, vault_dot};

pub const HEADER: f32 = 48.0;
pub const SEARCH_ID: &str = "glide-passwords-search";

#[derive(Debug, Clone)]
pub struct Labeled<T>(pub T, pub String);

impl<T> fmt::Display for Labeled<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

impl<T: PartialEq> PartialEq for Labeled<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

#[must_use]
pub fn labeled<T>(value: T, label: String) -> Labeled<T> {
    Labeled(value, label)
}

#[must_use]
pub const fn strength(level: u8) -> Option<Strength> {
    match level {
        0 => None,
        1 => Some(Strength::Weak),
        2 => Some(Strength::Fair),
        3 => Some(Strength::Strong),
        _ => Some(Strength::VeryStrong),
    }
}

#[must_use]
pub fn strength_name(lang: Lang, strength: Strength) -> &'static str {
    match strength {
        Strength::Weak => Key::Weak,
        Strength::Fair => Key::Fair,
        Strength::Strong => Key::Strong,
        Strength::VeryStrong => Key::VeryStrong,
    }
    .text(lang)
}

#[must_use]
pub fn strength_text(app: &App, strength: Strength, password: &str) -> String {
    format!(
        "{} · {}",
        strength_name(app.lang, strength),
        plural(app.lang, password.chars().count() as u64, [Key::CharsOne, Key::CharsFew, Key::CharsMany])
    )
}

fn title_bar(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let controls = app.window.controls_paint(&paint);
    let count = model::count(&app.data.items, None, Section::All);
    let total = plural(app.lang, count as u64, [Key::ItemsOne, Key::ItemsFew, Key::ItemsMany]);
    let center = container(
        row![
            ui::text(app.t(Key::AppName), TextStyle::WIN_TITLE).color(if app.window.focused {
                paint.fg_1()
            } else {
                paint.fg_3()
            }),
            ui::text(format!("· {total}"), TextStyle::CAP).color(paint.fg_3()),
        ]
        .spacing(SP2)
        .align_y(Alignment::Center),
    )
    .center_x(Fill);
    let unlocked = app.data.vaults.iter().any(|vault| vault.unlocked);
    let bar = Header::new(String::new())
        .center(center)
        .labels(app.t(Key::Maximize), app.t(Key::CloseWindow))
        .height(HEADER)
        .trailing(ui::icon_button(&controls, Icon::Sync, app.t(Key::Sync), unlocked.then_some(Message::Sync), false))
        .trailing(ui::icon_button(
            &controls,
            Icon::Lock,
            app.t(Key::LockAll),
            unlocked.then_some(Message::LockAll),
            false,
        ))
        .trailing(ui::glyph_button(
            &controls,
            Icon::Plus,
            app.t(Key::New),
            Tone::Accent,
            Size::Small,
            unlocked.then_some(Message::New(ItemKind::Login)),
        ));
    header(&paint, &app.window, bar, Message::Window, Message::Quit, 0.0)
}

fn locked(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let action = column![
        ui::primary(&paint, app.t(Key::Unlock), Message::RequestUnlock),
        ui::text(app.t(Key::PromptAbove), TextStyle::CAP).color(paint.fg_3()),
    ]
    .spacing(SP2)
    .align_x(Alignment::Center);
    container(ui::empty_state(&paint, Icon::Lock, app.t(Key::LockedTitle), app.t(Key::LockedBody), Some(action.into())))
        .center(Fill)
        .into()
}

fn first_run(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let actions = row![
        ui::button(&paint, app.t(Key::ConnectAccount), Tone::Outline, Some(Message::OpenWizard)),
        ui::primary(&paint, app.t(Key::CreateVault), Message::CreateVault(crate::wizard::CreateEvent::Open)),
    ]
    .spacing(SP2);
    container(ui::empty_state(
        &paint,
        Icon::Key,
        app.t(Key::NoVaultTitle),
        app.t(Key::NoVaultBody),
        Some(actions.into()),
    ))
    .center(Fill)
    .into()
}

fn content(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    if !app.loaded {
        return container(ui::spinner(&paint, true)).center(Fill).into();
    }
    if let Some(failure) = &app.failure {
        let body = if crate::app::daemon_absent(failure) { app.t(Key::DaemonMissingBody) } else { failure.as_str() };
        let retry = ui::sized_button(&paint, app.t(Key::TryAgain), Tone::Neutral, Size::Small, Some(Message::Reload));
        return container(ui::empty_state(&paint, Icon::Warning, app.t(Key::DaemonMissing), body, Some(retry)))
            .center(Fill)
            .into();
    }
    if !app.any_vault() {
        return first_run(app);
    }
    if app.all_locked() {
        return locked(app);
    }
    let main: Element<'_, Message> = match app.section {
        Section::Sends => crate::sends::view(app),
        Section::Check => crate::security::view(app),
        _ => {
            let right: Element<'_, Message> = if app.editor.is_some() { crate::editor::view(app) } else { detail(app) };
            let right = ui::swapped((&app.selected, app.editor.is_some()), Some(paint.win_bg()), right);
            row![
                list_column(app),
                ui::vertical_separator(&paint),
                ui::pane(paint.win_bg(), 0.0, container(right).width(Fill).height(Fill)),
            ]
            .into()
        }
    };
    let main = ui::swapped(app.section, None, main);
    row![sidebar(app), ui::vertical_separator(&paint), container(main).width(Fill).height(Fill)].into()
}

#[must_use]
pub fn view(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let corner = app.window.corner();
    let state = (app.loaded, app.failure.is_some(), app.any_vault(), app.all_locked());
    let shown = ui::swapped(state, Some(paint.win_bg()), content(app));
    let body = column![title_bar(app), ui::separator(&paint), container(shown).width(Fill).height(Fill)];
    let framed = ui::pane(paint.win_bg(), iced::border::Radius::new(corner), body);
    let mut layers: Vec<Element<'_, Message>> = vec![framed.into()];
    if !app.window.edge_to_edge() {
        layers.push(glide_sdk::window::resize_handles(Message::Window));
    }
    if app.conflict_open
        && let Some(sheet) = crate::conflict::view(app)
    {
        layers.push(sheet);
    }
    if app.settings {
        layers.push(crate::settings::view(app));
    }
    if let Some(sheet) = crate::wizard::view(app) {
        layers.push(sheet);
    }
    if let Some(sheet) = crate::transfer::view(app) {
        layers.push(sheet);
    }
    stack(layers).into()
}

#[must_use]
pub fn menus(app: &App) -> Vec<Menu<Message>> {
    let t = |key: Key| key.text(app.lang);
    let unlocked = app.data.vaults.iter().any(|vault| vault.unlocked);
    let selected = app.selected.is_some() && app.editor.is_none();
    vec![
        Menu::new(
            t(Key::File),
            vec![
                Item::action(t(Key::NewLogin), Message::New(ItemKind::Login)).shortcut("Ctrl+N").enabled(unlocked),
                Item::action(t(Key::NewNote), Message::New(ItemKind::Note)).enabled(unlocked),
                Item::action(t(Key::NewCard), Message::New(ItemKind::Card)).enabled(unlocked),
                Item::separator(),
                Item::action(t(Key::AddVaultEllipsis), Message::OpenWizard),
                Item::action(t(Key::Sync), Message::Sync).enabled(unlocked),
                Item::action(t(Key::LockAll), Message::LockAll).shortcut("Ctrl+L").enabled(unlocked),
                Item::separator(),
                Item::action(t(Key::Settings), Message::OpenSettings).shortcut("Ctrl+,"),
                Item::action(t(Key::Quit), Message::Quit).shortcut("Ctrl+Q"),
            ],
        ),
        Menu::new(
            t(Key::Edit),
            vec![
                Item::action(t(Key::CopyUsername), Message::Copy(Copied::Username))
                    .shortcut("Ctrl+B")
                    .enabled(selected),
                Item::action(t(Key::CopyPassword), Message::Copy(Copied::Password))
                    .shortcut("Ctrl+Shift+C")
                    .enabled(selected),
                Item::separator(),
                Item::action(t(Key::EditItem), Message::Edit).shortcut("Ctrl+E").enabled(selected),
                Item::action(t(Key::ToTrash), Message::Trash).enabled(selected),
            ],
        ),
        Menu::new(
            t(Key::View),
            vec![
                Item::action(t(Key::SortRecent), Message::ToggleSort).checked(!app.prefs.sort_by_name),
                Item::action(t(Key::SortName), Message::ToggleSort).checked(app.prefs.sort_by_name),
                Item::separator(),
                Item::action(t(Key::Check), Message::Section(Section::Check)),
                Item::action(t(Key::Sent), Message::Section(Section::Sends)),
                Item::action(t(Key::Trash), Message::Section(Section::Trash)),
                Item::separator(),
                Item::action(t(Key::Shortcuts), Message::ShowShortcuts),
            ],
        ),
    ]
}

pub fn dialog_frame<'a>(
    app: &App, width: f32, content: impl Into<Element<'a, Message>>, dismiss: Message,
) -> Element<'a, Message> {
    let paint = app.paint;
    let card = container(content)
        .padding(SP5)
        .width(Length::Fixed(width))
        .style(move |_| glide_sdk::glide_iced::style::popover(&paint));
    glide_sdk::overlay::modal(&paint, app.modal_progress(), card, Some(dismiss), app.window.corner())
}

pub const DIALOG_RADIUS: f32 = R3;
