//! Tables found by how the cells of a page's lines stand over each other, on a page that draws
//! no lines up it, or outside the grids of one that does.
//!
//! A line is cut into cells at its wide gaps. A table begins at a line of two cells or more,
//! and takes each line after it whose cells stand over its columns, none of them over two. A
//! line that fills one column carries on the row above it or is a row with one cell; a line
//! that lies across two columns, or far below the last, ends the table.

use super::build::{CellPieces, Draft, carries_on, finish};
use super::lines::{CutLine, Piece, cut_at_gaps};
use super::{Table, TableSource};
use crate::invoice::amounts::Separator;
use crate::layout::PageLayout;

/// The fewest lines of two cells or more that make a table: a heading row and one row, or
/// two rows.
pub const MIN_ROWS: usize = 2;

/// A line further below the last line of a table than this many ems of its type is not a
/// line of that table.
pub const ROW_GAP_EM: f64 = 3.0;

/// A line that carries on the row above it (a description that wraps, an amount printed a
/// line below) lies no further below it than this many ems of its type.
pub const WRAP_GAP_EM: f64 = 1.0;

/// A table with no number anywhere in it has at least this many lines of two cells or more:
/// two lines of words side by side are two lines of words.
pub const WORDS_ONLY_ROWS: usize = 3;

/// A cell stands over a column when they share more than this many points across the page:
/// two that only touch do not.
const TOUCH: f64 = 1.0;

/// The columns a piece stands over.
fn stood_over(columns: &[(f64, f64)], piece: &Piece) -> Vec<usize> {
  columns
    .iter()
    .enumerate()
    .filter(|(_, column)| piece.x1.min(column.1) - piece.x0.max(column.0) > TOUCH)
    .map(|(at, _)| at)
    .collect()
}

/// A piece that lies over two columns or more, cut where the columns part it: a cell that
/// runs up to the next one, with no gap wide enough to cut the line at. Each of its words is
/// over one column at most. Words over none belong to its first cell, which may run on past
/// where its column has reached so far; once a word is over the next column, every word
/// after it is over a column too. None where a word lies over none after the first cell:
/// words that lie between the columns are a line of prose, not cells. A word that lies over
/// two columns stays in its piece, and the piece is then over two, which no cell is.
fn cut_at_columns(page: &PageLayout, columns: &[(f64, f64)], piece: &Piece) -> Option<Vec<Piece>> {
  let mut cut: Vec<Vec<usize>> = Vec::new();
  let mut under: Option<usize> = None;
  for &word in &piece.words {
    let one = Piece::of(page, piece.line, vec![word]);
    match (stood_over(columns, &one).as_slice(), under) {
      ([column], Some(last)) if *column > last => {
        cut.push(vec![word]);
        under = Some(*column);
      }
      ([], Some(_)) if cut.len() > 1 => return None,
      (hit, _) => {
        under = under.or(hit.first().copied());
        match cut.last_mut() {
          Some(words) => words.push(word),
          None => cut.push(vec![word]),
        }
      }
    }
  }
  Some(
    cut
      .into_iter()
      .map(|words| Piece::of(page, piece.line, words))
      .collect(),
  )
}

/// A table as it grows down the page.
struct Block {
  draft: Draft,
  /// How many of its lines have two cells or more.
  strong: usize,
  /// The foot of its last line.
  foot: f64,
}

impl Block {
  fn begun_at(line: &CutLine) -> Block {
    Block {
      draft: Draft {
        source: TableSource::Alignment,
        columns: line.pieces.iter().map(|p| (p.x0, p.x1)).collect(),
        rows: vec![line.pieces.iter().map(|p| vec![p.clone()]).collect()],
        frame: None,
      },
      strong: 1,
      foot: line.y0,
    }
  }

  /// A new row of these pieces, each in the column it stands over. A piece over no column
  /// makes one first, in its place from the left.
  fn add_row(&mut self, pieces: &[Piece]) {
    for piece in pieces {
      if stood_over(&self.draft.columns, piece).is_empty() {
        let at = self
          .draft
          .columns
          .iter()
          .filter(|column| column.0 < piece.x0)
          .count();
        self.draft.columns.insert(at, (piece.x0, piece.x1));
        for earlier in self.draft.rows.iter_mut() {
          earlier.insert(at, Vec::new());
        }
      }
    }
    let mut row: Vec<CellPieces> = vec![Vec::new(); self.draft.columns.len()];
    for piece in pieces {
      if let Some(&column) = stood_over(&self.draft.columns, piece).first() {
        self.widen(column, piece);
        row[column].push(piece.clone());
      }
    }
    self.draft.rows.push(row);
  }

  fn widen(&mut self, column: usize, piece: &Piece) {
    let (x0, x1) = self.draft.columns[column];
    self.draft.columns[column] = (x0.min(piece.x0), x1.max(piece.x1));
  }

  /// Takes a line into the table if it is one of its lines, and says whether it did.
  fn take(&mut self, page: &PageLayout, separator: Separator, line: &CutLine) -> bool {
    if self.foot - line.y1 > ROW_GAP_EM * line.size {
      return false;
    }
    // A cell that runs up to the next is cut where the table's columns part it.
    let mut pieces: Vec<Piece> = Vec::new();
    for piece in &line.pieces {
      if stood_over(&self.draft.columns, piece).len() > 1 {
        let Some(cut) = cut_at_columns(page, &self.draft.columns, piece) else {
          return false;
        };
        pieces.extend(cut);
      } else {
        pieces.push(piece.clone());
      }
    }
    let over: Vec<Vec<usize>> = pieces
      .iter()
      .map(|piece| stood_over(&self.draft.columns, piece))
      .collect();
    if over.iter().any(|hit| hit.len() > 1) {
      return false;
    }
    // Two cells of one line over one column: the line is cut finer than the table, and is not
    // one of its lines. A table that begins at it has its columns.
    let mut columns: Vec<usize> = over.iter().filter_map(|hit| hit.first().copied()).collect();
    let cells = columns.len();
    columns.sort_unstable();
    columns.dedup();
    if columns.len() < cells {
      return false;
    }
    if let [piece] = pieces.as_slice() {
      let Some(&column) = over[0].first() else {
        return false;
      };
      let near = self.foot - line.y1 <= WRAP_GAP_EM * line.size;
      if carries_on(page, separator, &self.draft.rows, column, piece, near) {
        self.widen(column, piece);
        if let Some(last) = self.draft.rows.last_mut() {
          last[column].push(piece.clone());
        }
      } else {
        self.add_row(&pieces);
      }
    } else {
      if columns.len() < 2 {
        return false;
      }
      self.add_row(&pieces);
      self.strong += 1;
    }
    self.foot = line.y0;
    true
  }
}

/// The line over a table as its heading row, where its words stand over the table's
/// columns though its own gaps are too narrow to cut it at them: every word over one column
/// and no more, none of them a number, and words over two of the columns at least.
fn heading_above(
  page: &PageLayout,
  separator: Separator,
  block: &Block,
  above: &CutLine,
) -> Option<Vec<CellPieces>> {
  let top = block.draft.rows.first()?.iter().flatten().map(|p| p.y1);
  if above.y0 - top.fold(f64::MIN, f64::max) > ROW_GAP_EM * above.size {
    return None;
  }
  let columns = &block.draft.columns;
  let mut row: Vec<CellPieces> = vec![Vec::new(); columns.len()];
  for &word in above.pieces.iter().flat_map(|piece| &piece.words) {
    let one = Piece::of(page, above.line, vec![word]);
    if one.is_number(page, separator) {
      return None;
    }
    match stood_over(columns, &one).as_slice() {
      [] => return None,
      [column] => match row[*column].last_mut() {
        // Words that follow one another over one column are one piece.
        Some(piece) if piece.words.last() == Some(&(word - 1)) => {
          piece.x1 = piece.x1.max(one.x1);
          piece.y0 = piece.y0.min(one.y0);
          piece.y1 = piece.y1.max(one.y1);
          piece.words.push(word);
        }
        _ => row[*column].push(one),
      },
      _ => return None,
    }
  }
  let headed = row.iter().filter(|cell| !cell.is_empty()).count();
  (headed >= 2).then_some(row)
}

/// The tables of a page found by alignment, among the lines that no grid has taken.
pub(super) fn tables(page: &PageLayout, separator: Separator, taken: &[usize]) -> Vec<Table> {
  let lines = cut_at_gaps(page, taken);
  // Each block with the place, among the lines, of the line it began at.
  let mut blocks: Vec<(Block, usize)> = Vec::new();
  let mut growing: Option<(Block, usize)> = None;
  for (at, line) in lines.iter().enumerate() {
    if let Some((block, _)) = growing.as_mut()
      && block.take(page, separator, line)
    {
      continue;
    }
    blocks.extend(growing.take());
    // A line of one cell begins nothing: a table that began at one would be dropped later.
    if line.pieces.len() >= 2 {
      growing = Some((Block::begun_at(line), at));
    }
  }
  blocks.extend(growing);
  blocks
    .into_iter()
    .filter(|(block, _)| {
      let numbered = block
        .draft
        .rows
        .iter()
        .any(|row| super::build::holds_a_number(page, separator, row));
      block.strong >= if numbered { MIN_ROWS } else { WORDS_ONLY_ROWS }
    })
    .filter_map(|(mut block, began)| {
      let headed = block
        .draft
        .rows
        .first()
        .is_some_and(|row| !super::build::holds_a_number(page, separator, row));
      if !headed
        && let Some(above) = began.checked_sub(1).map(|at| &lines[at])
        && let Some(row) = heading_above(page, separator, &block, above)
      {
        block.draft.rows.insert(0, row);
      }
      finish(page, separator, block.draft)
    })
    .collect()
}
