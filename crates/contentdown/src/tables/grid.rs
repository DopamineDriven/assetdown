//! Tables found by the lines a page draws. Lines up the page that stand beside each other
//! are the sides of columns; the lines across the page that span them mark off rows.
//!
//! A cell is the words of a line between two lines up the page. Between two lines across
//! the page, the lines of text are one row where no more than one of them holds a number (a
//! grid that rules off every row, whose cells may wrap); where more do, the page rules off
//! only its heading or its foot, and each line is a row, as in a table found by alignment.

use super::build::{CellPieces, Draft, carries_on, finish, is_number};
use super::lines::{CutLine, Piece, size_of};
use super::{Table, TableSource, WORDS_ONLY_ROWS, WRAP_GAP_EM};
use crate::invoice::amounts::Separator;
use crate::layout::{PageLayout, Ruling};

/// Two lines meet, and two stand at one place, within this many points: what is left
/// between a line's end and the line it runs up to.
const REACH: f64 = 1.5;

/// Lines up the page are sides of one table's columns when each shares at least this much
/// of the shorter one's length with another.
const SHARED: f64 = 0.5;

/// A line across the page marks off rows when it spans at least this much of the table's
/// width.
const SPANNED: f64 = 0.8;

/// What the lines of a page frame: the sides of the columns, from the left, and the lines
/// across that mark off rows, from the top.
struct Frame {
  sides: Vec<f64>,
  rules: Vec<f64>,
  y0: f64,
  y1: f64,
}

/// Values a reach apart or less taken as one, in rising order.
fn distinct(mut values: Vec<f64>) -> Vec<f64> {
  values.sort_by(f64::total_cmp);
  values.dedup_by(|next, kept| *next - *kept <= REACH);
  values
}

/// The frames the rulings of a page make.
fn frames(rulings: &[Ruling]) -> Vec<Frame> {
  let (across, up): (Vec<&Ruling>, Vec<&Ruling>) = rulings.iter().partition(|r| r.runs_across());
  // Lines up the page in groups: each shares enough of its length with another of its group.
  let mut group: Vec<usize> = (0..up.len()).collect();
  let beside = |a: &Ruling, b: &Ruling| {
    let shared = a.y1.min(b.y1) - a.y0.max(b.y0);
    shared >= SHARED * a.length().min(b.length())
  };
  for a in 0..up.len() {
    for b in a + 1..up.len() {
      if beside(up[a], up[b]) {
        let (from, to) = (group[b], group[a]);
        for g in group.iter_mut().filter(|g| **g == from) {
          *g = to;
        }
      }
    }
  }
  let mut names = group.clone();
  names.sort_unstable();
  names.dedup();
  names
    .into_iter()
    .filter_map(|name| {
      let members: Vec<&Ruling> = (0..up.len())
        .filter(|&at| group[at] == name)
        .map(|at| up[at])
        .collect();
      let xs = distinct(members.iter().map(|r| r.x0).collect());
      let (mut y0, mut y1) = (
        members.iter().map(|r| r.y0).fold(f64::MAX, f64::min),
        members.iter().map(|r| r.y1).fold(f64::MIN, f64::max),
      );
      let (first, last) = (*xs.first()?, *xs.last()?);
      // The lines across that cross it: the table is as wide as they reach.
      let crossing: Vec<&&Ruling> = across
        .iter()
        .filter(|r| r.y0 >= y0 - REACH && r.y0 <= y1 + REACH && r.x0 < last && first < r.x1)
        .collect();
      let left = crossing.iter().map(|r| r.x0).fold(first, f64::min);
      let right = crossing.iter().map(|r| r.x1).fold(last, f64::max);
      let mut sides = vec![left];
      sides.extend(xs);
      sides.push(right);
      let sides = distinct(sides);
      let rules: Vec<f64> = distinct(
        crossing
          .iter()
          .filter(|r| r.length() >= SPANNED * (right - left))
          .map(|r| r.y0)
          .collect(),
      )
      .into_iter()
      .rev()
      .collect();
      y0 = rules.last().map_or(y0, |&rule| y0.min(rule));
      y1 = rules.first().map_or(y1, |&rule| y1.max(rule));
      (sides.len() >= 3).then_some(Frame {
        sides,
        rules,
        y0,
        y1,
      })
    })
    .collect()
}

/// The lines of text inside a frame, from the top, each cut at the frame's sides: a piece
/// for each column the line has words in, with the column beside it.
fn lines_within(page: &PageLayout, frame: &Frame, taken: &[usize]) -> Vec<(CutLine, Vec<usize>)> {
  let (left, right) = (frame.sides[0], frame.sides[frame.sides.len() - 1]);
  let mut out: Vec<(CutLine, Vec<usize>)> = Vec::new();
  for (at, line) in page.lines.iter().enumerate() {
    let middle = (line.y0 + line.y1) / 2.0;
    if taken.contains(&at) || middle < frame.y0 || middle > frame.y1 {
      continue;
    }
    let first = line.first_word as usize;
    let Some(words) = page.words.get(first..first + line.word_count as usize) else {
      continue;
    };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut columns: Vec<usize> = Vec::new();
    let mut inside: Vec<usize> = Vec::new();
    for (word, index) in words.iter().zip(first..) {
      let x = (word.x0 + word.x1) / 2.0;
      if x < left || x > right {
        continue;
      }
      // The column whose sides the word's middle lies between.
      let column = frame.sides[1..frame.sides.len() - 1]
        .iter()
        .filter(|side| **side <= x)
        .count();
      inside.push(index);
      match (pieces.last_mut(), columns.last()) {
        (Some(piece), Some(&last))
          if last == column && piece.words.last() == Some(&(index - 1)) =>
        {
          let grown = Piece::of(page, at, [piece.words.as_slice(), &[index]].concat());
          *piece = grown;
        }
        _ => {
          pieces.push(Piece::of(page, at, vec![index]));
          columns.push(column);
        }
      }
    }
    if !pieces.is_empty() {
      out.push((CutLine::of(at, pieces, size_of(page, &inside)), columns));
    }
  }
  out.sort_by(|a, b| b.0.y1.total_cmp(&a.0.y1));
  out
}

/// The rows of a frame. See the top of this file for how the lines across decide them.
fn rows_of(
  page: &PageLayout,
  separator: Separator,
  frame: &Frame,
  lines: &[(CutLine, Vec<usize>)],
) -> Vec<Vec<CellPieces>> {
  let width = frame.sides.len() - 1;
  // Which stretch between two rules a line lies in: how many rules are above its middle.
  let band = |line: &CutLine| {
    let middle = (line.y0 + line.y1) / 2.0;
    frame.rules.iter().filter(|rule| **rule > middle).count()
  };
  let mut rows: Vec<Vec<CellPieces>> = Vec::new();
  let mut at = 0;
  while at < lines.len() {
    let this = band(&lines[at].0);
    let end = (at..lines.len())
      .find(|&next| band(&lines[next].0) != this)
      .unwrap_or(lines.len());
    let within = &lines[at..end];
    let numbered = within
      .iter()
      .filter(|(line, _)| line.pieces.iter().any(|p| p.is_number(page, separator)))
      .count();
    if numbered <= 1 {
      // One row, whatever it takes in lines.
      let mut row: Vec<CellPieces> = vec![Vec::new(); width];
      for (line, columns) in within {
        for (piece, &column) in line.pieces.iter().zip(columns) {
          row[column].push(piece.clone());
        }
      }
      rows.push(row);
    } else {
      let mut foot = f64::MAX;
      for (line, columns) in within {
        let near = foot - line.y1 <= WRAP_GAP_EM * line.size;
        foot = line.y0;
        if let ([piece], [column]) = (line.pieces.as_slice(), columns.as_slice())
          && carries_on(page, separator, &rows, *column, piece, near)
          && let Some(last) = rows.last_mut()
        {
          last[*column].push(piece.clone());
          continue;
        }
        let mut row: Vec<CellPieces> = vec![Vec::new(); width];
        for (piece, &column) in line.pieces.iter().zip(columns) {
          row[column].push(piece.clone());
        }
        rows.push(row);
      }
    }
    at = end;
  }
  rows
}

/// The tables of a page that its rulings frame, and the lines of text they take. A frame
/// with fewer than two rows in it is no table (a box round a heading row, say), and its
/// lines are left for the reading by alignment.
pub(super) fn tables(page: &PageLayout, separator: Separator) -> (Vec<Table>, Vec<usize>) {
  let mut found: Vec<Table> = Vec::new();
  let mut taken: Vec<usize> = Vec::new();
  for frame in frames(&page.rulings) {
    let lines = lines_within(page, &frame, &taken);
    let rows = rows_of(page, separator, &frame, &lines);
    let filled = (0..frame.sides.len() - 1)
      .filter(|&column| rows.iter().any(|row| !row[column].is_empty()))
      .count();
    let numbered = rows
      .iter()
      .any(|row| row.iter().any(|cell| is_number(page, separator, cell)));
    if rows.len() < 2 || filled < 2 || !numbered && rows.len() < WORDS_ONLY_ROWS {
      continue;
    }
    let draft = Draft {
      source: TableSource::Grid,
      columns: frame
        .sides
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect(),
      rows,
      frame: Some([
        frame.sides[0],
        frame.y0,
        frame.sides[frame.sides.len() - 1],
        frame.y1,
      ]),
    };
    if let Some(table) = finish(page, separator, draft) {
      taken.extend(lines.iter().map(|(line, _)| line.line));
      found.push(table);
    }
  }
  (found, taken)
}
