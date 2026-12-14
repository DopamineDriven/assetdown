//! Line items read from the figures of the pages, where no table gave them.
//!
//! A figure is an amount written to the cent, or the result a row writes out after an equals
//! sign, with the words in front of it. The figures whose right edges stand in line are a
//! column, and a column is an invoice's lines when its figures come to an amount the invoice
//! states. Figures under a label of a total, and the amounts the invoice reader itself
//! returned as totals, are never lines; nor is a figure that only sums up the lines just above
//! it. Where no column adds up, the figures that close their rows may; and failing those, one
//! row that closes on the total is an invoice's one line. A line is then read off its row:
//! what it is for, the part it names, and how many at what price, where two numbers of the row
//! multiply to its amount. A figure that states the rows above it again less the percentage
//! its own row names is one line with them: its amount, and what was taken off.
//!
//! Nothing here knows a layout. What rows of a work order belong to one job, and what a line
//! is filed as, is the caller's to say.

use super::amounts::{Separator, has_decimals, parse_amount};
use super::items::{CHECKED, Stated};
use super::lexicon::{Field, find_labels};
use super::segments::span_of;
use super::types::{FieldSpan, InvoiceItem, MoneyField, NumberField, StringField};
use crate::layout::{PageLayout, TextWord};

/// The right edges of the figures of one column lie within this many points of each other,
/// each of the one before it: figures set flush.
pub const FIGURE_TIGHT: f64 = 2.5;

/// The same, for a column whose figures are centered or set by hand: asked after the tight
/// columns.
pub const FIGURE_LOOSE: f64 = 10.0;

/// How many rows of words under a line carry its description on.
pub const WORDING_ROWS: usize = 2;

/// A row of words under a line that is longer than this many characters is a paragraph, and
/// not the rest of the line's description.
const WORDING_LENGTH: usize = 80;

/// A row of words is about the line beside it when it lies within this many ems of it: the
/// measure a wrapped cell of a table keeps to.
const WORDING_GAP_EM: f64 = crate::tables::WRAP_GAP_EM;

/// How many rows above its first line a table's headings are looked for.
const HEADING_REACH: usize = 14;

/// How far, in points, a part's number may begin from the left edge of its heading.
const PART_SLACK: f64 = 18.0;

/// One line of a page, with its words.
struct Row<'a> {
  page: &'a PageLayout,
  /// The words, by their indexes in the page's words, from the left.
  words: Vec<usize>,
  y0: f64,
  y1: f64,
}

impl Row<'_> {
  fn word(&self, at: usize) -> &TextWord {
    &self.page.words[self.words[at]]
  }

  fn text(&self, at: usize) -> &str {
    self.word(at).text.as_str()
  }

  fn whole(&self) -> String {
    (0..self.words.len())
      .map(|at| self.text(at))
      .collect::<Vec<_>>()
      .join(" ")
  }
}

/// What a figure is to the invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
  Line,
  /// It states a total, or something else that is no line (a balance brought forward).
  Total,
  /// It states the tax or the freight.
  Charge,
  /// It is a line's amount before its discount: the figure that states it again is the line.
  Before,
}

/// What a line came to before the discount its row names: the figures of the rows above it,
/// which it states again as one amount less a percentage.
#[derive(Debug, Clone, Copy)]
struct Before {
  /// What those figures come to.
  value: f64,
  /// The word of the line's own row that names the percentage taken off.
  percent: usize,
  /// The one of them that is not nought, where there is only one: its row, its word there,
  /// and its amount. Its row says what the line is for.
  said: Option<(usize, usize, f64)>,
}

/// An amount on the page.
#[derive(Debug, Clone, Copy)]
struct Figure {
  value: f64,
  /// Its row, among the rows of the document.
  row: usize,
  /// Its word, among the words of its row.
  word: usize,
  x1: f64,
  role: Role,
  /// Whether the words in front of it say anything.
  worded: bool,
  /// What it came to before a discount, where it states a figure again less one.
  before: Option<Before>,
}

/// A word that is no part of a description: a currency, a unit, or the sign of a sum.
fn is_mark(text: &str) -> bool {
  const MARKS: [&str; 17] = [
    "$", "€", "£", "@", "x", "=", "*", "usd", "eur", "gbp", "cad", "ea", "each", "pc", "pcs", "lb",
    "kg",
  ];
  MARKS.contains(&text.to_lowercase().as_str())
}

/// Whether the words in front of a figure say anything: a currency or a unit alone does not.
fn says_something(label: &[&str]) -> bool {
  label
    .iter()
    .any(|word| !is_mark(word) && word.chars().filter(|c| c.is_alphabetic()).count() >= 3)
}

/// Any number a word writes, with or without cents: a quantity, a count of hours, a price.
fn number_of(text: &str, separator: Separator) -> Option<f64> {
  let amount = parse_amount(text, separator)?;
  Some(if amount.negative {
    -amount.value
  } else {
    amount.value
  })
}

/// An amount written to the cent.
fn figure_of(text: &str, separator: Separator) -> Option<f64> {
  has_decimals(text)
    .then(|| number_of(text, separator))
    .flatten()
}

/// The result of a sum the row writes out, to the cent: the number after an equals sign,
/// which a document that multiplies as it prints leaves as it came out (`= 412.305`).
fn result_of(row: &Row<'_>, word: usize, separator: Separator) -> Option<f64> {
  let after_equals = word
    .checked_sub(1)
    .is_some_and(|before| row.text(before).ends_with('='));
  after_equals
    .then(|| number_of(row.text(word), separator))
    .flatten()
    .map(|value| (value * 100.0).round() / 100.0)
}

/// The numbers of a row in front of one of its words, each with its word and without its
/// sign: a line that takes money back multiplies as any other does.
fn numbers_before(row: &Row<'_>, word: usize, separator: Separator) -> Vec<(f64, usize)> {
  (0..word)
    .filter_map(|at| Some((number_of(row.text(at), separator)?.abs(), at)))
    .collect()
}

/// The first two of the numbers whose product is the amount, to within a rounding.
fn product_of(amount: f64, numbers: &[(f64, usize)]) -> Option<((f64, usize), (f64, usize))> {
  let within = 0.01f64.max(amount.abs() * 0.0005);
  numbers.iter().enumerate().find_map(|(i, &a)| {
    numbers[i + 1..]
      .iter()
      .find(|b| (a.0 * b.0 - amount.abs()).abs() <= within)
      .map(|&b| (a, b))
  })
}

/// What the words in front of a figure make it. A label that opens them says what the figure
/// is: a total, something else the reader knows as no line (a balance brought forward), or a
/// charge. At their foot only a total's own label does (`Misc Charges Total:`): a description
/// may end in a word that is a label elsewhere (`Wheel balance`).
fn role_of(label: &[&str]) -> Role {
  let said = label.len() - label.iter().rev().take_while(|word| is_mark(word)).count();
  let label = &label[..said];
  let mut role = Role::Line;
  for hit in find_labels(label, None) {
    let opens = hit.start == 0 && hit.score >= 0.8;
    let closes = hit.end >= label.len();
    match hit.label.field {
      Field::Total | Field::SubTotal if opens || closes => return Role::Total,
      Field::AmountDue | Field::Other if opens => return Role::Total,
      Field::Tax | Field::Shipping if opens => role = Role::Charge,
      _ => {}
    }
  }
  role
}

/// Whether words open on the label of a total or of a subtotal.
fn opens_on_a_total(words: &[&str]) -> bool {
  find_labels(words, None).iter().any(|hit| {
    hit.start == 0 && hit.score >= 0.8 && matches!(hit.label.field, Field::Total | Field::SubTotal)
  })
}

/// Whether a figure stands where the invoice reader read one of its own amounts.
fn stands_at(row: &Row<'_>, word: usize, spans: &[FieldSpan]) -> bool {
  let at = row.word(word);
  let (x, y) = ((at.x0 + at.x1) / 2.0, (at.y0 + at.y1) / 2.0);
  spans.iter().any(|span| {
    span.page == row.page.page && span.x0 <= x && x <= span.x1 && span.y0 <= y && y <= span.y1
  })
}

/// Every figure of the rows, each with the role its place and its label give it.
fn figures_of(rows: &[Row<'_>], stated: &Stated, separator: Separator) -> Vec<Figure> {
  let mut figures = Vec::new();
  for (at, row) in rows.iter().enumerate() {
    // A row that opens on a total's label holds totals all along it.
    let words: Vec<&str> = (0..row.words.len()).map(|w| row.text(w)).collect();
    let of_totals = opens_on_a_total(&words);
    for word in 0..row.words.len() {
      let Some(value) =
        figure_of(row.text(word), separator).or_else(|| result_of(row, word, separator))
      else {
        continue;
      };
      let since = (0..word)
        .rev()
        .find(|&w| number_of(row.text(w), separator).is_some())
        .map_or(0, |w| w + 1);
      let label = &words[since..word];
      let multiplied = product_of(value, &numbers_before(row, word, separator)).is_some();
      // A guessed total is an amount the pages state, often more than once: wherever it
      // stands, it is the total again.
      let the_guess = stated.guessed
        && stated
          .total
          .is_some_and(|total| (value.abs() - total).abs() <= 0.005);
      let role = if the_guess || stands_at(row, word, &stated.totals_at) {
        Role::Total
      } else if stands_at(row, word, &stated.charges_at) {
        Role::Charge
      } else if multiplied {
        Role::Line
      } else {
        match role_of(label) {
          Role::Line if of_totals => Role::Total,
          role => role,
        }
      };
      figures.push(Figure {
        value,
        row: at,
        word,
        x1: row.word(word).x1,
        role,
        worded: says_something(label),
        before: None,
      });
    }
  }
  figures
}

/// The word in front of a figure that names a percentage, and the percentage.
fn percent_before(row: &Row<'_>, word: usize, separator: Separator) -> Option<(usize, f64)> {
  (0..word).find_map(|at| {
    let text = row.text(at);
    let bare = text.strip_suffix('%');
    let follows = at + 1 < word && row.text(at + 1).starts_with('%');
    let percent = number_of(bare.unwrap_or(text), separator)?;
    ((bare.is_some() || follows) && percent > 0.0).then_some((at, percent))
  })
}

/// Marks each line that states the rows above it again less a discount: a line that is what
/// the figures closing the rows above it come to, as many of them as it takes, less the
/// percentage its own row names, to the cent. Those rows and its own are one line, whose
/// amount is the last; the figures above are what it came to before, and no lines beside it.
fn restated(figures: &mut [Figure], rows: &[Row<'_>], separator: Separator) {
  for at in 1..figures.len() {
    let line = figures[at];
    let closes = |at: usize| {
      figures
        .get(at + 1)
        .is_none_or(|next| next.row != figures[at].row)
    };
    if line.role != Role::Line {
      continue;
    }
    let Some((percent, taken_off)) = percent_before(&rows[line.row], line.word, separator) else {
      continue;
    };
    // Up the rows, a closing figure at a time.
    let mut sum = 0.0;
    let mut parts: Vec<usize> = Vec::new();
    let found = (0..at).rev().filter(|&up| closes(up)).any(|up| {
      sum += figures[up].value;
      parts.push(up);
      (sum * (1.0 - taken_off / 100.0) - line.value).abs() <= 0.0051
    });
    if !found {
      continue;
    }
    let stated: Vec<usize> = parts
      .iter()
      .copied()
      .filter(|&part| figures[part].value != 0.0)
      .collect();
    figures[at].before = Some(Before {
      value: sum,
      percent,
      said: match stated.as_slice() {
        [one] => Some((figures[*one].row, figures[*one].word, figures[*one].value)),
        _ => None,
      },
    });
    for part in parts {
      figures[part].role = Role::Before;
    }
  }
}

/// The figures whose right edges are in line, a column each, the column furthest right first.
fn columns_of(figures: &[Figure], slack: f64) -> Vec<Vec<Figure>> {
  let mut sorted: Vec<Figure> = figures.to_vec();
  sorted.sort_by(|a, b| a.x1.total_cmp(&b.x1));
  let mut columns: Vec<Vec<Figure>> = Vec::new();
  let mut edge = f64::NEG_INFINITY;
  for figure in sorted {
    match columns.last_mut() {
      Some(open) if figure.x1 - edge <= slack => open.push(figure),
      _ => columns.push(vec![figure]),
    }
    edge = figure.x1;
  }
  for column in &mut columns {
    column.sort_by_key(|figure| (figure.row, figure.word));
  }
  columns.reverse();
  columns
}

/// A column's lines without the figures that sum up the ones above them: a figure that is the
/// sum of the lines just before it, back to the last total, is their subtotal whatever it is
/// labeled. A figure that only repeats the one line before it is taken for a subtotal when
/// it is worded, or, when `bare`, even when it stands alone.
fn without_subtotals(column: &[Figure], bare: bool) -> Vec<Figure> {
  let mut kept: Vec<Figure> = Vec::new();
  let mut run: Vec<f64> = Vec::new();
  for figure in column {
    if figure.value == 0.0 {
      continue;
    }
    if figure.role == Role::Total {
      run.clear();
    }
    if figure.role != Role::Line {
      continue;
    }
    let mut sum = 0.0;
    let summed = run.iter().rev().enumerate().any(|(back, value)| {
      sum += value;
      (sum - figure.value).abs() <= 0.011 && (back >= 1 || bare || figure.worded)
    });
    if summed {
      continue;
    }
    kept.push(*figure);
    run.push(figure.value);
  }
  kept
}

/// Whether figures come to one of these amounts, give or take the cent each was rounded by.
fn come_to(figures: &[Figure], targets: &[Option<f64>]) -> bool {
  let sum: f64 = figures.iter().map(|figure| figure.value).sum();
  let within = 0.011f64.max(figures.len() as f64 * 0.005);
  !figures.is_empty()
    && targets
      .iter()
      .flatten()
      .any(|&target| (sum.abs() - target).abs() <= within)
}

/// The figures that are the invoice's lines: of a column, or of the figures that close their
/// rows, the first reading that comes to an amount the invoice states. Each column is tried as
/// it stands, then without its subtotals; and after every column, each with its charges
/// read as lines, for an invoice that lists a charge among its lines and nowhere else.
fn lines_of(figures: &[Figure], stated: &Stated) -> Option<Vec<Figure>> {
  let total = stated.total?;
  let less = |part: Option<f64>| part.map(|part| total - part);
  let apart = [
    stated.sub_total,
    Some(total),
    less(stated.tax),
    less(stated.shipping),
    less(
      stated
        .tax
        .zip(stated.shipping)
        .map(|(tax, freight)| tax + freight),
    ),
  ];
  let all = [Some(total), stated.sub_total];
  let closing: Vec<Figure> = figures
    .iter()
    .enumerate()
    .filter(|(at, figure)| {
      figures
        .get(at + 1)
        .is_none_or(|next| next.row != figure.row)
    })
    .map(|(_, figure)| *figure)
    .collect();
  let mut candidates = columns_of(figures, FIGURE_TIGHT);
  candidates.extend(columns_of(figures, FIGURE_LOOSE));
  candidates.push(closing);
  let variants = |column: &[Figure]| -> [Vec<Figure>; 3] {
    [
      column
        .iter()
        .copied()
        .filter(|figure| figure.role == Role::Line && figure.value != 0.0)
        .collect(),
      without_subtotals(column, false),
      without_subtotals(column, true),
    ]
  };
  let as_read = candidates
    .iter()
    .flat_map(|column| variants(column))
    .find(|leaves| come_to(leaves, &apart));
  as_read.or_else(|| {
    candidates
      .iter()
      .flat_map(|column| {
        let charged: Vec<Figure> = column
          .iter()
          .map(|figure| Figure {
            role: match figure.role {
              Role::Charge => Role::Line,
              role => role,
            },
            ..*figure
          })
          .collect();
        variants(&charged)
      })
      .find(|leaves| come_to(leaves, &all))
  })
}

/// The one row that closes on the total, under no label of a total: an invoice for one
/// thing may state its amount once, beside what it is for, and not to the cent.
fn one_row(rows: &[Row<'_>], stated: &Stated, separator: Separator) -> Option<Figure> {
  let total = stated
    .total
    .filter(|total| *total > 0.0 && !stated.guessed)?;
  let mut closing = rows.iter().enumerate().filter_map(|(at, row)| {
    let word = row.words.len().checked_sub(1)?;
    let value = number_of(row.text(word), separator)?;
    let label: Vec<&str> = (0..word).map(|w| row.text(w)).collect();
    let worded = says_something(&label);
    let stated_here = stands_at(row, word, &stated.totals_at);
    ((value.abs() - total).abs() <= 0.0051
      && worded
      && !stated_here
      && role_of(&label) == Role::Line)
      .then_some(Figure {
        value,
        row: at,
        word,
        x1: row.word(word).x1,
        role: Role::Line,
        worded,
        before: None,
      })
  });
  let only = closing.next()?;
  closing.next().is_none().then_some(only)
}

/// What a part number looks like: letters, digits and their joints, with a digit among them.
fn is_part_number(text: &str) -> bool {
  text.chars().count() >= 3
    && text.chars().any(|c| c.is_ascii_digit())
    && text
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | '.' | '#'))
}

/// A word that heads a column of a table of lines.
fn is_heading(text: &str) -> bool {
  const HEADINGS: [&str; 20] = [
    "qty",
    "quantity",
    "description",
    "desc",
    "part",
    "p/n",
    "pn",
    "price",
    "amount",
    "total",
    "extended",
    "ext",
    "uom",
    "unit",
    "item",
    "shipped",
    "ordered",
    "rate",
    "hours",
    "line",
  ];
  let word = text
    .trim_matches(|c: char| !c.is_alphanumeric() && c != '/')
    .to_lowercase();
  HEADINGS.contains(&word.as_str())
}

/// The row of headings over a table whose first line is at `first`, if one is there.
fn headings_over<'r, 'a>(rows: &'r [Row<'a>], first: usize) -> Option<&'r Row<'a>> {
  (first.saturating_sub(HEADING_REACH)..first)
    .rev()
    .map(|at| &rows[at])
    .find(|row| {
      (0..row.words.len())
        .filter(|&w| is_heading(row.text(w)))
        .count()
        >= 2
    })
}

/// How sure the recognizer is of words, where they are recognized words.
fn recognized(row: &Row<'_>, words: &[usize]) -> f64 {
  let sure: Vec<f64> = words
    .iter()
    .filter_map(|&at| row.word(at).confidence)
    .collect();
  if sure.is_empty() {
    1.0
  } else {
    sure.iter().sum::<f64>() / sure.len() as f64
  }
}

/// Everything about how the lines are read that is the same for each of them.
struct Reading<'r, 'a> {
  rows: &'r [Row<'a>],
  /// The rows the lines stand on.
  taken: Vec<usize>,
  /// Where the heading of the part numbers begins, if the table has one.
  part_at: Option<f64>,
  /// The table numbers its lines.
  numbered: bool,
  separator: Separator,
  currency: Option<&'r str>,
}

impl Reading<'_, '_> {
  /// Whether a row is words about the row beside it: near it, not one of the lines, with no
  /// figure in it, not a label and its value, not a row that opens on the label of a total,
  /// and not a paragraph.
  fn is_wording(&self, at: usize, beside: &Row<'_>) -> bool {
    self.rows.get(at).is_some_and(|row| {
      let gap = (beside.y0 - row.y1).max(row.y0 - beside.y1);
      let text = row.whole();
      let words: Vec<&str> = (0..row.words.len()).map(|w| row.text(w)).collect();
      !opens_on_a_total(&words)
        && gap <= WORDING_GAP_EM * (beside.y1 - beside.y0)
        && !self.taken.contains(&at)
        && text.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && !text.contains(':')
        && text.chars().count() <= WORDING_LENGTH
        && !(0..row.words.len()).any(|w| figure_of(row.text(w), self.separator).is_some())
    })
  }

  /// The line a figure stands for: read off its own row, or, where it states the rows above
  /// again less a discount, off the one of them that says what it is for, with what was
  /// taken off and its own amount. How many at what price are the two numbers of that row
  /// that multiply to the amount, before the discount or after it.
  fn line(&self, figure: &Figure) -> InvoiceItem {
    let own = self.item(figure);
    let Some(before) = figure.before else {
      return own;
    };
    let row = &self.rows[figure.row];
    let discount = Some(MoneyField {
      value: ((before.value - figure.value) * 100.0).round() / 100.0,
      text: row.text(before.percent).to_string(),
      confidence: CHECKED * recognized(row, &[before.percent]),
      span: Some(span_of(row.page, &[row.words[before.percent]])),
      currency_code: self.currency.map(str::to_string),
      currency_symbol: None,
    });
    let Some((said_row, said_word, stated)) = before.said else {
      return InvoiceItem { discount, ..own };
    };
    let read = |value: f64| {
      self.item(&Figure {
        value,
        row: said_row,
        word: said_word,
        before: None,
        ..*figure
      })
    };
    let said = Some(read(figure.value))
      .filter(|item| item.quantity.is_some())
      .unwrap_or_else(|| read(stated));
    let both = |a: Option<FieldSpan>, b: Option<FieldSpan>| match (a, b) {
      (Some(a), Some(b)) => Some(around(&a, &b)),
      (a, b) => a.or(b),
    };
    let description = match (said.description, own.description) {
      (Some(first), Some(second)) => Some(StringField {
        value: format!("{} {}", first.value, second.value),
        text: format!("{} {}", first.text, second.text),
        confidence: first.confidence.min(second.confidence),
        span: both(first.span, second.span),
      }),
      (first, second) => first.or(second),
    };
    InvoiceItem {
      description,
      discount,
      amount: own.amount,
      span: both(said.span, own.span),
      ..said
    }
  }

  /// The line a figure's own row gives.
  fn item(&self, figure: &Figure) -> InvoiceItem {
    let row = &self.rows[figure.row];
    let numbers = numbers_before(row, figure.word, self.separator);
    let pair = product_of(figure.value, &numbers);
    // The numbers and marks that close the row are its quantity, its price, and its amount.
    let closing = (0..figure.word)
      .rev()
      .find(|&w| !is_mark(row.text(w)) && number_of(row.text(w), self.separator).is_none());
    let said: Vec<usize> = closing.map_or(Vec::new(), |last| (0..=last).collect());
    let part = self.part_at.and_then(|at| {
      said.iter().copied().find(|&w| {
        is_part_number(row.text(w))
          && figure_of(row.text(w), self.separator).is_none()
          && (row.word(w).x0 - at).abs() <= PART_SLACK
      })
    });
    let mut worded: Vec<usize> = said.iter().copied().filter(|w| Some(*w) != part).collect();
    // What opens the row is no part of its description when it is the line's own number, in
    // a table that numbers its lines, or the quantity the amount was multiplied from.
    if let Some(&opens) = worded.first() {
      let text = row.text(opens);
      let its_number = self.numbered
        && text.trim_end_matches(['.', ')']).len() <= 3
        && text
          .trim_end_matches(['.', ')'])
          .chars()
          .all(|c| c.is_ascii_digit());
      let a_factor = pair.is_some_and(|(a, b)| opens == a.1 || opens == b.1);
      if its_number || a_factor {
        worded.remove(0);
      }
    }
    let own: String = worded
      .iter()
      .map(|&w| row.text(w))
      .collect::<Vec<_>>()
      .join(" ");
    let mut beneath: Vec<String> = Vec::new();
    for at in figure.row + 1..=figure.row + WORDING_ROWS {
      // Each row of words under the line is about it when it is near the row before it.
      if !self.is_wording(at, &self.rows[at - 1]) {
        break;
      }
      beneath.push(self.rows[at].whole());
    }
    // An amount that stands alone on its row, with no words under it, is described by the
    // row above it.
    let above = (own.is_empty() && beneath.is_empty())
      .then(|| figure.row.checked_sub(1))
      .flatten()
      .filter(|&at| self.is_wording(at, row))
      .map(|at| self.rows[at].whole())
      .unwrap_or_default();
    let mut description = std::iter::once(above)
      .chain(std::iter::once(own))
      .chain(beneath)
      .filter(|text| !text.is_empty())
      .collect::<Vec<_>>()
      .join(" ");
    // A table that gives the same words under two headings says them once.
    let words: Vec<&str> = description.split(' ').collect();
    if words.len() >= 2
      && words.len().is_multiple_of(2)
      && words[..words.len() / 2] == words[words.len() / 2..]
    {
      description = words[..words.len() / 2].join(" ");
    }
    // Of the two, the price is the first where that is written as money, and the second
    // where it is not. A line that takes money back does so in its price: the quantity stays
    // a count.
    let counted = pair.map(|(a, b)| {
      let signed = |w: usize| row.text(w).contains(['$', '€', '£']);
      if signed(a.1) { (b, a) } else { (a, b) }
    });
    let field_words = |w: usize| vec![row.words[w]];
    let opens_at = part.or(worded.first().copied()).unwrap_or(figure.word);
    let span_words: Vec<usize> = (opens_at..=figure.word).map(|w| row.words[w]).collect();
    let sure = |words: &[usize]| CHECKED * recognized(row, words);
    InvoiceItem {
      description: (!description.is_empty()).then(|| StringField {
        value: description.clone(),
        text: description.clone(),
        confidence: sure(&worded),
        span: (!worded.is_empty()).then(|| {
          span_of(
            row.page,
            &worded.iter().map(|&w| row.words[w]).collect::<Vec<_>>(),
          )
        }),
      }),
      product_code: part.map(|w| StringField {
        value: row.text(w).to_string(),
        text: row.text(w).to_string(),
        confidence: sure(&[w]),
        span: Some(span_of(row.page, &field_words(w))),
      }),
      quantity: counted.map(|(many, _)| NumberField {
        value: many.0,
        text: row.text(many.1).to_string(),
        confidence: sure(&[many.1]),
        span: Some(span_of(row.page, &field_words(many.1))),
      }),
      unit_price: counted.map(|(_, each)| MoneyField {
        value: if figure.value < 0.0 {
          -each.0.abs()
        } else {
          each.0
        },
        text: row.text(each.1).to_string(),
        confidence: sure(&[each.1]),
        span: Some(span_of(row.page, &field_words(each.1))),
        currency_code: self.currency.map(str::to_string),
        currency_symbol: None,
      }),
      amount: Some(MoneyField {
        value: figure.value,
        text: row.text(figure.word).to_string(),
        confidence: sure(&[figure.word]),
        span: Some(span_of(row.page, &field_words(figure.word))),
        currency_code: self.currency.map(str::to_string),
        currency_symbol: None,
      }),
      span: Some(span_of(row.page, &span_words)),
      ..InvoiceItem::default()
    }
  }
}

/// The box around two boxes of one page.
fn around(a: &FieldSpan, b: &FieldSpan) -> FieldSpan {
  FieldSpan {
    page: a.page,
    x0: a.x0.min(b.x0),
    y0: a.y0.min(b.y0),
    x1: a.x1.max(b.x1),
    y1: a.y1.max(b.y1),
  }
}

/// What the figures of the pages gave.
#[derive(Debug, Default)]
pub(crate) struct FiguresRead {
  pub items: Vec<InvoiceItem>,
  /// Whether the pages hold a figure that could have been a line.
  pub any: bool,
}

/// The line items the figures of these pages give, checked against what the invoice states.
pub(crate) fn read(
  pages: &[&PageLayout],
  stated: &Stated,
  separator: Separator,
  currency: Option<&str>,
) -> FiguresRead {
  let rows: Vec<Row<'_>> = pages
    .iter()
    .flat_map(|page| {
      page.lines.iter().filter_map(move |line| {
        let first = line.first_word as usize;
        let words: Vec<usize> = (first..first + line.word_count as usize)
          .filter(|&at| at < page.words.len())
          .collect();
        (!words.is_empty()).then_some(Row {
          page,
          words,
          y0: line.y0,
          y1: line.y1,
        })
      })
    })
    .collect();
  let mut figures = figures_of(&rows, stated, separator);
  restated(&mut figures, &rows, separator);
  let any = figures
    .iter()
    .any(|figure| figure.role == Role::Line && figure.value != 0.0);
  let Some(leaves) =
    lines_of(&figures, stated).or_else(|| one_row(&rows, stated, separator).map(|only| vec![only]))
  else {
    return FiguresRead {
      any,
      ..FiguresRead::default()
    };
  };
  let headings = leaves
    .first()
    .and_then(|first| headings_over(&rows, first.row));
  let part_at = headings.and_then(|row| {
    (0..row.words.len())
      .find(|&w| {
        let word = row.text(w).to_lowercase();
        ["part", "p/n", "p.n", "pn", "material", "product", "stock"]
          .iter()
          .any(|heading| word.starts_with(heading))
      })
      .map(|w| row.word(w).x0)
  });
  // A table numbers its lines when its headings open on a heading for their numbers, or when
  // every one of its lines, two at the least, opens on a whole number.
  let opens_on_a_number = |leaf: &Figure| {
    rows[leaf.row]
      .text(0)
      .trim_end_matches(['.', ')'])
      .parse::<u32>()
      .is_ok()
  };
  let numbered = headings.is_some_and(|row| {
    ["item", "line", "ln", "no", "no.", "#", "pos", "pos."]
      .contains(&row.text(0).to_lowercase().as_str())
  }) || (leaves.len() >= 2 && leaves.iter().all(opens_on_a_number));
  let reading = Reading {
    rows: &rows,
    taken: leaves.iter().map(|leaf| leaf.row).collect(),
    part_at,
    numbered,
    separator,
    currency,
  };
  let items: Vec<InvoiceItem> = leaves.iter().map(|leaf| reading.line(leaf)).collect();
  // A line says what it is for: figures with no words beside them are not an invoice's lines.
  let described = items
    .iter()
    .filter(|item| item.description.is_some())
    .count();
  if described * 2 < items.len() {
    return FiguresRead {
      any,
      ..FiguresRead::default()
    };
  }
  FiguresRead { items, any }
}

#[cfg(test)]
mod tests;
