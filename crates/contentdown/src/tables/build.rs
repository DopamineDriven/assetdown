//! A table from its draft: the columns found and the pieces of each row's cells. The same for
//! a table found by a grid and for one found by alignment: the heading row is told from the
//! rows, each cell is given its text, its number, and where it came from, and each column what
//! its cells are like.

use super::lines::{Piece, size_of};
use super::number;
use super::{CellSpan, ColumnAlignment, ColumnKind, Table, TableCell, TableColumn, TableSource};
use crate::invoice::amounts::Separator;
use crate::layout::PageLayout;

/// The cells of a column are all as wide as each other when their left edges, and their
/// right edges, lie within this many ems of each other.
pub const EDGE_TIGHT_EM: f64 = 0.2;

/// The edges, or the middles, of a column's cells line up when they lie within this many
/// ems of each other: figures set flush, centered, or set by hand.
pub const EDGE_LOOSE_EM: f64 = 0.6;

/// The pieces of one cell, in reading order. A cell with nothing in it has none.
pub(super) type CellPieces = Vec<Piece>;

/// A table being found.
pub(super) struct Draft {
  pub source: TableSource,
  /// Where each column lies across the page, from the left.
  pub columns: Vec<(f64, f64)>,
  /// The rows from the top, each with the pieces of its cell in every column.
  pub rows: Vec<Vec<CellPieces>>,
  /// The box the page draws round it, where it draws one.
  pub frame: Option<[f64; 4]>,
}

pub(super) fn text_of(page: &PageLayout, cell: &[Piece]) -> String {
  cell
    .iter()
    .map(|piece| piece.text(page))
    .collect::<Vec<_>>()
    .join(" ")
}

pub(super) fn is_number(page: &PageLayout, separator: Separator, cell: &[Piece]) -> bool {
  !cell.is_empty() && number::read(&text_of(page, cell), separator).is_some()
}

/// Whether a row holds a number in any of its cells.
pub(super) fn holds_a_number(page: &PageLayout, separator: Separator, row: &[CellPieces]) -> bool {
  row.iter().any(|cell| is_number(page, separator, cell))
}

/// How long a text is as a JavaScript string counts it.
fn units(text: &str) -> u32 {
  text.encode_utf16().count() as u32
}

/// Where a piece's text is in its line's text: a line's text is its words with a space
/// between each two, and a piece is words that follow one another in it.
fn span_of(page: &PageLayout, piece: &Piece) -> Option<CellSpan> {
  let line = page.lines.get(piece.line)?;
  let first = *piece.words.first()?;
  let before = (line.first_word as usize..first).map(|at| units(&page.words[at].text) + 1);
  let start: u32 = before.sum();
  let within: u32 = piece
    .words
    .iter()
    .map(|&at| units(&page.words[at].text))
    .sum();
  Some(CellSpan {
    line: piece.line as u32,
    start,
    end: start + within + piece.words.len().saturating_sub(1) as u32,
  })
}

fn cell_of(page: &PageLayout, separator: Separator, pieces: &[Piece]) -> TableCell {
  let text = text_of(page, pieces);
  TableCell {
    number: number::read(&text, separator),
    text,
    words: pieces
      .iter()
      .flat_map(|piece| piece.words.iter().map(|&at| at as u32))
      .collect(),
    spans: pieces
      .iter()
      .filter_map(|piece| span_of(page, piece))
      .collect(),
  }
}

/// How far apart the least and the greatest of these lie.
fn spread(values: impl Iterator<Item = f64> + Clone) -> f64 {
  values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
}

/// The edge the pieces of a column's cells share: the one of their right edges, their left
/// edges, and their middles that lie closest together, where those lie within the loose
/// measure of each other; right edges before left, and left before middles, where two lie as
/// close. A column whose cells are all as wide as each other shares both edges to within the
/// tight measure, and is taken as figures are set (to the right) or as words are (to the
/// left) by what it holds.
fn alignment_of(pieces: &[&Piece], kind: ColumnKind, size: f64) -> ColumnAlignment {
  if pieces.is_empty() {
    return ColumnAlignment::Mixed;
  }
  let left = spread(pieces.iter().map(|p| p.x0));
  let right = spread(pieces.iter().map(|p| p.x1));
  let middle = spread(pieces.iter().map(|p| (p.x0 + p.x1) / 2.0));
  let (tight, loose) = (EDGE_TIGHT_EM * size, EDGE_LOOSE_EM * size);
  if left <= tight && right <= tight {
    return match kind {
      ColumnKind::Number => ColumnAlignment::Right,
      ColumnKind::Text => ColumnAlignment::Left,
    };
  }
  if right <= loose && right <= left && right <= middle {
    ColumnAlignment::Right
  } else if left <= loose && left <= middle {
    ColumnAlignment::Left
  } else if middle <= loose {
    ColumnAlignment::Center
  } else {
    ColumnAlignment::Mixed
  }
}

/// What most of the cells of a column hold, among these rows: numbers, where more than half
/// of the cells that hold anything read as one.
fn kind_of(
  page: &PageLayout,
  separator: Separator,
  rows: &[Vec<CellPieces>],
  column: usize,
) -> ColumnKind {
  let cells = rows
    .iter()
    .map(|row| &row[column])
    .filter(|c| !c.is_empty());
  let held = cells.clone().count();
  let numbers = cells
    .filter(|cell| is_number(page, separator, cell))
    .count();
  if numbers * 2 > held {
    ColumnKind::Number
  } else {
    ColumnKind::Text
  }
}

/// The table a draft makes, or none where it is left with no row.
///
/// The first row is the heading row when it holds no number and the rows under it have a
/// column of numbers: words over figures. A block of words in two columns with a number
/// somewhere in it (a label and its value on each line) has no heading row. Rows at the foot
/// that hold a single cell are not rows of the table: a line of words under a table lies
/// under one of its columns as often as not.
pub(super) fn finish(page: &PageLayout, separator: Separator, draft: Draft) -> Option<Table> {
  let Draft {
    source,
    columns,
    mut rows,
    frame,
  } = draft;
  let filled = |row: &Vec<CellPieces>| row.iter().filter(|cell| !cell.is_empty()).count();
  while rows.last().is_some_and(|row| filled(row) <= 1) {
    rows.pop();
  }
  let figures_under = |rows: &[Vec<CellPieces>]| {
    (0..columns.len()).any(|at| kind_of(page, separator, rows, at) == ColumnKind::Number)
  };
  let heading =
    (rows.len() >= 2 && !holds_a_number(page, separator, &rows[0]) && figures_under(&rows[1..]))
      .then(|| rows.remove(0));
  if rows.is_empty() {
    return None;
  }
  let every_piece = || heading.iter().chain(&rows).flatten().flatten();
  let words: Vec<usize> = every_piece()
    .flat_map(|p| p.words.iter().copied())
    .collect();
  let size = size_of(page, &words);
  let columns: Vec<TableColumn> = columns
    .iter()
    .enumerate()
    .map(|(at, &(x0, x1))| {
      let kind = kind_of(page, separator, &rows, at);
      let pieces: Vec<&Piece> = rows.iter().flat_map(|row| row[at].iter()).collect();
      TableColumn {
        x0,
        x1,
        alignment: alignment_of(&pieces, kind, size),
        kind,
      }
    })
    .collect();
  let [x0, y0, x1, y1] = frame.unwrap_or([
    every_piece().map(|p| p.x0).fold(f64::MAX, f64::min),
    every_piece().map(|p| p.y0).fold(f64::MAX, f64::min),
    every_piece().map(|p| p.x1).fold(f64::MIN, f64::max),
    every_piece().map(|p| p.y1).fold(f64::MIN, f64::max),
  ]);
  let cells_of = |row: &Vec<CellPieces>| -> Vec<TableCell> {
    row
      .iter()
      .map(|cell| cell_of(page, separator, cell))
      .collect()
  };
  Some(Table {
    x0,
    y0,
    x1,
    y1,
    source,
    heading: heading.as_ref().map(cells_of).unwrap_or_default(),
    rows: rows.iter().map(cells_of).collect(),
    columns,
    continues: None,
  })
}

/// Whether a line that fills one column carries on the row above it, and is no row of its
/// own: a number under a cell the row leaves empty (an amount printed a line below its row),
/// or words under a cell of words (a description that wraps). Either follows the row closely.
/// Words carry on only a row that holds a number: a line of words under a row of nothing but
/// words (a heading row, a row that names what the rows under it are) is as likely a row.
pub(super) fn carries_on(
  page: &PageLayout,
  separator: Separator,
  rows: &[Vec<CellPieces>],
  column: usize,
  piece: &Piece,
  near: bool,
) -> bool {
  let Some(last) = rows.last() else {
    return false;
  };
  if !near {
    return false;
  }
  if piece.is_number(page, separator) {
    last[column].is_empty()
  } else {
    !last[column].is_empty()
      && !is_number(page, separator, &last[column])
      && holds_a_number(page, separator, last)
  }
}
