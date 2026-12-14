//! Line items from the tables of the pages read as the invoice.
//!
//! The table reader says where the tables are and nothing of what they hold. Here a table is
//! the invoice's lines when a column of its figures comes to an amount the invoice states:
//! its subtotal, its total, or its total less the tax and the freight stated apart. Rows
//! that state a total themselves (`Subtotal`, `Total Parts`) are no lines, and a table whose
//! lines come to nothing the invoice states gives none: lines are returned checked, or not at
//! all.

use super::amounts::{Separator, has_decimals};
use super::figures;
use super::lexicon::{Field, find_labels};
use super::segments::span_of;
use super::types::{FieldSpan, InvoiceItem, MoneyField, NumberField, StringField};
use crate::layout::PageLayout;
use crate::tables::{ColumnKind, PageTables, Table, TableCell, read as read_tables};

/// How sure a line is that came to the invoice's total with the lines beside it, before what
/// the recognizer makes of its words.
pub(crate) const CHECKED: f64 = 0.9;

/// What the invoice states that its lines may come to, and where on the pages it states it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Stated {
  pub total: Option<f64>,
  pub sub_total: Option<f64>,
  pub tax: Option<f64>,
  pub shipping: Option<f64>,
  /// Where the total, the subtotal, and the amount due were read from.
  pub totals_at: Vec<FieldSpan>,
  /// Where the tax and the freight were read from.
  pub charges_at: Vec<FieldSpan>,
  /// No label pointed at the total: it is the reader's guess, the amount on the pages written
  /// most like one. A guess is often one of the lines' own amounts: wherever the pages state
  /// it, it is the total again, and no line.
  pub guessed: bool,
}

/// The items read, what is to be said of the reading, and where the rows of a table they
/// came from lie: each with its page's place among the pages given and its box.
#[derive(Debug, Default)]
pub(crate) struct ItemsRead {
  pub items: Vec<InvoiceItem>,
  pub warnings: Vec<String>,
  pub rows: Vec<(usize, [f64; 4])>,
}

/// What a row of a table is to an invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
  Line,
  /// It states a total: of the invoice, or of a part of it.
  Total,
  /// It states the tax or the freight.
  Charge,
}

/// One row of a chain of tables: where it is, and its cells.
struct RowAt<'a> {
  /// The page's place among the pages the tables were read from.
  position: usize,
  cells: &'a [TableCell],
  kind: RowKind,
}

fn same(a: f64, b: f64) -> bool {
  (a - b).abs() <= 0.005
}

/// What a row is, by the label its words open with.
fn kind_of(cells: &[TableCell]) -> RowKind {
  let words: Vec<&str> = cells
    .iter()
    .filter(|cell| cell.number.is_none())
    .flat_map(|cell| cell.text.split_whitespace())
    .collect();
  let opening = find_labels(&words, None)
    .into_iter()
    .filter(|hit| hit.start == 0 && hit.score >= 0.8);
  let mut kind = RowKind::Line;
  for hit in opening {
    match hit.label.field {
      Field::Total | Field::SubTotal | Field::AmountDue => return RowKind::Total,
      Field::Other if hit.label.text.to_ascii_lowercase().contains("total") => {
        return RowKind::Total;
      }
      Field::Tax | Field::Shipping => kind = RowKind::Charge,
      _ => {}
    }
  }
  kind
}

/// The tables of the pages in chains: each table with those that carry it on, in order.
fn chains(found: &[PageTables]) -> Vec<Vec<(usize, &Table)>> {
  let mut chains: Vec<Vec<(usize, usize)>> = Vec::new();
  for (position, page) in found.iter().enumerate() {
    for (at, table) in page.tables.iter().enumerate() {
      let carried = table.continues.and_then(|link| {
        chains
          .iter_mut()
          .find(|chain| chain.contains(&(link.position as usize, link.table as usize)))
      });
      match carried {
        Some(chain) => chain.push((position, at)),
        None => chains.push(vec![(position, at)]),
      }
    }
  }
  chains
    .into_iter()
    .map(|chain| {
      chain
        .into_iter()
        .map(|(position, at)| (position, &found[position].tables[at]))
        .collect()
    })
    .collect()
}

/// The rows of a chain that are the invoice's lines by the figures of one column: those that
/// come to an amount the invoice states. The rows that state neither a total nor a charge
/// (tax, freight) are tried first, against the subtotal, the total, and the total less the
/// charges the invoice states; then the charges are taken as lines too, against the total
/// and the subtotal, for an invoice that lists a charge among its lines and nowhere else.
fn lines_by<'r, 'a>(
  rows: &'r [RowAt<'a>],
  column: usize,
  stated: &Stated,
) -> Option<Vec<&'r RowAt<'a>>> {
  let figure = |row: &RowAt<'_>| row.cells[column].number.as_ref().map(|n| n.value);
  // A guessed total is an amount the pages state, often more than once: wherever a row
  // holds it, that is the total again, and no line.
  let is_the_guess = |row: &RowAt<'_>| {
    stated.guessed
      && figure(row)
        .zip(stated.total)
        .is_some_and(|(amount, total)| same(amount.abs(), total))
  };
  let with_charges: Vec<&RowAt<'a>> = rows
    .iter()
    .filter(|row| row.kind != RowKind::Total && figure(row).is_some() && !is_the_guess(row))
    .collect();
  let lines_only: Vec<&RowAt<'a>> = with_charges
    .iter()
    .copied()
    .filter(|row| row.kind == RowKind::Line)
    .collect();
  let total = stated.total?;
  let less = |part: Option<f64>| part.map(|part| total - part);
  let all = [Some(total), stated.sub_total];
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
  let comes_to = |set: &[&RowAt<'_>], targets: &[Option<f64>]| {
    let sum: f64 = set.iter().filter_map(|row| figure(row)).sum();
    !set.is_empty()
      && targets
        .iter()
        .flatten()
        .any(|&target| target > 0.0 && same(sum.abs(), target))
  };
  // A line says what it is for: figures with no word beside them are not an invoice's lines.
  let worded = |set: &[&RowAt<'_>]| {
    let with_words = set
      .iter()
      .filter(|row| {
        row
          .cells
          .iter()
          .any(|cell| cell.number.is_none() && cell.text.chars().any(char::is_alphabetic))
      })
      .count();
    with_words * 2 >= set.len()
  };
  if comes_to(&lines_only, &apart) && worded(&lines_only) {
    Some(lines_only)
  } else if comes_to(&with_charges, &all) && worded(&with_charges) {
    Some(with_charges)
  } else {
    None
  }
}

/// The two columns whose figures multiply to the amount in at least half of the lines, the
/// one that says how many first: of the two, the one fewer of whose figures are written as
/// money, and the left one where neither is.
fn counted(lines: &[&RowAt<'_>], amount: usize, width: usize) -> Option<(usize, usize)> {
  let value = |row: &RowAt<'_>, column: usize| row.cells[column].number.as_ref().map(|n| n.value);
  let multiplies = |row: &RowAt<'_>, a: usize, b: usize| {
    let (Some(x), Some(y), Some(to)) = (value(row, a), value(row, b), value(row, amount)) else {
      return false;
    };
    (x * y - to).abs() <= 0.011
  };
  let pairs = (0..width)
    .flat_map(|a| (a + 1..width).map(move |b| (a, b)))
    .filter(|&(a, b)| a != amount && b != amount);
  let (votes, (a, b)) = pairs
    .map(|(a, b)| {
      (
        lines.iter().filter(|row| multiplies(row, a, b)).count(),
        (a, b),
      )
    })
    // The pair furthest to the right among those that hold as often.
    .max_by_key(|&(votes, (a, b))| (votes, a + b))?;
  if votes == 0 || votes * 2 < lines.len() {
    return None;
  }
  let as_money = |column: usize| {
    lines
      .iter()
      .filter(|row| {
        let text = row.cells[column].text.as_str();
        has_decimals(text)
          || row.cells[column]
            .number
            .as_ref()
            .is_some_and(|n| n.symbol.is_some())
      })
      .count()
  };
  Some(if as_money(b) < as_money(a) {
    (b, a)
  } else {
    (a, b)
  })
}

/// The column of words that says what each line is for: the one with the most letters in it
/// over the lines.
fn described(lines: &[&RowAt<'_>], width: usize) -> Option<usize> {
  let letters = |column: usize| -> usize {
    lines
      .iter()
      .map(|row| &row.cells[column])
      .filter(|cell| cell.number.is_none())
      .map(|cell| cell.text.chars().filter(|c| c.is_alphabetic()).count())
      .sum()
  };
  (0..width)
    .map(|column| (letters(column), column))
    .filter(|(letters, _)| *letters > 0)
    // The leftmost among those with as many.
    .max_by_key(|&(letters, column)| (letters, std::cmp::Reverse(column)))
    .map(|(_, column)| column)
}

/// How sure the recognizer is of a cell's words, where they are recognized words.
fn recognized(page: &PageLayout, cell: &TableCell) -> f64 {
  let sure: Vec<f64> = cell
    .words
    .iter()
    .filter_map(|&at| page.words.get(at as usize)?.confidence)
    .collect();
  if sure.is_empty() {
    1.0
  } else {
    sure.iter().sum::<f64>() / sure.len() as f64
  }
}

fn words_of(cell: &TableCell) -> Vec<usize> {
  cell.words.iter().map(|&at| at as usize).collect()
}

fn money(page: &PageLayout, cell: &TableCell, currency: Option<&str>) -> Option<MoneyField> {
  let number = cell.number.as_ref()?;
  Some(MoneyField {
    value: number.value,
    text: cell.text.clone(),
    confidence: CHECKED * recognized(page, cell),
    span: Some(span_of(page, &words_of(cell))),
    currency_code: number
      .currency
      .clone()
      .or_else(|| currency.map(str::to_string)),
    currency_symbol: number.symbol.clone(),
  })
}

/// The line items of the pages at `readable`, checked against what the invoice states: from
/// the tables of the pages, and where no table gives them, from their figures.
pub(crate) fn read(
  pages: &[PageLayout],
  readable: &[usize],
  stated: &Stated,
  separator: Separator,
  currency: Option<&str>,
) -> ItemsRead {
  let read: Vec<&PageLayout> = readable.iter().filter_map(|&at| pages.get(at)).collect();
  let found = read_tables(&read);
  let mut out = ItemsRead::default();
  if stated.total.is_none() {
    return out;
  }
  let mut figures = false;
  for chain in chains(&found) {
    let Some(width) = chain.first().map(|(_, table)| table.columns.len()) else {
      continue;
    };
    let rows: Vec<RowAt<'_>> = chain
      .iter()
      .flat_map(|&(position, table)| {
        table.rows.iter().map(move |row| RowAt {
          position,
          cells: row.as_slice(),
          kind: kind_of(row),
        })
      })
      .collect();
    let numbered = |column: usize| {
      chain
        .iter()
        .any(|(_, table)| table.columns[column].kind == ColumnKind::Number)
    };
    // The amount is the last column of figures as often as not: from the right.
    let Some((amount, lines)) = (0..width)
      .rev()
      .filter(|&column| numbered(column))
      .find_map(|column| Some((column, lines_by(&rows, column, stated)?)))
    else {
      figures |= (0..width).any(numbered);
      continue;
    };
    if !out.items.is_empty() {
      let page = lines.first().map_or(0, |row| read[row.position].page);
      out.warnings.push(format!(
        "the lines of another table also come to the invoice's total (page {page}); those of the first were returned"
      ));
      break;
    }
    let pair = counted(&lines, amount, width);
    let description = described(&lines, width);
    for row in &lines {
      let page = read[row.position];
      let words: Vec<usize> = row.cells.iter().flat_map(words_of).collect();
      let span = span_of(page, &words);
      out
        .rows
        .push((readable[row.position], [span.x0, span.y0, span.x1, span.y1]));
      let number = |column: usize| -> Option<NumberField> {
        let cell = &row.cells[column];
        Some(NumberField {
          value: cell.number.as_ref()?.value,
          text: cell.text.clone(),
          confidence: CHECKED * recognized(page, cell),
          span: Some(span_of(page, &words_of(cell))),
        })
      };
      // How many and what each cost, in the rows where the two do multiply to the amount.
      let (quantity, unit_price) = match pair {
        Some((many, each))
          if row.cells[many]
            .number
            .as_ref()
            .zip(row.cells[each].number.as_ref())
            .zip(row.cells[amount].number.as_ref())
            .is_some_and(|((m, e), a)| (m.value * e.value - a.value).abs() <= 0.011) =>
        {
          (number(many), money(page, &row.cells[each], currency))
        }
        _ => (None, None),
      };
      out.items.push(InvoiceItem {
        description: description
          .map(|column| &row.cells[column])
          .filter(|cell| !cell.text.is_empty() && cell.number.is_none())
          .map(|cell| StringField {
            value: cell.text.clone(),
            text: cell.text.clone(),
            confidence: CHECKED * recognized(page, cell),
            span: Some(span_of(page, &words_of(cell))),
          }),
        quantity,
        unit_price,
        amount: money(page, &row.cells[amount], currency),
        span: Some(span),
        ..InvoiceItem::default()
      });
    }
  }
  // Where no table gave them, the figures of the pages. Their rows are not kept: only a
  // table's rows rank a serial number among them below one that stands apart, since a line
  // stated in a sentence as often names the aircraft the work was done on.
  if out.items.is_empty() {
    let by_figures = figures::read(&read, stated, separator, currency);
    figures |= by_figures.any;
    out.items = by_figures.items;
  }
  // A total that is the reader's guess is nothing to hold the lines to: nothing is said.
  if out.items.is_empty() && figures && !stated.guessed {
    out.warnings.push(
      "no line items are returned: no table's lines and no column of amounts come to the invoice's total"
        .to_string(),
    );
  }
  out
}

#[cfg(test)]
mod tests;
