//! Positioned text: words and lines with boxes, plus where images were painted.
//! The foundation for layout-aware extraction (tables, key/value anchors).

pub(crate) mod fonts;
pub(crate) mod interpreter;
pub(crate) mod paths;
pub(crate) mod standard14;
pub(crate) mod tounicode;
pub(crate) mod words;

use crate::images::get_inherited_resources;
use crate::meta::get_inherited_page_box;
use contentdown::{FontMeta, Word};
use contentdown::{PageLayout, Ruling, TextLine, TextSource, TextWord};
use interpreter::{Interpreter, Matrix};
use lopdf::{Dictionary, Document, Object, ObjectId};
use rayon::prelude::*;
use words::Run;

/// Per-page bound on decoded content-stream bytes.
const MAX_CONTENT_BYTES: usize = 64 * 1024 * 1024;

fn inherited_int(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<i64> {
  let mut current = Some(page_id);
  let mut hops = 0;
  while let Some(id) = current {
    let dict = doc.get_dictionary(id).ok()?;
    if let Ok(v) = dict.get(key) {
      let v = match v {
        Object::Reference(r) => doc.get_object(*r).ok()?,
        other => other,
      };
      if let Object::Integer(i) = v {
        return Some(*i);
      }
    }
    current = dict.get(b"Parent").ok().and_then(|p| match p {
      Object::Reference(r) => Some(*r),
      _ => None,
    });
    hops += 1;
    if hops > 64 {
      break;
    }
  }
  None
}

pub struct PageGeometry {
  pub width: f64,
  pub height: f64,
  pub rotate: u32,
  /// `[x0, y0, x1, y1]` of the CropBox (fallback MediaBox) in user space.
  pub bbox: [f64; 4],
}

pub fn page_geometry(doc: &Document, page_id: ObjectId) -> PageGeometry {
  let bbox = get_inherited_page_box(doc, page_id, b"CropBox")
    .or_else(|| get_inherited_page_box(doc, page_id, b"MediaBox"))
    .unwrap_or([0.0, 0.0, 612.0, 792.0]);
  let rotate = inherited_int(doc, page_id, b"Rotate")
    .map(|r| r.rem_euclid(360) as u32)
    .unwrap_or(0);
  PageGeometry {
    width: (bbox[2] - bbox[0]).abs(),
    height: (bbox[3] - bbox[1]).abs(),
    rotate,
    bbox: [
      bbox[0].min(bbox[2]),
      bbox[1].min(bbox[3]),
      bbox[0].max(bbox[2]),
      bbox[1].max(bbox[3]),
    ],
  }
}

/// Native layout of one page: glyph positions from the content stream.
/// A page's native layout together with the raw words and font metadata the lines were
/// clustered from, so an OCR tier can merge its own words in and re-cluster once.
///
/// Everything here is in user space, the page as it is kept, whichever way its text runs: that
/// is the frame an OCR tier places its own words in. [`NativeLayout::upright`] gives the page
/// as it reads.
pub struct NativeLayout {
  pub layout: PageLayout,
  pub words: Vec<Word>,
  pub fonts: Vec<FontMeta>,
  /// How each of `layout.images` was painted, in the same order. An image's entry there is
  /// the box it fills, which does not say which way up it lies in it; this does.
  pub placements: Vec<Placement>,
  /// The clockwise turn of the page, in degrees, that stands most of its text upright: 0 for a
  /// page that reads as it is kept, and 90, 180, or 270 for one whose text runs up it,
  /// backwards, or down it. It is the turn that the most characters of the page read at; where
  /// two turns have as many, the lesser.
  pub turn: u32,
  /// The way each of `words` runs, in the same order.
  runs: Vec<Run>,
  /// The page box the page is turned about.
  bbox: [f64; 4],
}

impl NativeLayout {
  /// The page as it reads: in the frame turned by [`NativeLayout::turn`], with its lines made
  /// there. A page that reads as it is kept comes back as it is.
  pub fn upright(self) -> PageLayout {
    let NativeLayout {
      mut layout,
      words,
      fonts,
      turn,
      runs,
      bbox,
      ..
    } = self;
    if turn == 0 {
      return layout;
    }
    for image in layout.images.iter_mut() {
      let b = turn_box([image.x0, image.y0, image.x1, image.y1], turn, bbox);
      (image.x0, image.y0, image.x1, image.y1) = (b[0], b[1], b[2], b[3]);
    }
    turn_rulings(&mut layout.rulings, turn, bbox);
    let (words, lines) = lines_as_they_run(&words, &runs, &fonts, turn, bbox);
    layout.words = words;
    layout.lines = lines;
    layout.content_rotation = turn;
    if turn == 90 || turn == 270 {
      std::mem::swap(&mut layout.width, &mut layout.height);
    }
    layout
  }
}

/// A user-space box re-expressed in the page frame turned `degrees` clockwise about the page
/// box `bbox`: the box origin is kept and, for quarter turns, width and height swap.
pub fn turn_box(b: [f64; 4], degrees: u32, bbox: [f64; 4]) -> [f64; 4] {
  let [bx0, by0, bx1, by1] = bbox;
  let (w, h) = (bx1 - bx0, by1 - by0);
  let (x0, y0, x1, y1) = (b[0] - bx0, b[1] - by0, b[2] - bx0, b[3] - by0);
  match degrees {
    90 => [bx0 + y0, by0 + (w - x1), bx0 + y1, by0 + (w - x0)],
    270 => [bx0 + (h - y1), by0 + x0, bx0 + (h - y0), by0 + x1],
    180 => [
      bx0 + (w - x1),
      by0 + (h - y1),
      bx0 + (w - x0),
      by0 + (h - y0),
    ],
    _ => b,
  }
}

/// A page's rulings re-expressed in the page frame turned `degrees` clockwise about the page
/// box `bbox`, in the order rulings are given in: a line that ran across the page runs up it
/// after a quarter turn.
pub fn turn_rulings(rulings: &mut Vec<Ruling>, degrees: u32, bbox: [f64; 4]) {
  if degrees == 0 {
    return;
  }
  let turned = rulings
    .iter()
    .map(|r| {
      let b = turn_box([r.x0, r.y0, r.x1, r.y1], degrees, bbox);
      Ruling {
        x0: b[0],
        y0: b[1],
        x1: b[2],
        y1: b[3],
      }
    })
    .collect();
  *rulings = contentdown::join_rulings(turned);
}

/// A word stood upright: in the page frame turned by the turn its own text reads at, with the
/// baseline its font gave it.
fn stood(word: &Word, run: Run, bbox: [f64; 4]) -> Word {
  let [bx0, by0, bx1, by1] = bbox;
  let b = turn_box([word.x0, word.y0, word.x1, word.y1], run.turn, bbox);
  Word {
    x0: b[0],
    y0: b[1],
    x1: b[2],
    y1: b[3],
    baseline: match run.turn {
      90 => by0 + (bx1 - run.base),
      180 => by0 + (by1 - run.base),
      270 => by0 + (run.base - bx0),
      _ => run.base,
    },
    ..word.clone()
  }
}

/// Words into lines, each among the words that run the way it does, and all of it given in
/// the page frame turned by `frame`.
///
/// A line is made where its words read upright, as any line is, so a note that runs up the
/// margin is a line read from its foot to its head, and a word of it is never taken for a word
/// of the line of the page it stands beside. The lines of what runs the way the frame is
/// turned come first, from the top down, and then the lines of what runs another way, a turn
/// at a time, each in the order it reads in; those lie on their side in the frame.
fn lines_as_they_run(
  words: &[Word],
  runs: &[Run],
  fonts: &[FontMeta],
  frame: u32,
  bbox: [f64; 4],
) -> (Vec<TextWord>, Vec<TextLine>) {
  let mut out_words: Vec<TextWord> = Vec::new();
  let mut out_lines: Vec<TextLine> = Vec::new();
  let others = TURNS.into_iter().filter(|turn| *turn != frame);
  for turn in std::iter::once(frame).chain(others) {
    let own: Vec<usize> = (0..words.len().min(runs.len()))
      .filter(|&at| runs[at].turn == turn)
      .collect();
    if own.is_empty() {
      continue;
    }
    let upright = own
      .iter()
      .map(|&at| stood(&words[at], runs[at], bbox))
      .collect();
    let (mut made, mut lines, origins) = contentdown::words_to_lines_indexed(upright, fonts);
    for (word, origin) in made.iter_mut().zip(&origins) {
      let from = &words[own[*origin]];
      let b = turn_box([from.x0, from.y0, from.x1, from.y1], frame, bbox);
      (word.x0, word.y0, word.x1, word.y1) = (b[0], b[1], b[2], b[3]);
      word.line += out_lines.len() as u32;
    }
    for line in lines.iter_mut() {
      let its = &made[line.first_word as usize..][..line.word_count as usize];
      line.x0 = its.iter().map(|word| word.x0).fold(f64::MAX, f64::min);
      line.y0 = its.iter().map(|word| word.y0).fold(f64::MAX, f64::min);
      line.x1 = its.iter().map(|word| word.x1).fold(f64::MIN, f64::max);
      line.y1 = its.iter().map(|word| word.y1).fold(f64::MIN, f64::max);
      line.first_word += out_words.len() as u32;
    }
    out_words.extend(made);
    out_lines.extend(lines);
  }
  (out_words, out_lines)
}

/// The turns a page of text may read at.
const TURNS: [u32; 4] = [0, 90, 180, 270];

/// The turn that the most characters of these words read at; where two turns have as many, the
/// lesser, so that a page reads as it is kept unless more of it reads another way.
fn turn_of_most(words: &[Word], runs: &[Run]) -> u32 {
  let said = |turn: u32| -> usize {
    words
      .iter()
      .zip(runs)
      .filter(|(_, run)| run.turn == turn)
      .map(|(word, _)| word.text.chars().count())
      .sum()
  };
  TURNS
    .into_iter()
    .fold((0, said(0)), |most, turn| match said(turn) > most.1 {
      true => (turn, said(turn)),
      false => most,
    })
    .0
}

/// How a painted image lies on its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lie {
  /// The way up it is kept. A hair of skew, a thousandth of a side, is not a turn.
  AsKept,
  /// Turned clockwise by this many degrees: 90, 180 or 270.
  Turned(u32),
  /// Mirrored left to right, and then turned clockwise by this many degrees: 0, 90, 180 or
  /// 270. Its text reads backwards however the page is turned, until the image is flipped.
  Mirrored(u32),
  /// Turned by something that is no quarter turn, sheared, or flattened to nothing.
  Askew,
}

/// The matrix an image was painted through: what carries the image's unit square, across from
/// 0 to 1 and up from 0 to 1 with the image's top at 1, onto the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
  matrix: [f64; 6],
}

impl Placement {
  /// A placement by its matrix, `[a b c d e f]` as a PDF writes it.
  pub fn new(matrix: [f64; 6]) -> Self {
    Placement { matrix }
  }

  /// Where a point of the image lands on the page.
  pub fn onto_page(&self, across: f64, up: f64) -> (f64, f64) {
    let [a, b, c, d, e, f] = self.matrix;
    (a * across + c * up + e, b * across + d * up + f)
  }

  /// The placement that lays the image, flipped left to right, where this one lays it as it
  /// is. A mirrored placement of an image is a placement, not mirrored, of its flipped self.
  pub fn of_the_flipped_image(&self) -> Placement {
    let [a, b, c, d, e, f] = self.matrix;
    Placement {
      matrix: [-a, -b, c, d, e + a, f + b],
    }
  }

  /// How the image lies on the page.
  pub fn lie(&self) -> Lie {
    const HAIR: f64 = 1e-3;
    let [a, b, c, d, ..] = self.matrix;
    let (across, up) = (a.hypot(b), c.hypot(d));
    let area = a * d - b * c;
    if !(across > 0.0 && up > 0.0 && area.is_finite() && area != 0.0) {
      return Lie::Askew;
    }
    let mirrored = area < 0.0;
    // A mirrored image's turn is that of its flipped self, whose side across points the other way.
    let (a, b) = match mirrored {
      true => (-a, -b),
      false => (a, b),
    };
    let nothing = |part: f64, side: f64| part.abs() <= HAIR * side;
    let turn = if nothing(b, across) && nothing(c, up) {
      match (a > 0.0, d > 0.0) {
        (true, true) => Some(0),
        (false, false) => Some(180),
        _ => None,
      }
    } else if nothing(a, across) && nothing(d, up) {
      // Turned clockwise a quarter, an image's top points to the right and its right side down.
      match (b < 0.0, c > 0.0) {
        (true, true) => Some(90),
        (false, false) => Some(270),
        _ => None,
      }
    } else {
      None
    };
    match (mirrored, turn) {
      (false, Some(0)) => Lie::AsKept,
      (false, Some(turn)) => Lie::Turned(turn),
      (true, Some(turn)) => Lie::Mirrored(turn),
      (_, None) => Lie::Askew,
    }
  }
}

pub fn native_layout(doc: &Document, page_num: u32, page_id: ObjectId) -> NativeLayout {
  let geo = page_geometry(doc, page_id);
  let mut layout = PageLayout {
    page: page_num,
    width: geo.width,
    height: geo.height,
    rotate: geo.rotate,
    content_rotation: 0,
    source: TextSource::Native,
    words: Vec::new(),
    lines: Vec::new(),
    images: Vec::new(),
    rulings: Vec::new(),
    warnings: Vec::new(),
  };

  let content = match crate::streams::page_content(doc, page_id, MAX_CONTENT_BYTES) {
    Ok(c) => c,
    Err(e) => {
      layout
        .warnings
        .push(format!("page {page_num}: content stream not decoded: {e}"));
      return NativeLayout {
        layout,
        words: Vec::new(),
        fonts: Vec::new(),
        placements: Vec::new(),
        turn: 0,
        runs: Vec::new(),
        bbox: geo.bbox,
      };
    }
  };
  // Resources with page-tree inheritance; an empty dictionary when the page has none.
  let resources: Dictionary = get_inherited_resources(doc, page_id).unwrap_or_default();

  layout.warnings.extend(
    content
      .unread
      .iter()
      .map(|what| format!("page {page_num}: {what}")),
  );
  let mut interp = Interpreter::new(doc);
  interp.run(&content.bytes, &resources, Matrix::IDENTITY);
  let fonts = interp.font_metas();
  let (raw, runs) = words::glyphs_to_words(&interp.glyphs);
  let (words, lines) = lines_as_they_run(&raw, &runs, &fonts, 0, geo.bbox);
  layout.words = words;
  layout.lines = lines;
  layout.images = interp.images;
  layout.rulings = paths::lines_of(interp.rulings);
  layout.warnings.extend(interp.warnings);
  NativeLayout {
    layout,
    turn: turn_of_most(&raw, &runs),
    words: raw,
    fonts,
    placements: interp.placements,
    runs,
    bbox: geo.bbox,
  }
}

/// A page from its own text, as it reads: in user space where its text runs across it, and
/// otherwise in the frame its text reads upright in, which `content_rotation` names.
pub fn page_layout(doc: &Document, page_num: u32, page_id: ObjectId) -> PageLayout {
  native_layout(doc, page_num, page_id).upright()
}

/// Native layout of every page, in page order.
pub fn extract_layout(doc: &Document) -> Vec<PageLayout> {
  let pages = doc.get_pages();
  let entries: Vec<(u32, ObjectId)> = pages.iter().map(|(&k, &v)| (k, v)).collect();
  let mut out: Vec<PageLayout> = entries
    .par_iter()
    .map(|&(num, id)| page_layout(doc, num, id))
    .collect();
  out.sort_unstable_by_key(|p| p.page);
  out
}

#[cfg(test)]
mod tests;
