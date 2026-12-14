//! Tables on a page: the columns, heading cells, and rows of cells that its words make, read
//! from where the words stand and from the lines the page draws.
//!
//! Nothing here knows what a table is about. A page that draws lines up it has its columns
//! between those lines (`grid`); any other page has them where the cells of its lines stand
//! over each other (`align`). A cell that reads as a number is parsed once (`number`), and a
//! table whose columns stand where an earlier table's do says which table it carries on.
//!
//! The numbers the reading turns on are named where they are used: [`MIN_ROWS`],
//! [`WORDS_ONLY_ROWS`], [`ROW_GAP_EM`], [`WRAP_GAP_EM`], [`EDGE_TIGHT_EM`], and
//! [`EDGE_LOOSE_EM`].

mod align;
mod build;
mod grid;
mod lines;
mod number;

use crate::layout::PageLayout;

pub use align::{MIN_ROWS, ROW_GAP_EM, WORDS_ONLY_ROWS, WRAP_GAP_EM};
pub use build::{EDGE_LOOSE_EM, EDGE_TIGHT_EM};
pub use number::{DecimalMark, TableNumber};

/// What a table's columns were found by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableSource {
  /// The lines the page draws up it.
  Grid,
  /// How the cells of its lines stand over each other.
  Alignment,
}

/// The edge the cells of a column share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnAlignment {
  Left,
  Right,
  Center,
  /// No edge, and no middle, that its cells share.
  Mixed,
}

/// What most cells of a column hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
  Text,
  /// More than half of the cells that hold anything read as numbers.
  Number,
}

/// One column of a table: where it lies across the page, and what its cells are like.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumn {
  pub x0: f64,
  pub x1: f64,
  pub alignment: ColumnAlignment,
  pub kind: ColumnKind,
}

/// Where a part of a cell's text is in the page's lines: the line, by its index in
/// `PageLayout.lines`, and the stretch of that line's text, counted the way a JavaScript
/// string is (UTF-16 code units), from `start` up to and not including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSpan {
  pub line: u32,
  pub start: u32,
  pub end: u32,
}

/// One cell: its text, the number it reads as where it reads as one, and where it came from.
/// A cell with nothing in it has an empty text and no words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableCell {
  /// The cell's words, a space between each two. The lines of a cell that wraps are joined
  /// the same way.
  pub text: String,
  pub number: Option<TableNumber>,
  /// The cell's words, by their indexes in `PageLayout.words`.
  pub words: Vec<u32>,
  /// The stretch of each line the cell takes its text from, in reading order.
  pub spans: Vec<CellSpan>,
}

/// Which table another carries on: the page it is on, by the page's number and by the page's
/// place among the pages read (the two differ where pages were left out, or where a number
/// repeats), and its place among that page's tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableLink {
  pub page: u32,
  pub position: u32,
  pub table: u32,
}

/// One table of a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
  /// The box its cells lie in, in the frame of the page's words.
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
  pub source: TableSource,
  /// Its columns, from the left.
  pub columns: Vec<TableColumn>,
  /// The cell of the heading row that stands over each column, in the order of the columns.
  /// Empty when the table has no heading row.
  pub heading: Vec<TableCell>,
  /// Its rows, from the top, each with one cell for each column.
  pub rows: Vec<Vec<TableCell>>,
  /// The table this one carries on: the nearest before it, on its page or on the page before,
  /// whose columns stand where its own do.
  pub continues: Option<TableLink>,
}

/// The tables of one page.
#[derive(Debug, Clone, PartialEq)]
pub struct PageTables {
  /// The page's number, as its layout gives it.
  pub page: u32,
  pub tables: Vec<Table>,
}

/// Whether two tables' columns stand at the same places: as many columns, each overlapping
/// the one in its place and no other. A column that runs under its neighbor's place as well
/// is a column of another table: a block of labels and their values over a table of two
/// columns is not that table's beginning.
fn same_places(a: &Table, b: &Table) -> bool {
  let overlap = |p: &TableColumn, q: &TableColumn| p.x0 < q.x1 && q.x0 < p.x1;
  a.columns.len() == b.columns.len()
    && a.columns.iter().enumerate().all(|(i, p)| {
      b.columns
        .iter()
        .enumerate()
        .all(|(j, q)| overlap(p, q) == (i == j))
    })
}

/// The tables of each page, in the order of the pages. A table is linked to the one it
/// carries on where there is one.
pub fn tables(pages: &[PageLayout]) -> Vec<PageTables> {
  read(&pages.iter().collect::<Vec<_>>())
}

/// [`tables`], of pages chosen from among others: the page before a page is the one before
/// it here.
pub(crate) fn read(pages: &[&PageLayout]) -> Vec<PageTables> {
  let mut out: Vec<PageTables> = pages
    .iter()
    .map(|page| {
      let separator = number::separator_of(page);
      let (mut found, taken) = grid::tables(page, separator);
      found.extend(align::tables(page, separator, &taken));
      // From the top of the page down, and then from the left.
      found.sort_by(|a, b| b.y1.total_cmp(&a.y1).then(a.x0.total_cmp(&b.x0)));
      PageTables {
        page: page.page,
        tables: found,
      }
    })
    .collect();
  for at in 0..out.len() {
    for table in 0..out[at].tables.len() {
      let on_this_page = (0..table).rev().map(|earlier| (at, earlier));
      let on_the_page_before = at.checked_sub(1).into_iter().flat_map(|before| {
        (0..out[before].tables.len())
          .rev()
          .map(move |t| (before, t))
      });
      let link = on_this_page
        .chain(on_the_page_before)
        .find(|&(page, earlier)| same_places(&out[page].tables[earlier], &out[at].tables[table]))
        .map(|(page, earlier)| TableLink {
          page: out[page].page,
          position: page as u32,
          table: earlier as u32,
        });
      out[at].tables[table].continues = link;
    }
  }
  out
}

#[cfg(test)]
mod tests;
