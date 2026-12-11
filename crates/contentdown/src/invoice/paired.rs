//! What a reader that holds labels and values apart asks of the vocabulary.
//!
//! A page gives words, and geometry decides which of them are a label's value and where the
//! value ends. A source of cells (a workbook's grid) gives more: the label is one cell and the
//! value is the whole of the cell beside it. Such a reader finds the pairs itself, and asks
//! here what a cell's text names and whether the text beside it can be that.

use super::anchors::{MAX_VALUE_TOKENS, is_labeled};
use super::dates::{Order, parse_date, past_month_end};
use super::identifiers::is_date_shaped;
use super::lexicon::{Field, find_labels, is_title_row, normalize, spells_a_label};

/// A field a label and the value beside it settle between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeaderField {
  InvoiceId,
  InvoiceDate,
}

/// What a text taken whole is the label of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderLabel {
  pub field: HeaderField,
  /// How much of a name the label is, in the characters that count: `Invoice Date` says more
  /// than `Date`, and is the one to believe where both have a value beside them.
  pub weight: usize,
}

/// The header field a text names when the whole of it is that field's label, spelled as the
/// vocabulary spells it (punctuation and case aside). None for a label with its value after
/// it, for a title (`Invoice` heads a page and labels nothing beside it), and for the label
/// of any other field.
pub fn header_label(text: &str) -> Option<HeaderLabel> {
  // Most cells of a sheet are asked, and most are spelled as no label is.
  if !spells_a_label(text) {
    return None;
  }
  let words: Vec<&str> = text.split_whitespace().collect();
  find_labels(&words, None)
    .into_iter()
    .filter(|hit| hit.start == 0 && hit.score >= 1.0 && hit.remainder.is_empty())
    .filter(|hit| !is_title_row(hit.label))
    .find_map(|hit| {
      let field = match hit.label.field {
        Field::InvoiceId => HeaderField::InvoiceId,
        Field::InvoiceDate => HeaderField::InvoiceDate,
        _ => return None,
      };
      Some(HeaderLabel {
        field,
        weight: normalize(hit.label.text).chars().count(),
      })
    })
}

/// Whether a text opens with the label of any field: it is then a key of its own (`Due Date:`,
/// `PO #: 77-1`) and never the value of the label before it.
pub fn opens_with_label(text: &str) -> bool {
  let words: Vec<&str> = text.split_whitespace().collect();
  is_labeled(&find_labels(&words, None))
}

/// The whole of a text as an identifier, where its source says the text is one value (a
/// cell): on one line, a handful of words at most, holding a digit, and not a date. The
/// spaces between its parts are kept, one each, and nothing else is changed, so
/// `A-10045 REV 2` is not cut at its first word and no length is too long. Nothing but
/// noughts (`0`, `0.00`) is a number not yet filled in, and no identifier.
pub fn identifier_in_full(text: &str) -> Option<String> {
  if text.contains(['\n', '\r']) {
    return None;
  }
  let words: Vec<&str> = text.split_whitespace().collect();
  if words.is_empty() || words.len() > MAX_VALUE_TOKENS {
    return None;
  }
  let whole = words.join(" ");
  if !whole.chars().any(|c| c.is_ascii_digit()) {
    return None;
  }
  if !whole
    .chars()
    .any(|c| c.is_alphabetic() || matches!(c, '1'..='9'))
  {
    return None;
  }
  if parse_date(&whole, Order::Mdy).is_some()
    || past_month_end(&whole, Order::Mdy).is_some()
    || is_date_shaped(&whole)
  {
    return None;
  }
  Some(whole)
}

#[cfg(test)]
mod tests;
