//! Words the application supplies for a session: names and terms that the word model
//! ([`crate::lm`]) may not know.
//!
//! The beam search ([`crate::ctc_beam`]) treats a listed word as a known word. While a
//! hypothesis is spelling the beginning of a listed word it holds a bonus for every letter
//! spelled so far; the bonus is taken back if the word ends as another word, so it steers the
//! search towards completing a listed word and pays nothing for starting one.
//!
//! An ending may follow a listed word: with "રામ" listed, "રામને" keeps the bonus of "રામ" and
//! is not treated as an unknown word. Without that, the search would cut such a word short
//! to reach the listed one. Words are compared in the letters the speech model writes
//! ([`crate::letters::model_letters`]), without regard to case, punctuation or the two
//! encodings of Malayalam "nta".

use std::borrow::Cow;
use std::collections::HashSet;

use crate::letters::model_letters;
use crate::metrics::normalize;

/// Malayalam "nta" with chillu n, as the engine writes it, and with plain na, as the search
/// may spell it (see `indic.rs`). Listed words and hypotheses are compared with plain na.
const NTA_CHILLU: &str = "\u{0D7B}\u{0D4D}\u{0D31}";
const NTA_PLAIN: &str = "\u{0D28}\u{0D4D}\u{0D31}";

#[derive(Debug, Clone, Default)]
pub struct CustomWords {
    words: HashSet<String>,
    /// Every beginning of every word and of every base, the whole of it included.
    prefixes: HashSet<String>,
    /// What an ending attaches to: the words of three letters and more, and the form such a
    /// word takes before an ending where that differs ([`base`]).
    bases: HashSet<String>,
}

/// The shortest word an ending may follow, in letters (signs included).
const MIN_BASE: usize = 3;

/// The form a word takes before an ending, where it is not the word itself: a final virama
/// is dropped (Tamil "ராமன்", "ராமனை") and a final Malayalam chillu becomes its consonant
/// ("രാമൻ", "രാമനെ").
fn base(word: &str) -> Option<String> {
    let last = word.chars().next_back()?;
    let stem = &word[..word.len() - last.len_utf8()];
    let consonant = match last {
        '\u{094D}' | '\u{09CD}' | '\u{0A4D}' | '\u{0ACD}' | '\u{0B4D}' | '\u{0BCD}'
        | '\u{0C4D}' | '\u{0CCD}' | '\u{0D4D}' => return Some(stem.to_string()),
        'ൺ' => 'ണ',
        'ൻ' => 'ന',
        'ർ' => 'ര',
        'ൽ' => 'ല',
        'ൾ' => 'ള',
        'ൿ' => 'ക',
        _ => return None,
    };
    Some(format!("{stem}{consonant}"))
}

fn fold(word: &str) -> Cow<'_, str> {
    if word.contains(NTA_CHILLU) {
        Cow::Owned(word.replace(NTA_CHILLU, NTA_PLAIN))
    } else {
        Cow::Borrowed(word)
    }
}

impl CustomWords {
    /// An entry of several words ("नरेंद्र मोदी") counts word by word.
    pub fn new<S: AsRef<str>>(entries: impl IntoIterator<Item = S>) -> Self {
        let mut list = Self::default();
        for entry in entries {
            let text = normalize(&model_letters(entry.as_ref()));
            for word in fold(&text).split(' ').filter(|w| !w.is_empty()) {
                if !list.words.insert(word.to_string()) {
                    continue;
                }
                let base = base(word).filter(|b| b.chars().count() >= MIN_BASE);
                for form in [Some(word.to_string()), base.clone()].into_iter().flatten() {
                    for (i, c) in form.char_indices() {
                        list.prefixes.insert(form[..i + c.len_utf8()].to_string());
                    }
                }
                if word.chars().count() >= MIN_BASE {
                    list.bases.insert(word.to_string());
                }
                list.bases.extend(base);
            }
        }
        list
    }

    /// The number of different words.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// True if `word` (normalized as [`crate::metrics::normalize`] does) is listed.
    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(fold(word).as_ref())
    }

    /// True if a listed word, or the form it takes before an ending, starts with `prefix`
    /// (normalized) or is `prefix`.
    pub fn is_prefix(&self, prefix: &str) -> bool {
        self.prefixes.contains(fold(prefix).as_ref())
    }

    /// The letters of the longest beginning of `text` (normalized) that an ending may follow:
    /// a listed word of three letters or more, or the form one takes before an ending. Zero if
    /// `text` begins with none; the whole of `text` counts as a beginning.
    pub fn base_letters(&self, text: &str) -> usize {
        let text = fold(text);
        let mut longest = 0;
        for (n, (i, c)) in text.char_indices().enumerate() {
            if n + 1 >= MIN_BASE && self.bases.contains(&text[..i + c.len_utf8()]) {
                longest = n + 1;
            }
        }
        longest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_whole_words_and_their_beginnings() {
        let list = CustomWords::new(["નીરજ", "Sonic Diar,", "नरेंद्र मोदी"]);
        assert_eq!(list.len(), 5);
        assert!(list.contains("નીરજ") && list.contains("sonic") && list.contains("मोदी"));
        assert!(!list.contains("નીર") && !list.contains("નીરજને"));
        assert_eq!(
            [
                list.base_letters("નીરજ"),
                list.base_letters("નીરજને"),
                list.base_letters("નીર")
            ],
            [4, 4, 0]
        );
        assert!(list.is_prefix("નીર") && list.is_prefix("નીરજ") && list.is_prefix("so"));
        assert!(!list.is_prefix("નીરજને") && !list.is_prefix("") && !list.is_prefix("ર"));
        assert!(CustomWords::new(["", " , "]).is_empty());
    }

    #[test]
    fn an_ending_follows_a_word_or_the_form_it_takes_before_one() {
        let list = CustomWords::new(["રામ", "રામનાથ", "ராமன்", "രാമൻ", "ઓમ"]);
        assert_eq!(list.base_letters("રામને"), 3);
        assert_eq!(list.base_letters("રામનાથને"), 6);
        assert_eq!(list.base_letters("રા"), 0);
        // Tamil drops the final virama, Malayalam turns the chillu into its consonant.
        assert_eq!(list.base_letters("ராமன்"), 5);
        assert_eq!(list.base_letters("ராமனை"), 4);
        assert_eq!(list.base_letters("രാമനെ"), 4);
        assert!(list.is_prefix("രാമന") && !list.contains("രാമന"));
        // Two letters are too few to carry an ending.
        assert!(list.contains("ઓમ"));
        assert_eq!(list.base_letters("ઓમને"), 0);
    }

    #[test]
    fn compares_in_the_letters_the_speech_model_writes() {
        // A zero-width joiner inside the word, and chillu n written the old way.
        let list = CustomWords::new(["അവര\u{0D4D}\u{200D}", "ക\u{200C}ഖ"]);
        assert!(list.contains("അവർ") && list.contains("കഖ"));
        // Malayalam "nta" in either encoding.
        let list = CustomWords::new(["എ\u{0D7B}\u{0D4D}\u{0D31}െ"]);
        assert!(
            list.contains("എ\u{0D28}\u{0D4D}\u{0D31}െ")
                && list.contains("എ\u{0D7B}\u{0D4D}\u{0D31}െ")
        );
        assert!(
            list.is_prefix("എ\u{0D28}\u{0D4D}\u{0D31}")
                && list.is_prefix("എ\u{0D7B}\u{0D4D}\u{0D31}")
        );
    }
}
