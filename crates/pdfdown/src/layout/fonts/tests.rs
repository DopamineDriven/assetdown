use super::*;
use lopdf::{Stream, dictionary};

#[test]
fn subset_prefix_is_stripped_only_when_well_formed() {
  assert_eq!(
    strip_subset_prefix("ABCDEF+Helvetica-Bold"),
    "Helvetica-Bold"
  );
  assert_eq!(strip_subset_prefix("Helvetica+Bold"), "Helvetica+Bold");
  assert_eq!(strip_subset_prefix("Helvetica"), "Helvetica");
}

#[test]
fn standard14_font_without_widths_uses_builtin_metrics() {
  let doc = Document::with_version("1.7");
  let font = dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold" };
  let f = load_font(&doc, &font);
  assert_eq!(f.width_source, WidthSource::Standard14);
  assert!(f.bold);
  assert_eq!(f.width(b'A' as u32), 0.722);
  assert_eq!(f.width(200), 0.5, "outside the table: default half em");
  assert_eq!(f.decode(b"A"), "A");
  assert!((f.ascent - 0.718).abs() < 1e-9);
}

#[test]
fn simple_font_widths_and_descriptor_flags() {
  let mut doc = Document::with_version("1.7");
  let desc = doc.add_object(dictionary! {
      "Type" => "FontDescriptor", "Flags" => 1 << 18, "Ascent" => 900, "Descent" => -250, "MissingWidth" => 400,
    });
  let font = dictionary! {
    "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "ABCDEF+Lato",
    "FirstChar" => 65, "Widths" => vec![600.into(), 700.into()], "FontDescriptor" => Object::Reference(desc),
  };
  let f = load_font(&doc, &font);
  assert_eq!(f.name, "Lato");
  assert_eq!(f.width_source, WidthSource::Metric);
  assert!(f.bold, "ForceBold flag");
  assert!(!f.italic);
  assert_eq!(f.width(65), 0.6);
  assert_eq!(f.width(66), 0.7);
  assert_eq!(f.width(67), 0.4, "MissingWidth");
  assert!((f.ascent - 0.9).abs() < 1e-9 && (f.descent + 0.25).abs() < 1e-9);
}

#[test]
fn barcode_font_is_symbolic() {
  let doc = Document::with_version("1.7");
  let dict =
    dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "IDAutomationHC39M" };
  let f = load_font(&doc, &dict);
  assert!(f.symbolic, "barcode glyphs are bars, not letters");
  assert!(
    f.weight_known,
    "a named font has a known weight even when it is regular"
  );
  assert!(!f.bold);
  let dict = dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "LibreBarcode128-Regular" };
  assert!(load_font(&doc, &dict).symbolic);
  let dict = dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "UPC-A" };
  assert!(load_font(&doc, &dict).symbolic);
  let dict =
    dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Cupcake-Regular" };
  assert!(
    !load_font(&doc, &dict).symbolic,
    "a word that merely contains \"upc\" is not a barcode font"
  );
  let dict =
    dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Free3of9Extended" };
  assert!(load_font(&doc, &dict).symbolic);
}

#[test]
fn anonymous_cid_font_has_unknown_weight() {
  // Microsoft Print To PDF names its fonts CIDFont+F1, CIDFont+F2, …: nothing about weight or style.
  let doc = Document::with_version("1.7");
  let dict = dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "CIDFont+F1" };
  let f = load_font(&doc, &dict);
  assert!(!f.weight_known);
  assert!(!f.symbolic);
  let dict =
    dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "ABCDEE+CIDFont+F3" };
  assert!(
    !load_font(&doc, &dict).weight_known,
    "subset prefix stripped first"
  );
  let dict = dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "F2" };
  assert!(!load_font(&doc, &dict).weight_known);
}

#[test]
fn anonymous_font_with_descriptor_evidence_keeps_its_weight() {
  let mut doc = Document::with_version("1.7");
  let desc = doc.add_object(
    dictionary! { "Type" => "FontDescriptor", "FontName" => "CIDFont+F1", "FontWeight" => 700 },
  );
  let dict = dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "CIDFont+F1", "FontDescriptor" => Object::Reference(desc) };
  let f = load_font(&doc, &dict);
  assert!(f.weight_known, "FontWeight is evidence");
  assert!(f.bold);
}

#[test]
fn helvetica_bold_keeps_known_weight() {
  let doc = Document::with_version("1.7");
  let dict = dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold" };
  let f = load_font(&doc, &dict);
  assert!(f.weight_known && f.bold && !f.symbolic);
}

#[test]
fn cid_width_array_handles_both_forms() {
  let doc = Document::with_version("1.7");
  let mut out = HashMap::new();
  let w = vec![
    Object::Integer(1),
    Object::Array(vec![500.into(), 600.into()]),
    Object::Integer(10),
    Object::Integer(12),
    Object::Integer(250),
  ];
  parse_cid_widths(&doc, &w, &mut out);
  assert_eq!(out.get(&1), Some(&0.5));
  assert_eq!(out.get(&2), Some(&0.6));
  assert_eq!(out.get(&10), Some(&0.25));
  assert_eq!(out.get(&12), Some(&0.25));
  assert_eq!(out.get(&13), None);
}

#[test]
fn type0_font_is_two_byte_with_default_width() {
  let mut doc = Document::with_version("1.7");
  let desc_font = doc.add_object(dictionary! {
    "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "ABCDEF+Roboto", "DW" => 700,
    "W" => vec![Object::Integer(36), Object::Array(vec![640.into()])],
  });
  let font = dictionary! {
    "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "ABCDEF+Roboto", "Encoding" => "Identity-H",
    "DescendantFonts" => vec![Object::Reference(desc_font)],
  };
  let f = load_font(&doc, &font);
  assert!(f.two_byte);
  assert_eq!(f.width(36), 0.64);
  assert_eq!(f.width(37), 0.7);
}

#[test]
fn to_unicode_wins_over_a_differences_encoding_lopdf_cannot_build() {
  // Acrobat PDFMaker: custom codes 28..31 named /ygrave /lacute /pdotaccent /idotaccent over
  // WinAnsi; lopdf knows no /idotaccent and drops the whole encoding for StandardEncoding,
  // while the ToUnicode map says exactly what every code is.
  let mut doc = Document::with_version("1.7");
  let cmap = doc.add_object(Stream::new(
      dictionary! {},
      b"1 begincodespacerange <00> <FF> endcodespacerange\n6 beginbfchar <1C> <1EF3> <1D> <013A> <1E> <1E57> <1F> <0069> <44> <0044> <9A> <0161> endbfchar\n".to_vec(),
    ));
  let font = dictionary! {
    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "NDVFQS+SFProDisplay-Bold",
    "Encoding" => dictionary! {
      "BaseEncoding" => "WinAnsiEncoding",
      "Differences" => vec![Object::Integer(28), "ygrave".into(), "lacute".into(), "pdotaccent".into(), "idotaccent".into()]
    },
    "ToUnicode" => Object::Reference(cmap)
  };
  let f = load_font(&doc, &font);
  assert_eq!(f.decode(b"\x1f"), "i");
  assert_eq!(f.decode(b"\x1c"), "\u{1EF3}");
  assert_eq!(
    f.decode(b"\x9a"),
    "\u{0161}",
    "WinAnsi's upper range survives through the map"
  );
  assert_eq!(f.decode(b"D"), "D");
  assert_eq!(
    f.decode(b"a"),
    "a",
    "a code the map omits still decodes through the encoding"
  );
}

#[test]
fn ultra_fett_and_semibold_names_are_bold_but_ultralight_is_not() {
  let doc = Document::with_version("1.7");
  let bold = |base: &str| {
    load_font(
      &doc,
      &dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => base },
    )
    .bold
  };
  assert!(bold("USNFKE+GothamCond-Ultra"));
  assert!(bold("Sohne-Halbfett"), "Halbfett is 600");
  assert!(bold("Sohne-Fett"));
  assert!(bold("NotoSansJP-SemiBold"));
  assert!(bold("Lato-DemiBold"));
  assert!(!bold("Gotham-UltraLight"));
  assert!(!bold("Gotham-Ultra-Thin"));
  assert!(!bold("NotoSerifKR-Medium"));
  assert!(!bold("Sohne-Kraftig"), "500 is not bold");
}

/// A font whose encoding dictionary is `encoding`.
fn courier(encoding: Dictionary) -> Dictionary {
  dictionary! {
    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier",
    "Encoding" => encoding,
  }
}

/// What a font makes of these codes, one byte each.
fn read(font: &FontInfo<'_>, codes: &[u8]) -> String {
  codes.iter().map(|&code| font.decode(&[code])).collect()
}

/// Codes as a mainframe numbers them: a space at 64, capitals from 193, digits from 240.
fn mainframe_codes() -> Vec<Object> {
  vec![
    64.into(),
    "space".into(),
    193.into(),
    "A".into(),
    "B".into(),
    "C".into(),
    241.into(),
    "one".into(),
    "two".into(),
  ]
}

#[test]
fn an_entry_of_an_encoding_dictionary_written_as_a_reference_is_read_as_what_it_refers_to() {
  // A converter of mainframe print files writes the table of what each code is as an object
  // of its own, and points the encoding at it. lopdf reads the table only where the
  // dictionary holds it, and takes the font for StandardEncoding otherwise.
  let mut doc = Document::with_version("1.4");
  let table = doc.add_object(Object::Array(mainframe_codes()));
  let by_reference = courier(dictionary! {
    "Type" => "Encoding", "Differences" => Object::Reference(table),
  });
  let codes = [0xC3, 0xC1, 0xC2, 0x40, 0xF1, 0xF2];
  assert_eq!(read(&load_font(&doc, &by_reference), &codes), "CAB 12");
  // Written in the dictionary, the same table reads the same.
  let in_place = courier(dictionary! {
    "Type" => "Encoding", "Differences" => mainframe_codes(),
  });
  let read_in_place = load_font(&doc, &in_place);
  assert_eq!(read(&read_in_place, &codes), "CAB 12");
  // And is read as it always was: only a dictionary lopdf cannot read as it stands is read
  // again. One that states a base encoding and no table is no such dictionary.
  assert!(read_in_place.table.is_none());
  let base_only = courier(dictionary! {
    "Type" => "Encoding", "BaseEncoding" => "WinAnsiEncoding",
  });
  assert!(load_font(&doc, &base_only).table.is_none());
  // Code for code the two fonts agree, the codes neither table names among them.
  let read_by_reference = load_font(&doc, &by_reference);
  for code in 0..=u8::MAX {
    assert_eq!(
      read_by_reference.decode(&[code]),
      read_in_place.decode(&[code]),
      "code {code}"
    );
  }

  // The encoding the differences are laid over may be a reference too: code 154 is a letter
  // in WinAnsiEncoding, and nothing in StandardEncoding.
  let base = doc.add_object(Object::Name(b"WinAnsiEncoding".to_vec()));
  let over_a_reference = courier(dictionary! {
    "Type" => "Encoding", "BaseEncoding" => Object::Reference(base),
    "Differences" => Object::Reference(table),
  });
  let font = load_font(&doc, &over_a_reference);
  assert_eq!(read(&font, &[0x9A, 0xC2]), "\u{0161}B");

  // So may it be where the table is written in the dictionary, and where there is none.
  for encoding in [
    dictionary! {
      "Type" => "Encoding", "BaseEncoding" => Object::Reference(base),
      "Differences" => mainframe_codes(),
    },
    dictionary! { "Type" => "Encoding", "BaseEncoding" => Object::Reference(base) },
  ] {
    assert_eq!(
      read(&load_font(&doc, &courier(encoding)), &[0x9A]),
      "\u{0161}"
    );
  }

  // A reference to nothing leaves the font as it was read before.
  let to_nothing = courier(dictionary! {
    "Type" => "Encoding", "Differences" => Object::Reference((999, 0)),
  });
  assert_eq!(read(&load_font(&doc, &to_nothing), b"AB"), "AB");
}

#[test]
fn a_font_s_own_map_to_unicode_is_believed_before_an_encoding_read_through_a_reference() {
  let mut doc = Document::with_version("1.4");
  let table = doc.add_object(Object::Array(mainframe_codes()));
  let cmap = doc.add_object(Stream::new(
    dictionary! {},
    b"1 begincodespacerange <00> <FF> endcodespacerange\n1 beginbfchar <C3> <0058> endbfchar\n"
      .to_vec(),
  ));
  let mut font = courier(dictionary! {
    "Type" => "Encoding", "Differences" => Object::Reference(table),
  });
  font.set("ToUnicode", Object::Reference(cmap));
  // The map speaks for the code it lists, and the encoding for the rest.
  assert_eq!(read(&load_font(&doc, &font), &[0xC3, 0xC1]), "XA");
}

#[test]
fn a_glyph_name_the_list_does_not_hold_costs_a_font_that_one_code_and_not_its_whole_table() {
  // lopdf drops the whole table of differences, and the base encoding with it, over one name
  // its list of glyphs does not hold. Here the codes on either side of such a name keep
  // what the table says of them.
  let doc = Document::with_version("1.4");
  let font = courier(dictionary! {
    "Type" => "Encoding", "BaseEncoding" => "WinAnsiEncoding",
    "Differences" => vec![
      65.into(), "B".into(), "glyph0412".into(), "A".into(),
    ],
  });
  let f = load_font(&doc, &font);
  assert_eq!(read(&f, &[65, 67]), "BA");
  // The code under the unknown name reads as it did before, when the table was dropped.
  assert_eq!(read(&f, &[66]), "B");
  // A code the table does not name reads through the base encoding the dictionary states,
  // and no longer through StandardEncoding: 154 is a letter in the one and nothing in the other.
  assert_eq!(read(&f, &[0x9A, b'z']), "\u{0161}z");

  // The same, where the table is an object of its own.
  let mut doc = Document::with_version("1.4");
  let table = doc.add_object(Object::Array(vec![
    65.into(),
    "B".into(),
    "glyph0412".into(),
    "A".into(),
  ]));
  let font = courier(dictionary! {
    "Type" => "Encoding", "Differences" => Object::Reference(table),
  });
  assert_eq!(read(&load_font(&doc, &font), &[65, 66, 67]), "BBA");
}

#[test]
fn a_glyph_name_that_spells_out_its_code_point_is_read_by_the_rule_for_such_names() {
  // Names no list holds, and that need none: `uni` and code units of four digits, `u` and a
  // code point of four to six, a suffix after a period that is no part of the name, and
  // parts joined by underscores.
  let doc = Document::with_version("1.4");
  let named = |names: &[&str]| {
    let mut differences: Vec<Object> = vec![65.into()];
    differences.extend(names.iter().map(|&name| Object::from(name)));
    let font = courier(dictionary! { "Type" => "Encoding", "Differences" => differences });
    let codes: Vec<u8> = (65..).take(names.len()).collect();
    read(&load_font(&doc, &font), &codes)
  };
  assert_eq!(
    named(&["uni0416", "u1F600", "uni00410042"]),
    "\u{0416}\u{1F600}AB"
  );
  assert_eq!(
    named(&["B.alt", "f_i", "uni0041.sc", "T_uni0068"]),
    "BfiATh"
  );
  // What does not follow the rule is no name: half of a surrogate pair, too few digits, a
  // code point past the last, digits in small letters, no digits at all, and nothing before
  // the period. Each code reads as it did before.
  assert_eq!(
    named(&[
      "uniD800", "uni41", "u110000", "uni00e9", "u41", "uni", ".notdef", "u00e9"
    ]),
    "ABCDEFGH"
  );
}

#[test]
fn a_table_of_differences_is_read_as_far_as_it_is_well_formed() {
  // A code past the last a byte can hold names nothing, and the names after it are dropped
  // until the table states a code again. One name the list does not hold sends the table
  // down this road at all.
  let doc = Document::with_version("1.4");
  let font = courier(dictionary! {
    "Type" => "Encoding",
    "Differences" => vec![
      65.into(), "glyph0412".into(),
      300.into(), "Z".into(),
      67.into(), "X".into(), Object::Null, "Y".into(),
      255.into(), "A".into(), "B".into(),
    ],
  });
  let f = load_font(&doc, &font);
  assert_eq!(read(&f, &[67, 68]), "XY");
  assert_eq!(read(&f, &[255]), "A");
  // The name after the last code a byte can hold is not carried round to the first.
  assert_eq!(read(&f, &[0]), "\u{0}");
}
