use super::*;

fn face(name: &str, bold: bool, italic: bool) -> MissingFont {
  MissingFont {
    name: name.to_owned(),
    bold,
    italic,
    replaces: None,
  }
}

#[test]
fn a_bold_or_italic_of_a_symbol_font_is_no_face_to_miss() {
  // No such faces exist: Word draws the regular one, so there is nothing to supply.
  for name in [
    "Wingdings",
    "wingdings 2",
    "Wingdings 3",
    "Webdings",
    "SYMBOL",
  ] {
    assert!(face(name, true, false).is_styled_symbol(), "{name} bold");
    assert!(face(name, false, true).is_styled_symbol(), "{name} italic");
    assert!(!face(name, false, false).is_styled_symbol(), "{name}");
  }
  assert!(!face("Calibri", true, false).is_styled_symbol());
  assert!(!face("Symbolic Sans", true, true).is_styled_symbol());
}
