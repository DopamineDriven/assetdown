//! The straight lines a page draws: the path a content stream builds and paints (ISO 32000-1
//! §8.5), kept only for its pieces that run across the page or up it.
//!
//! A table's rule is drawn as a stroked line, as the outline of a box, or as a box a fraction
//! of a point deep and filled. Each is taken here as a piece of a ruling; `contentdown` joins
//! the pieces. Curves, slanted lines, and filled blocks (the shading behind a heading row) are
//! not rulings, and neither is a stroke broad enough to be a bar. Clipping is not followed: a
//! line drawn and then clipped away is still returned.

use contentdown::Ruling;

/// The broadest a ruling is, in points: a stroke broader than this, or a filled box deeper
/// than this both ways, is a block of ink and not a line. Nothing shorter than this is a line
/// either.
pub(crate) const RULING_THICKNESS: f64 = 3.0;

/// A line whose ends lie no further than this from one line across the page, or one line up
/// it, runs across or up: what rounding leaves in a line drawn straight.
const HAIR: f64 = 0.1;

type Point = (f64, f64);

/// One piece of a path: where it began, where it is now, and the straight pieces drawn.
struct Subpath {
  start: Point,
  at: Point,
  lines: Vec<[Point; 2]>,
  closed: bool,
}

impl Subpath {
  fn at(start: Point) -> Subpath {
    Subpath {
      start,
      at: start,
      lines: Vec::new(),
      closed: false,
    }
  }

  fn close(&mut self) {
    if !self.closed {
      if self.at != self.start {
        self.lines.push([self.at, self.start]);
      }
      self.at = self.start;
      self.closed = true;
    }
  }

  /// The box this subpath's straight pieces are the outline of, once closed: `[x0, y0, x1,
  /// y1]`. None for any other shape: a box has four sides, each along an edge of the box.
  fn outlined_box(&self) -> Option<[f64; 4]> {
    let mut sides = self.lines.clone();
    if !self.closed && self.at != self.start {
      sides.push([self.at, self.start]);
    }
    if sides.len() != 4 {
      return None;
    }
    let points = sides.iter().flatten();
    let x0 = points.clone().map(|p| p.0).fold(f64::MAX, f64::min);
    let x1 = points.clone().map(|p| p.0).fold(f64::MIN, f64::max);
    let y0 = points.clone().map(|p| p.1).fold(f64::MAX, f64::min);
    let y1 = points.map(|p| p.1).fold(f64::MIN, f64::max);
    // Each side lies along an edge of the box its points span.
    let on = |a: f64, b: f64, edge: f64| (a - edge).abs() <= HAIR && (b - edge).abs() <= HAIR;
    let along_an_edge = |[a, b]: &[Point; 2]| {
      on(a.0, b.0, x0) || on(a.0, b.0, x1) || on(a.1, b.1, y0) || on(a.1, b.1, y1)
    };
    sides.iter().all(along_an_edge).then_some([x0, y0, x1, y1])
  }
}

/// A straight piece as a ruling, where it runs across the page or up it.
fn ruling_of([a, b]: [Point; 2]) -> Option<Ruling> {
  let (across, up) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
  if up <= HAIR && across > up {
    Some(Ruling::across((a.1 + b.1) / 2.0, a.0, b.0))
  } else if across <= HAIR && up > across {
    Some(Ruling::up((a.0 + b.0) / 2.0, a.1, b.1))
  } else {
    None
  }
}

/// The path a content stream is building, in user space: each point is placed through the
/// matrix in force when it was given.
#[derive(Default)]
pub(crate) struct Path {
  subpaths: Vec<Subpath>,
}

impl Path {
  pub fn move_to(&mut self, to: Point) {
    self.subpaths.push(Subpath::at(to));
  }

  pub fn line_to(&mut self, to: Point) {
    if let Some(sub) = self.subpaths.last_mut() {
      sub.lines.push([sub.at, to]);
      sub.at = to;
    }
  }

  /// A curve that ends at `to`: the pen moves, and no straight piece is drawn.
  pub fn curve_to(&mut self, to: Point) {
    if let Some(sub) = self.subpaths.last_mut() {
      sub.at = to;
    }
  }

  pub fn close(&mut self) {
    if let Some(sub) = self.subpaths.last_mut() {
      sub.close();
    }
  }

  /// The path stroked with a line this broad on the page: every straight piece of it that
  /// runs across the page or up it is a piece of a ruling.
  pub fn stroke(&self, breadth: f64, out: &mut Vec<Ruling>) {
    if breadth > RULING_THICKNESS {
      return;
    }
    out.extend(
      self
        .subpaths
        .iter()
        .flat_map(|sub| sub.lines.iter().copied())
        .filter_map(ruling_of),
    );
  }

  /// The path filled: a box no deeper than a ruling is broad is a piece of one, along the
  /// middle of its length.
  pub fn fill(&self, out: &mut Vec<Ruling>) {
    for [x0, y0, x1, y1] in self.subpaths.iter().filter_map(Subpath::outlined_box) {
      let (wide, deep) = (x1 - x0, y1 - y0);
      if deep <= RULING_THICKNESS && wide >= deep {
        out.push(Ruling::across((y0 + y1) / 2.0, x0, x1));
      } else if wide <= RULING_THICKNESS {
        out.push(Ruling::up((x0 + x1) / 2.0, y0, y1));
      }
    }
  }

  pub fn clear(&mut self) {
    self.subpaths.clear();
  }
}

/// The lines a page's pieces make: joined, and those no longer than a ruling is broad left
/// out (the ends of a thin box, a dot).
pub(crate) fn lines_of(pieces: Vec<Ruling>) -> Vec<Ruling> {
  let mut lines = contentdown::join_rulings(pieces);
  lines.retain(|line| line.length() > RULING_THICKNESS);
  lines
}
