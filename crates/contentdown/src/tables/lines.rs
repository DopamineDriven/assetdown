//! The lines of a page cut into the pieces cells are made of: at the wide gaps of a line, or at
//! the lines a page draws up it.

use crate::invoice::amounts::{Separator, parse_amount};
use crate::invoice::segments::segments;
use crate::layout::PageLayout;

/// Words of one line that stand together: a cell, or a part of one.
#[derive(Debug, Clone)]
pub(super) struct Piece {
  /// The line, by its index in the page's lines.
  pub line: usize,
  /// The words, by their indexes in the page's words, from the left.
  pub words: Vec<usize>,
  pub x0: f64,
  pub x1: f64,
  pub y0: f64,
  pub y1: f64,
}

impl Piece {
  pub fn of(page: &PageLayout, line: usize, words: Vec<usize>) -> Piece {
    let boxes = words.iter().map(|&at| &page.words[at]);
    Piece {
      line,
      x0: boxes.clone().map(|w| w.x0).fold(f64::MAX, f64::min),
      x1: boxes.clone().map(|w| w.x1).fold(f64::MIN, f64::max),
      y0: boxes.clone().map(|w| w.y0).fold(f64::MAX, f64::min),
      y1: boxes.map(|w| w.y1).fold(f64::MIN, f64::max),
      words,
    }
  }

  pub fn text(&self, page: &PageLayout) -> String {
    self
      .words
      .iter()
      .map(|&at| page.words[at].text.as_str())
      .collect::<Vec<_>>()
      .join(" ")
  }

  pub fn is_number(&self, page: &PageLayout, separator: Separator) -> bool {
    parse_amount(&self.text(page), separator).is_some()
  }
}

/// One line of a page, cut into pieces.
#[derive(Debug, Clone)]
pub(super) struct CutLine {
  pub line: usize,
  pub pieces: Vec<Piece>,
  /// The size of its type, in points.
  pub size: f64,
  pub y0: f64,
  pub y1: f64,
}

impl CutLine {
  pub fn of(line: usize, pieces: Vec<Piece>, size: f64) -> CutLine {
    CutLine {
      line,
      y0: pieces.iter().map(|p| p.y0).fold(f64::MAX, f64::min),
      y1: pieces.iter().map(|p| p.y1).fold(f64::MIN, f64::max),
      pieces,
      size,
    }
  }
}

/// The size of a line's type: the middle one of its words' sizes, and the height of a word
/// that gives none.
pub(super) fn size_of(page: &PageLayout, words: &[usize]) -> f64 {
  let mut sizes: Vec<f64> = words
    .iter()
    .map(|&at| {
      let word = &page.words[at];
      word
        .font_size
        .filter(|size| *size > 0.0)
        .unwrap_or((word.y1 - word.y0).max(1.0))
    })
    .collect();
  sizes.sort_by(f64::total_cmp);
  sizes.get(sizes.len() / 2).copied().unwrap_or(1.0)
}

/// The lines of a page from the top down, each cut where a gap between two of its words is
/// wide (the cut the invoice reader makes). The lines in `taken` are left out.
pub(super) fn cut_at_gaps(page: &PageLayout, taken: &[usize]) -> Vec<CutLine> {
  let mut lines: Vec<CutLine> = Vec::new();
  for segment in segments(page, 0) {
    let line = segment.line as usize;
    if taken.contains(&line) {
      continue;
    }
    let piece = Piece::of(page, line, segment.words);
    match lines.last_mut() {
      Some(last) if last.line == line => {
        last.y0 = last.y0.min(piece.y0);
        last.y1 = last.y1.max(piece.y1);
        last.pieces.push(piece);
      }
      _ => {
        let words = page.lines[line].first_word as usize;
        let count = page.lines[line].word_count as usize;
        let size = size_of(page, &(words..words + count).collect::<Vec<_>>());
        lines.push(CutLine::of(line, vec![piece], size));
      }
    }
  }
  from_the_top(&mut lines);
  lines
}

/// Lines in the order they are read down the page: by their tops, the higher first.
pub(super) fn from_the_top(lines: &mut [CutLine]) {
  lines.sort_by(|a, b| b.y1.total_cmp(&a.y1));
}
