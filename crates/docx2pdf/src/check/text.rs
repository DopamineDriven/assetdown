//! Text as counts of its letters and digits.
//!
//! Two engines break the same text into words differently: at a hyphen, around a ligature,
//! inside an equation. So the check does not compare words. It counts how often each letter and
//! digit occurs on either side, and asks that the PDF have at least as many of each as the
//! source.

use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization;

use crate::report::MissingCharacter;

/// How many of each letter and digit a text holds. A character is counted in its compatibility
/// form and in lower case, so that a ligature is its letters, a wide digit is the digit, and a
/// capital is the small letter. Everything that is not a letter or a digit is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Counts(BTreeMap<char, u32>);

impl Counts {
  /// The counts of one text, for the tests.
  #[cfg(test)]
  pub(crate) fn of(text: &str) -> Counts {
    let mut counts = Counts::default();
    counts.add(text);
    counts
  }

  pub(crate) fn add(&mut self, text: &str) {
    for character in text.nfkc().flat_map(char::to_lowercase) {
      if character.is_alphanumeric() {
        let count = self.0.entry(character).or_insert(0);
        *count = count.saturating_add(1);
      }
    }
  }

  /// For each character, the larger of the two counts.
  pub(crate) fn larger(mut self, other: &Counts) -> Counts {
    for (character, count) in &other.0 {
      let mine = self.0.entry(*character).or_insert(0);
      *mine = (*mine).max(*count);
    }
    self
  }

  pub(crate) fn total(&self) -> u32 {
    self
      .0
      .values()
      .fold(0u32, |total, count| total.saturating_add(*count))
  }

  /// What `self` has more of than `found`: the most lacking first, and characters lacking alike
  /// in their own order.
  pub(crate) fn lacking(&self, found: &Counts) -> Vec<MissingCharacter> {
    let mut lacking: Vec<MissingCharacter> = self
      .0
      .iter()
      .filter_map(|(character, wanted)| {
        let have = found.0.get(character).copied().unwrap_or(0);
        (*wanted > have).then(|| MissingCharacter {
          character: *character,
          count: wanted - have,
        })
      })
      .collect();
    // The map gives the characters in order, and the sort keeps that order among equals.
    lacking.sort_by_key(|missing| std::cmp::Reverse(missing.count));
    lacking
  }
}

#[cfg(test)]
mod tests;
