//! SVG: a picture written as XML. Its size is what the attributes of its root element say and
//! nothing else in the file: a `width` three elements down belongs to something else.

use super::{ColorModel, ColorSpace, ImageDetail, ImageFacts, Reading};
use crate::source::Source;
use crate::text::{self, markup};

/// What only an SVG says.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgDetail {
  /// The root's `width` and `height`, as written, units and all.
  pub width: Option<String>,
  pub height: Option<String>,
  /// The root's `viewBox`: where the drawing's own coordinates start, and how far they run.
  pub view_box: Option<[f64; 4]>,
}

/// A number written plainly, as digits with or without a point: its digits as one whole
/// number, and how many of them stand after the point. `25.4` is 254 and 1.
fn plainly(written: &str) -> Option<(u64, u32)> {
  let (before, after) = written.split_once('.').unwrap_or((written, ""));
  let digits_only = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
  if (before.is_empty() && after.is_empty()) || !digits_only(before) || !digits_only(after) {
    return None;
  }
  let digits = before
    .bytes()
    .chain(after.bytes())
    .try_fold(0u64, |so_far, byte| {
      so_far.checked_mul(10)?.checked_add(u64::from(byte - b'0'))
    })?;
  Some((digits, u32::try_from(after.len()).ok()?))
}

/// The largest whole number below which every whole number is a float exactly.
const EXACT: u64 = 1 << 53;

/// A length in pixels, when it is written in a unit that has a size of its own.
fn pixels(written: &str) -> Option<f64> {
  let written = written.trim();
  let digits = written
    .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
    .unwrap_or(written.len());
  let number = &written[..digits];
  // So many pixels to so many of the unit, at 96 pixels to the inch: 96 to 25.4 millimeters
  // is 480 to 127.
  let (pixels, of_the_unit): (u64, u64) = match written[digits..].trim() {
    "" | "px" => (1, 1),
    "pt" => (4, 3),
    "pc" => (16, 1),
    "mm" => (480, 127),
    "cm" => (4800, 127),
    "in" => (96, 1),
    // A share of something else, or a size that depends on a font.
    _ => return None,
  };
  // A number written plainly is worked in whole numbers and divided once, which gives the
  // float nearest the length: an inch written as `25.4mm` is 96, and not 96 and a little.
  let exactly = plainly(number).and_then(|(digits, places)| {
    let times = digits.checked_mul(pixels)?;
    let over = 10u64.checked_pow(places)?.checked_mul(of_the_unit)?;
    // Both are below the bound, so each is the same number as a float.
    (times < EXACT && over < EXACT).then_some(times as f64 / over as f64)
  });
  exactly.or_else(|| {
    let size: f64 = number.parse().ok()?;
    // The two are small whole numbers, and floats exactly.
    Some(size * pixels as f64 / of_the_unit as f64)
  })
}

/// A length as it is stated, and not rounded: a drawing five and a half pixels wide is not six
/// wide. A size that is not a size, being less than nothing or without end, is none.
fn stated(length: f64) -> f64 {
  if length.is_finite() && length >= 0.0 {
    length
  } else {
    0.0
  }
}

pub(crate) fn read(source: &Source<'_>, reading: &mut Reading) -> Option<ImageFacts> {
  // The root may open after as long a preamble as its writer put there, so all of the start
  // that was given is read for it.
  let head = source.head(usize::MAX);
  let cut = source
    .whole_file()
    .is_none_or(|file| file.len() > head.len());
  let (_, text) = text::decode(head, cut)?;
  let Some(root) = markup::root(&text) else {
    // The root's tag runs past what was given.
    if source.whole_file().is_none() {
      reading
        .needs
        .get_or_insert(source.rest_from(source.head_len()));
    } else {
      reading.warn("the root element's tag is not closed");
    }
    return None;
  };
  let view_box = root.attribute("viewBox").and_then(|written| {
    let numbers: Vec<f64> = written
      .split(|c: char| c.is_whitespace() || c == ',')
      .filter(|part| !part.is_empty())
      .filter_map(|part| part.parse().ok())
      .collect();
    <[f64; 4]>::try_from(numbers).ok()
  });
  let side = |name: &str, of_box: usize| {
    root
      .attribute(name)
      .and_then(pixels)
      .or(view_box.map(|view_box| view_box[of_box]))
      .map_or(0.0, stated)
  };
  let detail = ImageDetail::Svg(SvgDetail {
    width: root.attribute("width").map(str::to_string),
    height: root.attribute("height").map(str::to_string),
    view_box,
  });
  Some(ImageFacts {
    width: side("width", 2),
    height: side("height", 3),
    color_model: ColorModel::Vector,
    color_space: ColorSpace::Srgb,
    ..ImageFacts::sized(0, 0, detail)
  })
}

#[cfg(test)]
mod tests;
