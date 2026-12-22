use glide_sdk::widget::Strength;

use super::recipe::SYMBOLS;
use super::{Mode, Recipe, Source, System};

struct Counter(u32);

impl Source for Counter {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (self.0 >> 8) % bound
    }
}

#[test]
fn a_password_has_its_length_and_every_class_asked_for() {
    let recipe = Recipe::default();
    let password = recipe.generate(&mut Counter(7));
    assert_eq!(password.chars().count(), 20);
    assert!(password.chars().any(|ch| ch.is_ascii_uppercase()));
    assert!(password.chars().any(|ch| ch.is_ascii_digit()));
    assert!(password.chars().any(|ch| SYMBOLS.contains(ch)));
    assert!(!password.chars().any(|ch| "l1O0I".contains(ch)), "similar glyphs are avoided: {password}");
}

#[test]
fn a_phrase_joins_capitalised_words_with_one_number() {
    let recipe = Recipe { mode: Mode::Phrase, words: 4, ..Recipe::default() };
    let phrase = recipe.generate(&mut Counter(3));
    let words: Vec<&str> = phrase.split('-').collect();
    assert_eq!(words.len(), 4);
    assert!(words.iter().all(|word| word.chars().next().is_some_and(char::is_uppercase)));
    assert_eq!(phrase.chars().filter(char::is_ascii_digit).count(), 1);
}

#[test]
fn a_pin_is_only_digits() {
    let recipe = Recipe { mode: Mode::Pin, digits_only: 8, ..Recipe::default() };
    let pin = recipe.generate(&mut Counter(1));
    assert_eq!(pin.len(), 8);
    assert!(pin.chars().all(|ch| ch.is_ascii_digit()));
}

#[test]
fn amounts_are_clamped_to_their_mode() {
    let mut recipe = Recipe::default();
    recipe.set_amount(2);
    assert_eq!(recipe.length, 8);
    recipe.mode = Mode::Phrase;
    recipe.set_amount(40);
    assert_eq!(recipe.words, 10);
}

#[test]
fn strength_grows_with_length() {
    let short = Recipe { length: 8, symbols: false, upper: false, ..Recipe::default() };
    assert!(short.strength() < Recipe::default().strength());
    assert_eq!(Recipe::default().strength(), Strength::VeryStrong);
}

#[test]
fn the_system_source_stays_below_its_bound() {
    let mut source = System;
    assert!((0..200).all(|_| source.below(7) < 7));
}
