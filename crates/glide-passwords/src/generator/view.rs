use glide_sdk::Lang;
use glide_sdk::theme::{SP1, SP2, SP3, TextStyle};
use glide_sdk::widget::{self as ui, Size as ButtonSize, SwitchSize, Tone};
use iced::widget::{Column, Space, column, container, row};
use iced::{Alignment, Element, Fill, Padding};

use super::{Event, Mode, Recipe, Toggle};
use crate::app::{App, Message};
use crate::i18n::{Key, plural};
use crate::icons::Icon;

fn history_rows(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let rows = app.generated.iter().enumerate().map(|(index, past)| -> Element<'_, Message> {
        iced::widget::button(
            container(ui::password_text(&paint, past.as_str(), ui::SECRET))
                .padding(Padding::from([SP1, SP2]))
                .width(Fill),
        )
        .on_press(Message::Generator(Event::Pick(index)))
        .padding(0)
        .width(Fill)
        .style(move |_, status| {
            glide_sdk::glide_iced::style::flat(
                paint.layered(iced::Color::TRANSPARENT, status),
                paint.fg_1(),
                glide_sdk::theme::R2,
            )
        })
        .into()
    });
    Column::with_children(rows).spacing(2).into()
}

#[must_use]
pub fn amount_text(lang: Lang, mode: Mode, amount: u32) -> String {
    let forms = match mode {
        Mode::Password => [Key::CharsOne, Key::CharsFew, Key::CharsMany],
        Mode::Phrase => [Key::WordsOne, Key::WordsFew, Key::WordsMany],
        Mode::Pin => [Key::DigitsOne, Key::DigitsFew, Key::DigitsMany],
    };
    plural(lang, u64::from(amount), forms)
}

#[must_use]
pub fn view(app: &App) -> Element<'_, Message> {
    let paint = app.paint;
    let Some(state) = app.generator.as_ref() else {
        return Space::new().into();
    };
    let t = |key: Key| key.text(app.lang);
    let recipe = &state.recipe;
    let value = container(
        row![
            container(ui::password_text(
                &paint,
                &state.value,
                glide_sdk::theme::TextStyle { size_px: 17.0, line_height_px: 24.0, ..ui::SECRET }
            ))
            .width(Fill),
            ui::icon_button(&paint, Icon::Sync, t(Key::Another), Some(Message::Generator(Event::Again)), false),
            ui::icon_button(&paint, Icon::Copy, t(Key::Copy), Some(Message::Generator(Event::Copy)), false),
        ]
        .spacing(SP1)
        .align_y(Alignment::Start),
    )
    .padding(SP3)
    .width(Fill)
    .style(move |_| glide_sdk::glide_iced::style::rounded(paint.fill_1(), glide_sdk::theme::R2));
    let strength = recipe.strength();
    let label = format!(
        "{} · {}",
        crate::view::strength_name(app.lang, strength),
        amount_text(app.lang, recipe.mode, recipe.amount())
    );
    let modes = ui::segmented_fill(
        &paint,
        &[(Mode::Password, t(Key::ModePassword)), (Mode::Phrase, t(Key::ModePhrase)), (Mode::Pin, t(Key::ModePin))],
        recipe.mode,
        |mode| Message::Generator(Event::Mode(mode)),
    );
    let (low, high) = recipe.range();
    let amount_label = match recipe.mode {
        Mode::Password => t(Key::Length),
        Mode::Phrase => t(Key::WordCount),
        Mode::Pin => t(Key::DigitCount),
    };
    let amount = column![
        row![
            ui::text(amount_label, TextStyle::CALL).width(Fill),
            ui::text(recipe.amount().to_string(), TextStyle::NUM)
        ],
        ui::stepped_slider(
            &paint,
            low as f32..=high as f32,
            recipe.amount() as f32,
            1.0,
            Some(|value| Message::Generator(Event::Amount(value))),
            None,
        ),
    ]
    .spacing(6)
    .padding(Padding::from([0.0, SP1]));
    let switches = switches(app, recipe);
    let history = ui::glyph_button(
        &paint,
        Icon::History,
        t(Key::HistoryButton),
        if state.history { Tone::Tonal } else { Tone::Ghost },
        ButtonSize::Small,
        (!app.generated.is_empty() || state.history).then_some(Message::Generator(Event::History)),
    );
    let footer = row![
        history,
        Space::new().width(Fill),
        ui::sized_button(
            &paint,
            t(Key::Cancel),
            Tone::Neutral,
            ButtonSize::Small,
            Some(Message::Generator(Event::Close))
        ),
        ui::sized_button(&paint, t(Key::Use), Tone::Accent, ButtonSize::Small, Some(Message::Generator(Event::Use))),
    ]
    .spacing(SP2)
    .align_y(Alignment::Center);
    let mut content = Column::new()
        .spacing(SP3)
        .push(value)
        .push(container(ui::strength_line(&paint, strength, label)).padding(Padding::from([0.0, SP1])));
    if state.history {
        content = content.push(history_rows(app));
    } else {
        content = content.push(modes).push(amount).push(Column::with_children(switches));
    }
    let content = content.push(ui::separator(&paint)).push(footer);
    container(ui::popover(&paint, container(content).padding(SP2).width(Fill))).width(POPOVER).into()
}

fn switches<'a>(app: &'a App, recipe: &Recipe) -> Vec<Element<'a, Message>> {
    let paint = app.paint;
    let switch = |label: Key, sample: &'static str, on: bool, which: Toggle| -> Element<'a, Message> {
        row![
            ui::text(label.text(app.lang), TextStyle::CALL).width(Fill),
            ui::text(sample, glide_sdk::theme::TextStyle { size_px: 12.0, line_height_px: 16.0, ..ui::SECRET })
                .color(paint.fg_3()),
            ui::sized_switch(&paint, on, SwitchSize::Bar, Some(move |on| Message::Generator(Event::Toggle(which, on)))),
        ]
        .spacing(SP3)
        .align_y(Alignment::Center)
        .height(36)
        .padding(Padding::from([0.0, SP1]))
        .into()
    };
    match recipe.mode {
        Mode::Password => vec![
            switch(Key::Upper, "A–Z", recipe.upper, Toggle::Upper),
            switch(Key::Digits, "0–9", recipe.digits, Toggle::Digits),
            switch(Key::Symbols, "!@#$", recipe.symbols, Toggle::Symbols),
            switch(Key::AvoidSimilar, "l 1 O 0", recipe.avoid_similar, Toggle::Similar),
        ],
        Mode::Phrase => vec![
            switch(Key::Capitalise, "Orbit", recipe.capitalise, Toggle::Capitalise),
            switch(Key::AddDigit, "orbit7", recipe.number, Toggle::Number),
        ],
        Mode::Pin => Vec::new(),
    }
}

pub const POPOVER: f32 = 376.0;
