//! A cell that reads as a number, parsed once: what it comes to, with its sign, the currency
//! it names, and the mark its decimals follow.

use crate::invoice::amounts::{Separator, infer_separator, parse_amount, symbol_code};
use crate::layout::PageLayout;

/// The mark a number's decimals follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalMark {
  Point,
  Comma,
}

/// A number as a cell writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct TableNumber {
  /// What it comes to: below nought where the cell writes a minus before or after it, or puts
  /// it in brackets.
  pub value: f64,
  /// The currency's code, where the cell gives one or a sign that only one currency has.
  pub currency: Option<String>,
  /// The currency's sign as the cell writes it (`$`, `€`), where it writes one.
  pub symbol: Option<String>,
  /// The mark its decimals follow: the one the page's numbers use.
  pub decimal: DecimalMark,
}

/// The mark the numbers of a page use for decimals: the one more of its numbers with two
/// decimals are written with, and a point where none says.
pub(super) fn separator_of(page: &PageLayout) -> Separator {
  let tokens: Vec<&str> = page.words.iter().map(|word| word.text.as_str()).collect();
  infer_separator(&tokens, Separator::Point)
}

/// The number a cell's text reads as, if it reads as one.
pub(super) fn read(text: &str, separator: Separator) -> Option<TableNumber> {
  let amount = parse_amount(text, separator)?;
  let currency = amount.code.or_else(|| {
    amount
      .symbol
      .as_deref()
      .and_then(symbol_code)
      .map(str::to_string)
  });
  Some(TableNumber {
    value: if amount.negative {
      -amount.value
    } else {
      amount.value
    },
    currency,
    symbol: amount.symbol,
    decimal: match separator {
      Separator::Point => DecimalMark::Point,
      Separator::Comma => DecimalMark::Comma,
    },
  })
}
