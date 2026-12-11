//! An invoice's number and date, read from a sheet's cells.
//!
//! The page reader is given a sheet as words, and decides by where they sit which of them
//! are a label's value and where the value ends. That loses what the sheet knows: a label is
//! one cell and its value is the cell beside it, the whole of it; the cells of a row are a
//! row however tall each is; and a date cell holds a day, not the text of one. Read as a
//! page, a date shown as `03/04/24` is doubtful, a number written `A-10045 REV 2` is cut at
//! its first word, and a date under a column headed `Date` can outrank the one beside
//! `Invoice Date:`.
//!
//! Here the cells are asked directly. A cell whose whole text is the label of the invoice's
//! number or date is paired with the next cell along its row that shows anything, when that
//! cell can be the value: a date cell for a date, and for a number a cell of text or a number
//! that holds a digit and is neither a date nor a label of its own. A form may also set its
//! values in one column and say what each is further along the row; so a label that ends its
//! row, with nothing under it, is paired with the cell before it, unless that cell follows a
//! label of its own. Nothing else is taken from the cells: a value under its label, and a
//! date written as text, stay the page reader's to read.

use contentdown::invoice::{HeaderField, header_label, identifier_in_full, opens_with_label};

use crate::audit::CellAt;
use crate::workbook::{Cell, CellValue, Sheet};

/// Which side of its label a value is on, the usual one first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
  /// The value follows its label along the row.
  After,
  /// The label follows its value, and ends the row.
  Before,
}

/// A label and the cell beside it that holds its value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pair {
  pub label: CellAt,
  pub value: CellAt,
  /// The value as its field gives it: a number in full, or a day as `YYYY-MM-DD`.
  pub read: String,
  /// How much of a name the label is (see `HeaderLabel::weight`).
  weight: usize,
  side: Side,
}

impl Pair {
  /// Whether this pair is to be believed over `other`: its label says more, or says as much
  /// and has its value after it.
  fn outranks(&self, other: &Pair) -> bool {
    self.weight > other.weight || (self.weight == other.weight && self.side < other.side)
  }
}

/// The pairs one sheet's cells give.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Header {
  pub invoice_id: Option<Pair>,
  pub invoice_date: Option<Pair>,
}

/// Whether a cell shows anything on its sheet.
fn shows(sheet: &Sheet, row: u32, col: u32, cell: &Cell) -> bool {
  !sheet.row_hidden(row) && !sheet.col_hidden(col) && !cell.text.trim().is_empty()
}

/// What the cell beside a label reads as, when it can be the label's value.
fn read_as(field: HeaderField, cell: &Cell) -> Option<String> {
  match (field, &cell.value) {
    // The day, without the time of day a cell may keep with it.
    (HeaderField::InvoiceDate, CellValue::Date(iso)) => {
      Some(iso.split('T').next().unwrap_or(iso).to_string())
    }
    (HeaderField::InvoiceId, CellValue::Text(_) | CellValue::Number(_)) => {
      (!opens_with_label(&cell.text))
        .then(|| identifier_in_full(&cell.text))
        .flatten()
    }
    _ => None,
  }
}

/// The cell a label's value would be in, and which side of the label it is on: the next cell
/// along the row that shows anything; or, for a label that ends its row and has nothing
/// under it (a heading has its values under it), the cell before it, unless that cell follows
/// a label of its own.
fn beside(sheet: &Sheet, row: u32, col: u32) -> Option<(u32, &Cell, Side)> {
  let shown = |&(&(_, at), cell): &(&(u32, u32), &Cell)| shows(sheet, row, at, cell);
  let after = sheet
    .cells
    .range((row, col + 1)..=(row, u32::MAX))
    .find(shown);
  if let Some((&(_, at), cell)) = after {
    return Some((at, cell, Side::After));
  }
  let heads_a_column = sheet
    .cells
    .get(&(row + 1, col))
    .is_some_and(|under| shows(sheet, row + 1, col, under));
  if heads_a_column {
    return None;
  }
  let mut before = sheet.cells.range((row, 0)..(row, col)).rev().filter(shown);
  let (&(_, at), cell) = before.next()?;
  let follows_a_label = before
    .next()
    .is_some_and(|(_, earlier)| opens_with_label(&earlier.text));
  (!follows_a_label).then_some((at, cell, Side::Before))
}

/// The pairs the cells of the sheet at `index` give for the invoice's number and its date.
/// Where more than one label of a field has a value beside it, the label that says more is
/// the one taken (`Invoice Date` over `Date`); of two that say as much, the one with its
/// value after it; and of two alike in that, the one nearer the top of the sheet.
pub(crate) fn header(sheet: &Sheet, index: usize) -> Header {
  let mut header = Header::default();
  for (&(row, col), cell) in &sheet.cells {
    if !matches!(cell.value, CellValue::Text(_)) || !shows(sheet, row, col, cell) {
      continue;
    }
    let Some(label) = header_label(&cell.text) else {
      continue;
    };
    let Some((at, value, side)) = beside(sheet, row, col) else {
      continue;
    };
    let Some(read) = read_as(label.field, value) else {
      continue;
    };
    let pair = Pair {
      label: CellAt {
        sheet: index,
        row,
        col,
      },
      value: CellAt {
        sheet: index,
        row,
        col: at,
      },
      read,
      weight: label.weight,
      side,
    };
    let held = match label.field {
      HeaderField::InvoiceId => &mut header.invoice_id,
      HeaderField::InvoiceDate => &mut header.invoice_date,
    };
    if held.as_ref().is_none_or(|kept| pair.outranks(kept)) {
      *held = Some(pair);
    }
  }
  header
}

/// A function whose value is the day, or the moment, a workbook was last worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Today {
  Today,
  Now,
}

impl Today {
  pub fn name(self) -> &'static str {
    match self {
      Today::Today => "TODAY()",
      Today::Now => "NOW()",
    }
  }
}

/// The first call of `TODAY` or `NOW` in a formula, whatever else the formula does with it.
/// A name inside quoted text is text, and a longer name that ends the same way (`SNOW`) is
/// another function.
pub(crate) fn today_in(formula: &str) -> Option<Today> {
  let mut name = String::new();
  let mut quoted = false;
  for c in formula.chars() {
    if c == '"' {
      quoted = !quoted;
      name.clear();
    } else if quoted {
      continue;
    } else if c.is_alphanumeric() || c == '_' || c == '.' {
      name.push(c.to_ascii_uppercase());
    } else {
      if c == '(' {
        match name.as_str() {
          "TODAY" => return Some(Today::Today),
          "NOW" => return Some(Today::Now),
          _ => {}
        }
      }
      name.clear();
    }
  }
  None
}

#[cfg(test)]
mod tests;
