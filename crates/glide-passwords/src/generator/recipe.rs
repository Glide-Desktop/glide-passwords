use glide_sdk::widget::Strength;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Password,
    Phrase,
    Pin,
}

#[allow(clippy::struct_excessive_bools)] // One switch per character class, as in the generator popover
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub mode: Mode,
    pub length: u32,
    pub words: u32,
    pub digits_only: u32,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    pub avoid_similar: bool,
    pub capitalise: bool,
    pub number: bool,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            mode: Mode::Password,
            length: 20,
            words: 5,
            digits_only: 6,
            upper: true,
            digits: true,
            symbols: true,
            avoid_similar: true,
            capitalise: true,
            number: true,
        }
    }
}

pub const LENGTH: (u32, u32) = (8, 64);
pub const WORDS: (u32, u32) = (3, 10);
pub const PIN: (u32, u32) = (4, 12);
const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const LOWER_CLEAR: &str = "abcdefghijkmnpqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const UPPER_CLEAR: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const DIGITS_CLEAR: &str = "23456789";
pub(super) const SYMBOLS: &str = "!@#$%^&*-_+=?";

pub trait Source {
    fn below(&mut self, bound: u32) -> u32;
}

pub struct System;

impl Source for System {
    fn below(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        let zone = u32::MAX - u32::MAX % bound;
        loop {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).expect("the system random source refuses to give randomness");
            let value = u32::from_le_bytes(bytes);
            if value < zone {
                return value % bound;
            }
        }
    }
}

impl Recipe {
    #[must_use]
    pub const fn amount(&self) -> u32 {
        match self.mode {
            Mode::Password => self.length,
            Mode::Phrase => self.words,
            Mode::Pin => self.digits_only,
        }
    }

    #[must_use]
    pub const fn range(&self) -> (u32, u32) {
        match self.mode {
            Mode::Password => LENGTH,
            Mode::Phrase => WORDS,
            Mode::Pin => PIN,
        }
    }

    pub const fn set_amount(&mut self, amount: u32) {
        let (low, high) = self.range();
        let amount = if amount < low {
            low
        } else if amount > high {
            high
        } else {
            amount
        };
        match self.mode {
            Mode::Password => self.length = amount,
            Mode::Phrase => self.words = amount,
            Mode::Pin => self.digits_only = amount,
        }
    }

    fn alphabet(&self) -> String {
        let mut set = String::from(if self.avoid_similar { LOWER_CLEAR } else { LOWER });
        if self.upper {
            set.push_str(if self.avoid_similar { UPPER_CLEAR } else { UPPER });
        }
        if self.digits {
            set.push_str(if self.avoid_similar { DIGITS_CLEAR } else { DIGITS });
        }
        if self.symbols {
            set.push_str(SYMBOLS);
        }
        set
    }

    #[must_use]
    pub fn bits(&self) -> f64 {
        match self.mode {
            Mode::Password => f64::from(self.length) * (self.alphabet().chars().count() as f64).log2(),
            Mode::Phrase => f64::from(self.words) * 11.0 + if self.number { 3.3 } else { 0.0 },
            Mode::Pin => f64::from(self.digits_only) * 10_f64.log2(),
        }
    }

    #[must_use]
    pub fn strength(&self) -> Strength {
        Strength::of_bits(self.bits())
    }

    pub fn generate(&self, source: &mut impl Source) -> String {
        match self.mode {
            Mode::Pin => (0..self.digits_only).map(|_| char::from(b'0' + source.below(10) as u8)).collect(),
            Mode::Phrase => {
                let list = bip39::Language::English.word_list();
                let mut words: Vec<String> = (0..self.words)
                    .map(|_| {
                        let word = list[source.below(list.len() as u32) as usize];
                        if self.capitalise {
                            let mut chars = word.chars();
                            chars
                                .next()
                                .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect::<String>())
                        } else {
                            word.to_string()
                        }
                    })
                    .collect();
                if self.number && !words.is_empty() {
                    let at = source.below(words.len() as u32) as usize;
                    words[at].push(char::from(b'0' + source.below(10) as u8));
                }
                words.join("-")
            }
            Mode::Password => {
                let alphabet: Vec<char> = self.alphabet().chars().collect();
                let mut groups: Vec<Vec<char>> = Vec::new();
                if self.upper {
                    groups.push(if self.avoid_similar { UPPER_CLEAR } else { UPPER }.chars().collect());
                }
                if self.digits {
                    groups.push(if self.avoid_similar { DIGITS_CLEAR } else { DIGITS }.chars().collect());
                }
                if self.symbols {
                    groups.push(SYMBOLS.chars().collect());
                }
                loop {
                    let candidate: Vec<char> =
                        (0..self.length).map(|_| alphabet[source.below(alphabet.len() as u32) as usize]).collect();
                    let complete = self.length < groups.len() as u32 + 1
                        || groups.iter().all(|group| candidate.iter().any(|ch| group.contains(ch)));
                    if complete {
                        return candidate.into_iter().collect();
                    }
                }
            }
        }
    }
}
