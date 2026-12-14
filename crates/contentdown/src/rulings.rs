//! The straight lines a page draws. A writer seldom draws a table's rule as one line: it draws
//! a piece for each cell, or a box for each, or the same line twice. Here the pieces become the
//! lines a reader of the page sees.

use crate::layout::Ruling;

/// Two pieces that run the same way are one line when their lines lie within this many points
/// of each other and they overlap, or the one ends within this many points of where the other
/// begins.
pub const RULING_JOIN: f64 = 1.0;

impl Ruling {
  /// A line across the page at `y`, between `x0` and `x1` in either order.
  pub fn across(y: f64, x0: f64, x1: f64) -> Ruling {
    Ruling {
      x0: x0.min(x1),
      y0: y,
      x1: x0.max(x1),
      y1: y,
    }
  }

  /// A line up the page at `x`, between `y0` and `y1` in either order.
  pub fn up(x: f64, y0: f64, y1: f64) -> Ruling {
    Ruling {
      x0: x,
      y0: y0.min(y1),
      x1: x,
      y1: y0.max(y1),
    }
  }

  /// Whether it runs across the page. One that does not runs up it.
  pub fn runs_across(&self) -> bool {
    self.y0 == self.y1
  }

  /// How long it is, in points.
  pub fn length(&self) -> f64 {
    (self.x1 - self.x0) + (self.y1 - self.y0)
  }
}

/// A piece by where its line lies and where along it the piece begins and ends.
#[derive(Clone, Copy)]
struct Piece {
  at: f64,
  from: f64,
  to: f64,
}

/// The pieces that run one way, joined: each line lies where its longest piece does.
fn joined(mut pieces: Vec<Piece>) -> Vec<Piece> {
  pieces.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.from.total_cmp(&b.from)));
  let mut out: Vec<Piece> = Vec::new();
  let mut rest = pieces.as_slice();
  while let Some(first) = rest.first() {
    // Those whose lines lie within reach of the first of them.
    let near = rest
      .iter()
      .take_while(|piece| piece.at - first.at <= RULING_JOIN)
      .count();
    let (together, after) = rest.split_at(near);
    rest = after;
    let mut along: Vec<Piece> = together.to_vec();
    along.sort_by(|a, b| a.from.total_cmp(&b.from));
    // (the line so far, the length of the longest piece in it)
    let mut run: Option<(Piece, f64)> = None;
    for piece in along {
      run = Some(match run {
        Some((line, longest)) if piece.from <= line.to + RULING_JOIN => {
          let length = piece.to - piece.from;
          let at = if length > longest { piece.at } else { line.at };
          (
            Piece {
              at,
              from: line.from,
              to: line.to.max(piece.to),
            },
            longest.max(length),
          )
        }
        ended => {
          out.extend(ended.map(|(line, _)| line));
          (piece, piece.to - piece.from)
        }
      });
    }
    out.extend(run.map(|(line, _)| line));
  }
  out
}

/// The lines these pieces make: pieces that run on from each other, overlap, or are the same
/// line drawn again become one line. Those that run across the page come first, from the top
/// of the page down and then from the left; then those that run up it, from the left and then
/// from the top down.
pub fn join_rulings(rulings: Vec<Ruling>) -> Vec<Ruling> {
  let (across, up): (Vec<Ruling>, Vec<Ruling>) = rulings.into_iter().partition(Ruling::runs_across);
  let mut across: Vec<Ruling> = joined(
    across
      .iter()
      .map(|r| Piece {
        at: r.y0,
        from: r.x0,
        to: r.x1,
      })
      .collect(),
  )
  .into_iter()
  .map(|piece| Ruling::across(piece.at, piece.from, piece.to))
  .collect();
  let mut up: Vec<Ruling> = joined(
    up.iter()
      .map(|r| Piece {
        at: r.x0,
        from: r.y0,
        to: r.y1,
      })
      .collect(),
  )
  .into_iter()
  .map(|piece| Ruling::up(piece.at, piece.from, piece.to))
  .collect();
  across.sort_by(|a, b| b.y0.total_cmp(&a.y0).then(a.x0.total_cmp(&b.x0)));
  up.sort_by(|a, b| a.x0.total_cmp(&b.x0).then(b.y1.total_cmp(&a.y1)));
  across.extend(up);
  across
}

#[cfg(test)]
mod tests;
