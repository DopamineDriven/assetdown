//! Matching the pictures a document uses to the pictures a PDF paints.
//!
//! An engine may resample a picture, re-encode it, or split it, so the bytes say nothing. Its
//! shape survives: a picture three wide and two high in the document is three wide and two high
//! on the page, or the other way about when it is turned.

/// One place the source uses a bitmap picture. A shape is a width over a height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Wanted {
  /// The shape it is placed at.
  pub placed: Option<f64>,
  /// The shape of its own pixels, which is what an engine paints when it clips a picture
  /// instead of cutting it.
  pub pixels: Option<f64>,
  /// The document shows only part of it, so its painted shape cannot be foretold.
  pub cropped: bool,
  /// In a header or a footer: one painted picture answers for every page.
  pub repeats: bool,
}

/// How far two shapes may differ and still be the same picture.
const NEAR: f64 = 0.03;

/// Whether two shapes are the same picture's: alike within [`NEAR`], either way up.
fn near(a: f64, b: f64) -> bool {
  (a / b - 1.0).abs() < NEAR || (a * b - 1.0).abs() < NEAR
}

/// One picture a page of the PDF paints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Painted {
  /// The page it is painted on.
  pub page: u32,
  /// Its width over its height, as painted.
  pub shape: f64,
}

/// What has become of a painted picture.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taken {
  No,
  /// A picture of the body answers to it, and nothing else may.
  Once,
  /// A picture that repeats answers to it. Another that repeats may too: a first-page header
  /// and the usual one often carry the same logo.
  ByARepeat,
}

impl Wanted {
  /// Whether the picture has a shape to be found by, and is not cropped out of it.
  fn has_shape(&self) -> bool {
    !self.cropped && (self.placed.is_some() || self.pixels.is_some())
  }
}

/// The first painted picture nothing has taken whose shape is near `shape`.
fn free_and_near(shape: Option<f64>, painted: &[Painted], taken: &[Taken]) -> Option<usize> {
  let shape = shape?;
  painted
    .iter()
    .zip(taken)
    .position(|(paint, taken)| *taken == Taken::No && near(paint.shape, shape))
}

/// How many of `wanted` a painted picture answers for. `painted` holds every picture the PDF
/// paints, one entry for each time one is painted.
///
/// A picture that repeats goes first, and takes one painted picture of its shape on every page
/// that has one, so that the copies of a logo are not left over for something else to claim. A
/// picture with a shape then takes a painted picture nothing has taken: by the shape it is
/// placed at, and failing that by the shape of its pixels. Last, the cropped pictures and the
/// ones with no shape each take any painted picture that is left, by count alone.
pub(crate) fn matched(wanted: &[Wanted], painted: &[Painted]) -> u32 {
  let mut taken = vec![Taken::No; painted.len()];
  let mut found = 0u32;
  for picture in wanted.iter().filter(|w| w.repeats && w.has_shape()) {
    let mut pages = Vec::new();
    for (at, paint) in painted.iter().enumerate() {
      let fits = [picture.placed, picture.pixels]
        .into_iter()
        .flatten()
        .any(|shape| near(paint.shape, shape));
      if fits && taken[at] != Taken::Once && !pages.contains(&paint.page) {
        taken[at] = Taken::ByARepeat;
        pages.push(paint.page);
      }
    }
    if !pages.is_empty() {
      found += 1;
    }
  }
  let once: Vec<&Wanted> = wanted
    .iter()
    .filter(|w| !w.repeats && w.has_shape())
    .collect();
  let mut waiting = Vec::new();
  for picture in once {
    match free_and_near(picture.placed, painted, &taken) {
      Some(at) => {
        taken[at] = Taken::Once;
        found += 1;
      }
      None => waiting.push(picture),
    }
  }
  for picture in waiting {
    if let Some(at) = free_and_near(picture.pixels, painted, &taken) {
      taken[at] = Taken::Once;
      found += 1;
    }
  }
  for _ in wanted.iter().filter(|w| !w.has_shape()) {
    if let Some(left) = taken.iter_mut().find(|taken| **taken == Taken::No) {
      *left = Taken::Once;
      found += 1;
    }
  }
  found
}

#[cfg(test)]
mod tests;
