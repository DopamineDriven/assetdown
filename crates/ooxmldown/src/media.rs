//! What an embedded picture is, read from its first bytes.
//!
//! An Office package keeps a picture in the format it was inserted in. The part's extension and
//! content type are whatever the writing application put there, so the bytes are asked instead.

/// A picture's format, and its size when its header states one: pixels for a raster format, and
/// for a vector format the extent it declares, in its own units (an SVG's user units, an EMF's
/// device units, the units of a WMF's placeable header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
  pub mime: &'static str,
  pub width: Option<u32>,
  pub height: Option<u32>,
}

impl ImageInfo {
  fn sized(mime: &'static str, width: u32, height: u32) -> Self {
    ImageInfo {
      mime,
      width: Some(width),
      height: Some(height),
    }
  }

  fn unsized_(mime: &'static str) -> Self {
    ImageInfo {
      mime,
      width: None,
      height: None,
    }
  }
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from(u16::from_be_bytes([
    *b.get(at)?,
    *b.get(at + 1)?,
  ])))
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from(u16::from_le_bytes([
    *b.get(at)?,
    *b.get(at + 1)?,
  ])))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn le24(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from_le_bytes([
    *b.get(at)?,
    *b.get(at + 1)?,
    *b.get(at + 2)?,
    0,
  ]))
}

/// A JPEG's size is in its first start-of-frame segment, which follows any number of others.
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
  let mut at = 2;
  loop {
    // Markers may be padded with any number of 0xFF bytes.
    while *b.get(at)? == 0xFF {
      at += 1;
    }
    let marker = *b.get(at)?;
    at += 1;
    // A start-of-frame is C0 to CF, except the Huffman table, JPG and arithmetic markers.
    if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
      return Some((be16(b, at + 5)?, be16(b, at + 3)?));
    }
    // Restart and start/end markers stand alone; every other segment states its length.
    if !matches!(marker, 0xD0..=0xD9 | 0x01) {
      at += usize::try_from(be16(b, at)?).ok()?;
    }
  }
}

/// The three forms a WebP takes, each with the size in a different place.
fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
  match b.get(12..16)? {
    b"VP8 " => Some((le16(b, 26)? & 0x3FFF, le16(b, 28)? & 0x3FFF)),
    b"VP8L" => {
      let bits = le32(b, 21)?;
      Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
    }
    b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
    _ => None,
  }
}

/// A TIFF's size is in its first directory, as two of its entries: the width (tag 256) and the
/// length (tag 257), each a `SHORT` or a `LONG` in the byte order the file opens with.
fn tiff_size(b: &[u8]) -> Option<(u32, u32)> {
  let little = b.starts_with(b"II");
  let two = |at: usize| if little { le16(b, at) } else { be16(b, at) };
  let four = |at: usize| if little { le32(b, at) } else { be32(b, at) };
  let directory = usize::try_from(four(4)?).ok()?;
  let entries = usize::try_from(two(directory)?).ok()?;
  let (mut width, mut length) = (None, None);
  for entry in 0..entries {
    let at = directory
      .checked_add(2)?
      .checked_add(entry.checked_mul(12)?)?;
    let tag = two(at)?;
    if tag != 256 && tag != 257 {
      continue;
    }
    let value = match two(at + 2)? {
      3 => two(at + 8)?,
      4 => four(at + 8)?,
      _ => continue,
    };
    if tag == 256 {
      width = Some(value);
    } else {
      length = Some(value);
    }
  }
  Some((width.filter(|w| *w > 0)?, length.filter(|l| *l > 0)?))
}

/// A whole number of units for the distance from `low` to `high`, with `beyond` more when both
/// edges are inside the picture. `None` when the edges hold nothing between them.
fn span(low: i64, high: i64, beyond: i64) -> Option<u32> {
  (high > low)
    .then(|| high - low + beyond)
    .and_then(|across| u32::try_from(across).ok())
}

/// An EMF's header gives the rectangle everything it draws falls in, in device units, with both
/// edges inside it.
fn emf_extent(b: &[u8]) -> Option<(u32, u32)> {
  let edge = |at: usize| le32(b, at).map(|edge| i64::from(edge.cast_signed()));
  let (left, top, right, bottom) = (edge(8)?, edge(12)?, edge(16)?, edge(20)?);
  Some((span(left, right, 1)?, span(top, bottom, 1)?))
}

/// A WMF with a placeable header in front gives its box there, in units the header also names.
fn wmf_extent(b: &[u8]) -> Option<(u32, u32)> {
  let edge = |at: usize| {
    let bytes = [*b.get(at)?, *b.get(at + 1)?];
    Some(i64::from(i16::from_le_bytes(bytes)))
  };
  let (left, top, right, bottom) = (edge(6)?, edge(8)?, edge(10)?, edge(12)?);
  Some((span(left, right, 0)?, span(top, bottom, 0)?))
}

/// The attributes of the element `tag` opens: each name with its value, quotes taken off.
fn attributes(tag: &str) -> impl Iterator<Item = (&str, &str)> {
  let mut rest = tag;
  std::iter::from_fn(move || {
    loop {
      let name_end = rest.find('=')?;
      let name = rest[..name_end].split_whitespace().next_back()?;
      let after = rest[name_end + 1..].trim_start();
      let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
      let value_end = after[1..].find(quote)?;
      let value = &after[1..=value_end];
      rest = &after[value_end + 2..];
      if !name.is_empty() {
        return Some((name, value));
      }
    }
  })
}

/// A length that is a number of units on its own: `640`, `640.5`, `640px`. One written as a
/// share of something else, or in a unit that depends on a font, is not.
fn plain_length(written: &str) -> Option<f64> {
  let written = written.trim();
  written
    .strip_suffix("px")
    .unwrap_or(written)
    .trim_end()
    .parse()
    .ok()
}

/// A length rounded up to whole units: a drawing that reaches into a unit takes it.
fn whole_units(length: f64) -> Option<u32> {
  let whole = length.ceil();
  // Past the top of the type is no size worth the name; the comparison makes the cast exact.
  (whole.is_finite() && whole >= 1.0 && whole <= f64::from(u32::MAX)).then_some(whole as u32)
}

/// An SVG's size is what its root element says and nothing else in the file: its `width` and
/// `height` when both are plain lengths, and otherwise how far its `viewBox` runs. `b` starts
/// at the root's `<svg`.
fn svg_extent(b: &[u8]) -> Option<(u32, u32)> {
  let end = b.iter().position(|byte| *byte == b'>')?;
  let tag = std::str::from_utf8(&b[..end]).ok()?;
  let (mut width, mut height, mut view_box) = (None, None, None);
  for (name, value) in attributes(tag) {
    match name {
      "width" => width = plain_length(value),
      "height" => height = plain_length(value),
      "viewBox" => view_box = Some(value),
      _ => {}
    }
  }
  if let (Some(width), Some(height)) = (width, height) {
    return Some((whole_units(width)?, whole_units(height)?));
  }
  let mut numbers = view_box?
    .split(|c: char| c.is_whitespace() || c == ',')
    .filter(|part| !part.is_empty())
    .map(|part| part.parse::<f64>().ok());
  let (_, _, across, down) = (
    numbers.next()??,
    numbers.next()??,
    numbers.next()??,
    numbers.next()??,
  );
  Some((whole_units(across)?, whole_units(down)?))
}

/// What `bytes` is, or `None` when it is no picture format an Office document embeds.
pub fn image_info(bytes: &[u8]) -> Option<ImageInfo> {
  let b = bytes;
  if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
    return Some(match (be32(b, 16), be32(b, 20)) {
      (Some(width), Some(height)) => ImageInfo::sized("image/png", width, height),
      _ => ImageInfo::unsized_("image/png"),
    });
  }
  if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
    return Some(match jpeg_size(b) {
      Some((width, height)) => ImageInfo::sized("image/jpeg", width, height),
      None => ImageInfo::unsized_("image/jpeg"),
    });
  }
  if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
    return Some(match (le16(b, 6), le16(b, 8)) {
      (Some(width), Some(height)) => ImageInfo::sized("image/gif", width, height),
      _ => ImageInfo::unsized_("image/gif"),
    });
  }
  if b.starts_with(b"BM") && b.len() >= 26 {
    // The header before 1990 is twelve bytes long and keeps each of the two in two bytes.
    let size = if le32(b, 14) == Some(12) {
      (le16(b, 18), le16(b, 20))
    } else {
      // The height is negative for a top-down bitmap.
      (
        le32(b, 18),
        le32(b, 22).map(|h| h.cast_signed().unsigned_abs()),
      )
    };
    return Some(match size {
      (Some(width), Some(height)) => ImageInfo::sized("image/bmp", width, height),
      _ => ImageInfo::unsized_("image/bmp"),
    });
  }
  if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
    return Some(match webp_size(b) {
      Some((width, height)) => ImageInfo::sized("image/webp", width, height),
      None => ImageInfo::unsized_("image/webp"),
    });
  }
  if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
    return Some(match tiff_size(b) {
      Some((width, height)) => ImageInfo::sized("image/tiff", width, height),
      None => ImageInfo::unsized_("image/tiff"),
    });
  }
  // The vector formats Word has always embedded.
  if b.starts_with(&[1, 0, 0, 0]) && b.get(40..44) == Some(b" EMF") {
    return Some(match emf_extent(b) {
      Some((width, height)) => ImageInfo::sized("image/emf", width, height),
      None => ImageInfo::unsized_("image/emf"),
    });
  }
  if b.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
    return Some(match wmf_extent(b) {
      Some((width, height)) => ImageInfo::sized("image/wmf", width, height),
      None => ImageInfo::unsized_("image/wmf"),
    });
  }
  let head = &b[..b.len().min(1024)];
  if let Some(at) = head.windows(4).position(|w| w == b"<svg") {
    return Some(match svg_extent(&b[at..]) {
      Some((width, height)) => ImageInfo::sized("image/svg+xml", width, height),
      None => ImageInfo::unsized_("image/svg+xml"),
    });
  }
  None
}

#[cfg(test)]
mod tests;
