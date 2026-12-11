//! What a conversion says about itself.

/// A font face the document asks for that was not found: not among the fonts the caller
/// passed, the folders the caller named, the machine's fonts, or the fonts the document embeds.
/// The engine drew the text in another face; it does not say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingFont {
  /// The family to supply.
  pub name: String,
  pub bold: bool,
  pub italic: bool,
  /// The document's own name for the font, when Word draws `name` in its place: Helvetica is
  /// drawn as Arial, Times as Times New Roman, and Courier as Courier New.
  pub replaces: Option<String>,
}

/// A letter or a digit the source has more of than the PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingCharacter {
  /// In lower case, and in its compatibility form.
  pub character: char,
  /// How many more the source has.
  pub count: u32,
}

/// How the text of the PDF compares with the text Word would print.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextCheck {
  /// The letters and digits Word would print.
  pub expected: u32,
  /// How many of them the PDF does not have.
  pub missing: u32,
  /// Which ones, the most lacking first.
  pub missing_characters: Vec<MissingCharacter>,
}

/// How the pictures the PDF paints compare with the pictures the document uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PictureCheck {
  /// The places the document uses a bitmap picture: an ordinary one, or a metafile that wraps
  /// one bitmap. A picture in a header or a footer counts once.
  pub expected: u32,
  /// How many of those a picture painted in the PDF answers for.
  pub matched: u32,
  /// Pictures the check cannot verify: a true drawing, which an engine sets as lines, and a
  /// format the reader does not know.
  pub unchecked: u32,
  /// Pictures the document links to and does not hold. They are not expected.
  pub linked: u32,
}

/// Whether everything Word would print from a document is in the PDF made from it.
///
/// The check sees what is missing. It does not see what is badly placed: a picture laid over
/// text, or run off the page, is present all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
  /// Nothing the check looks for is missing: the text is whole, every bitmap picture is
  /// matched, no picture went unchecked, and the reader left nothing out of the source.
  pub complete: bool,
  /// Why not, one line for each reason. Empty when `complete`.
  pub reasons: Vec<String>,
  pub text: TextCheck,
  pub pictures: PictureCheck,
  /// The font faces the document asks for that were not found. A missing font changes how a
  /// page looks; it makes the result not complete only when it costs a character.
  pub fonts: Vec<MissingFont>,
  /// The page count Word last recorded in the file, to hold against the PDF's. It can be stale.
  pub recorded_pages: Option<u32>,
  /// Worth knowing, and no reason to doubt the PDF.
  pub warnings: Vec<String>,
}

/// Symbol fonts, which have one face each.
const SYMBOL_FAMILIES: [&str; 5] = [
  "Wingdings",
  "Wingdings 2",
  "Wingdings 3",
  "Webdings",
  "Symbol",
];

impl MissingFont {
  /// A bold or an italic of a symbol font. No such face exists to be found: Word draws the
  /// regular one, so this is nothing a caller can supply.
  pub(crate) fn is_styled_symbol(&self) -> bool {
    (self.bold || self.italic)
      && SYMBOL_FAMILIES
        .iter()
        .any(|family| self.name.eq_ignore_ascii_case(family))
  }
}

#[cfg(test)]
mod tests;
