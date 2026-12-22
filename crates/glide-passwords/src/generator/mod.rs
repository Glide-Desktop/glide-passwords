mod recipe;
#[cfg(test)]
mod tests;
mod view;

use glide_sdk::Shell;
use iced::Task;

use crate::app::{App, Message};

pub use recipe::{LENGTH, Mode, PIN, Recipe, Source, System, WORDS};
pub use view::{POPOVER, amount_text, view};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Upper,
    Digits,
    Symbols,
    Similar,
    Capitalise,
    Number,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Mode(Mode),
    Amount(f32),
    Toggle(Toggle, bool),
    Again,
    Copy,
    Use,
    Close,
    History,
    Pick(usize),
}

const HISTORY: usize = 10;

fn remember(app: &mut App, value: &str) {
    app.generated.retain(|known| known.as_str() != value);
    app.generated.insert(0, zeroize::Zeroizing::new(value.to_string()));
    app.generated.truncate(HISTORY);
}

pub fn update(app: &mut App, event: Event, shell: &mut Shell<Message>) -> Task<Message> {
    let Some(state) = app.generator.as_mut() else {
        return Task::none();
    };
    match event {
        Event::Mode(mode) => {
            state.recipe.mode = mode;
            state.again();
        }
        Event::Amount(amount) => {
            let amount = amount.round() as u32;
            if amount != state.recipe.amount() {
                state.recipe.set_amount(amount);
                state.again();
            }
        }
        Event::Toggle(which, on) => {
            let recipe = &mut state.recipe;
            match which {
                Toggle::Upper => recipe.upper = on,
                Toggle::Digits => recipe.digits = on,
                Toggle::Symbols => recipe.symbols = on,
                Toggle::Similar => recipe.avoid_similar = on,
                Toggle::Capitalise => recipe.capitalise = on,
                Toggle::Number => recipe.number = on,
            }
            state.again();
        }
        Event::Again => state.again(),
        Event::History => state.history = !state.history,
        Event::Pick(index) => {
            if let Some(value) = app.generated.get(index) {
                state.value = value.to_string();
                state.history = false;
            }
        }
        Event::Copy => {
            let value = state.value.clone();
            remember(app, &value);
            return app.copy(crate::app::Copied::Password, glide_ipc::keychain::Hidden::new(value), shell);
        }
        Event::Use => {
            let value = state.value.clone();
            remember(app, &value);
            app.generator = None;
            if let Some(editor) = app.editor.as_mut() {
                editor.password = value;
                editor.shown = true;
            }
        }
        Event::Close => app.generator = None,
    }
    Task::none()
}
