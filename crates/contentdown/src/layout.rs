//! What a caller receives for a page: its words, lines and image placements.

/// The deepest tier of the OCR cascade that ran for a page: `Native` when the
/// page's own glyphs were the page, `Ocr` when its embedded rasters were OCR'd,
/// `Rendered` when the page was rasterized and OCR'd (only with the `render`
/// feature). A hybrid page keeps its native words alongside the OCR words and
/// still reports the OCR tier, even when that tier added no words; tell the
/// two apart by `confidence`, which only OCR words carry, and see the "native
/// words kept" warnings. Present in every build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSource {
  Native,
  Ocr,
  Rendered,
}

/// One word with its box in PDF user space (points, y up).
#[derive(Debug, Clone, PartialEq)]
pub struct TextWord {
  pub text: String,
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
  /// Index into `PageLayout.lines`.
  pub line: u32,
  /// Native only: font size in user space (after the CTM), in points.
  pub font_size: Option<f64>,
  /// Native only: base font name with any subset prefix stripped.
  pub font_name: Option<String>,
  /// Native: from the font descriptor and name; absent when the font gives no weight evidence
  /// (anonymous names such as `CIDFont+F1`) and for OCR words.
  pub bold: Option<bool>,
  pub italic: Option<bool>,
  /// Native only: true when the word is set in a barcode font, so its glyphs are bars, not letters.
  pub symbolic: Option<bool>,
  /// OCR only: Tesseract word confidence, 0..1.
  pub confidence: Option<f64>,
}

/// Words sharing a baseline band, left to right. `first_word` / `word_count`
/// address a contiguous slice of `PageLayout.words`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
  pub text: String,
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
  pub first_word: u32,
  pub word_count: u32,
}

/// Where an image XObject was painted: the unit square under the CTM at the
/// `Do` operator, as an axis-aligned box in user space.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedImage {
  pub xobject_name: String,
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
}

/// A straight line a page draws across it or up it: a rule of a table, a side of a box, the
/// line under a heading. It is in the frame the page's words are in. One that runs across the
/// page has `y0 == y1` and one that runs up it has `x0 == x1`, and the lesser end comes first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruling {
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageLayout {
  pub page: u32,
  /// CropBox (fallback MediaBox) size in points. Coordinates in `words`,
  /// `lines` and `images` are raw user space, not shifted to this box's origin,
  /// on a page whose `content_rotation` is 0. On any other they are in the frame
  /// turned by it, and `width` and `height` are that frame's.
  pub width: f64,
  pub height: f64,
  /// `/Rotate`, reported and not applied.
  pub rotate: u32,
  /// Clockwise degrees (0, 90, 180, 270) the page was turned so its text reads
  /// upright. Every word, line and image placement is expressed in that turned
  /// frame, which is the page turned about its box with the box's origin kept,
  /// and `width` and `height` swap for a quarter turn.
  ///
  /// For a `Native` page it is the way the page's own text runs: the turn that
  /// the most characters of it read at, so 0 unless more of the page runs up it,
  /// down it, or backwards than runs across it. A word that runs another way
  /// than its page is one word still, and lies on its side in the frame.
  ///
  /// For a page the OCR tiers read it is the turn carrying the most confident
  /// OCR text across the page's images (the tiles of a tiled scan vote
  /// together). An image with more than a few words that reads upright at a
  /// different turn is named in a warning: its words read sideways in the page
  /// frame. The render tier reads the page as displayed, so its turn includes
  /// `/Rotate`.
  ///
  /// For any page, displayed coordinates are this frame turned clockwise by
  /// `rotate - content_rotation` (mod 360).
  pub content_rotation: u32,
  /// Deepest cascade tier that ran: `Native`, or `Ocr` / `Rendered` on a page
  /// whose native words (if any) were kept alongside the OCR words.
  pub source: TextSource,
  pub words: Vec<TextWord>,
  pub lines: Vec<TextLine>,
  pub images: Vec<PlacedImage>,
  /// The straight lines the page draws, across it and up it, joined where they run on from
  /// each other: those that run across first, from the top of the page down. Only a page
  /// that says what it draws has any (a PDF's own drawing): a recognized page, and a page
  /// laid out from a document that is not a drawing, has none.
  pub rulings: Vec<Ruling>,
  pub warnings: Vec<String>,
}
