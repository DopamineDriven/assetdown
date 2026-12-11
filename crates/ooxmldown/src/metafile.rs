//! What a Windows metafile holds, read from its records without drawing any of them.
//!
//! Office keeps a pasted picture as an EMF or a WMF more often than not, and most of those are
//! one bitmap in a wrapper. Telling that case from a true drawing takes a walk over the
//! records: each says what it is and how long it is, so nothing has to be decoded.

/// What a metafile holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetafileContent {
  /// One bitmap and nothing drawn: a picture in a wrapper. Its size in pixels.
  Bitmap { width: u32, height: u32 },
  /// Lines, shapes, or text, and no bitmap. Also a metafile with nothing this reader knows.
  Drawing,
  /// A bitmap with something drawn beside it, or more than one bitmap.
  Mixed,
}

/// What a walk has met so far.
#[derive(Default)]
struct Seen {
  bitmaps: u32,
  drawn: bool,
  /// The pixels of the first bitmap, when its header states them.
  size: Option<(u32, u32)>,
}

impl Seen {
  fn bitmap(&mut self, size: Option<(u32, u32)>) {
    if self.bitmaps == 0 {
      self.size = size;
    }
    self.bitmaps = self.bitmaps.saturating_add(1);
  }

  fn content(&self) -> MetafileContent {
    match (self.bitmaps, self.drawn, self.size) {
      (0, _, _) => MetafileContent::Drawing,
      (1, false, Some((width, height))) => MetafileContent::Bitmap { width, height },
      _ => MetafileContent::Mixed,
    }
  }
}

fn le16(b: &[u8], at: usize) -> Option<u16> {
  Some(u16::from_le_bytes(
    b.get(at..at.checked_add(2)?)?.try_into().ok()?,
  ))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
  Some(u32::from_le_bytes(
    b.get(at..at.checked_add(4)?)?.try_into().ok()?,
  ))
}

fn place(value: u32) -> Option<usize> {
  usize::try_from(value).ok()
}

/// The width and height a bitmap header states, when both are more than nothing. `at` is where
/// the header starts within `record`. The height is negative for a bitmap stored top down.
fn dib_size(record: &[u8], at: usize) -> Option<(u32, u32)> {
  // The header before 1990 is twelve bytes long and keeps each of the two in two bytes.
  if le32(record, at)? == 12 {
    let width = u32::from(le16(record, at.checked_add(4)?)?);
    let height = u32::from(le16(record, at.checked_add(6)?)?);
    return (width > 0 && height > 0).then_some((width, height));
  }
  let width = le32(record, at.checked_add(4)?)?.cast_signed();
  let height = le32(record, at.checked_add(8)?)?.cast_signed();
  let width = u32::try_from(width).ok().filter(|w| *w > 0)?;
  let height = Some(height.unsigned_abs()).filter(|h| *h > 0)?;
  Some((width, height))
}

/// EMF records that paint a bitmap, with where each keeps `offBmiSrc`, from the record's start.
/// `cbBmiSrc`, `offBitsSrc` and `cbBitsSrc` follow it, four bytes each.
fn emf_bitmap_fields(kind: u32) -> Option<usize> {
  match kind {
    // EMR_SETDIBITSTODEVICE, EMR_STRETCHDIBITS
    80 | 81 => Some(48),
    // EMR_BITBLT, EMR_STRETCHBLT, EMR_ALPHABLEND, EMR_TRANSPARENTBLT
    76 | 77 | 114 | 116 => Some(84),
    _ => None,
  }
}

/// EMF records that put a line, a shape, a fill, or text on the page. Moving the pen (27) puts
/// nothing there.
fn emf_draws(kind: u32) -> bool {
  matches!(
    kind,
    2..=8 | 15 | 41..=47 | 53..=56 | 59 | 60 | 62..=64 | 71..=74 | 83..=92 | 96 | 97
      | 105..=108 | 118
  )
}

fn walk_emf(b: &[u8]) -> Seen {
  let mut seen = Seen::default();
  let mut at = 0usize;
  while let (Some(kind), Some(size)) = (le32(b, at), at.checked_add(4).and_then(|s| le32(b, s))) {
    let Some(size) = place(size).filter(|size| *size >= 8) else {
      break;
    };
    let Some(record) = at.checked_add(size).and_then(|end| b.get(at..end)) else {
      break;
    };
    if let Some(fields) = emf_bitmap_fields(kind) {
      let header = le32(record, fields).and_then(place);
      let header_bytes = le32(record, fields + 4);
      let pixel_bytes = le32(record, fields + 12);
      // With no header or no pixels the record fills an area with a brush: no bitmap.
      if let (Some(header), Some(1..), Some(1..)) = (header, header_bytes, pixel_bytes) {
        seen.bitmap(dib_size(record, header));
      }
    } else if matches!(kind, 78 | 79) {
      // EMR_MASKBLT and EMR_PLGBLT: a bitmap whose painted shape cannot be foretold.
      seen.bitmap(None);
      seen.drawn = true;
    } else if emf_draws(kind) {
      seen.drawn = true;
    }
    // EMR_EOF
    if kind == 14 {
      break;
    }
    at += size;
  }
  seen
}

/// WMF records that paint a device-independent bitmap, with where its header starts from the
/// record's start.
fn wmf_bitmap_header(function: u16) -> Option<usize> {
  match function {
    // META_STRETCHDIB
    0x0F43 => Some(28),
    // META_DIBSTRETCHBLT
    0x0B41 => Some(26),
    // META_DIBBITBLT
    0x0940 => Some(22),
    // META_SETDIBTODEV
    0x0D33 => Some(24),
    _ => None,
  }
}

/// WMF records that put a line, a shape, a fill, or text on the page.
fn wmf_draws(function: u16) -> bool {
  matches!(
    function,
    0x0213
      | 0x0324
      | 0x0325
      | 0x0538
      | 0x041B
      | 0x0418
      | 0x0817
      | 0x081A
      | 0x0830
      | 0x061C
      | 0x0521
      | 0x0A32
      | 0x0419
      | 0x0548
      | 0x041F
      | 0x0228
      | 0x0429
      | 0x012B
      | 0x012A
      | 0x061D
  )
}

/// Walks the records that follow the 18-byte header at `start`.
fn walk_wmf(b: &[u8], start: usize) -> Seen {
  let mut seen = Seen::default();
  let mut at = start.saturating_add(18);
  while let (Some(words), Some(function)) =
    (le32(b, at), at.checked_add(4).and_then(|f| le16(b, f)))
  {
    let Some(words) = place(words).filter(|words| *words >= 3) else {
      break;
    };
    let Some(record) = words
      .checked_mul(2)
      .and_then(|size| at.checked_add(size))
      .and_then(|end| b.get(at..end))
    else {
      break;
    };
    // META_EOF
    if function == 0 {
      break;
    }
    if let Some(header) = wmf_bitmap_header(function) {
      // The two blits come in a form with no bitmap, which is exactly this long: a fill.
      let bare = matches!(function, 0x0B41 | 0x0940) && words == usize::from(function >> 8) + 3;
      if !bare {
        seen.bitmap(dib_size(record, header));
      }
    } else if matches!(function, 0x0B23 | 0x0922) {
      // META_STRETCHBLT and META_BITBLT carry a bitmap in the device's own form.
      seen.bitmap(None);
      seen.drawn = true;
    } else if wmf_draws(function) {
      seen.drawn = true;
    }
    at += record.len();
  }
  seen
}

/// What `bytes` holds when it is an EMF or a WMF, and `None` when it is neither. Nothing is
/// drawn or decoded: a record that runs past the end of the bytes stops the walk, and what was
/// read up to there decides.
pub fn metafile_content(bytes: &[u8]) -> Option<MetafileContent> {
  let b = bytes;
  if b.starts_with(&[1, 0, 0, 0]) && b.get(40..44) == Some(b" EMF") {
    return Some(walk_emf(b).content());
  }
  if b.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
    return Some(walk_wmf(b, 22).content());
  }
  // A metafile with no placeable header in front: kept in memory or on disk, nine header words.
  if matches!(b.get(..4), Some([1 | 2, 0, 9, 0])) {
    return Some(walk_wmf(b, 0).content());
  }
  None
}

#[cfg(test)]
mod tests;
