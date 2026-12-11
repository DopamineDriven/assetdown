//! Whole conversions, on the public fixtures and on Word files made in code. The machine's
//! fonts are turned off throughout, so every result is the same on every machine.

mod common;

use common::{
  chart_in_text, chart_part, document_xml, docx, docx_at, emf, fixture, p, part, picture,
  picture_holding, png, section, sibling,
};
use docx2pdf::{Error, Limits, Options, PictureCheck, Revisions, convert, convert_unchecked};

fn plain() -> Options {
  Options::new().system_fonts(false).font_cache(false)
}

#[test]
fn a_word_file_built_in_code_becomes_a_pdf() {
  let body = format!("{}{}", p("Delivery Note 60418"), section("", false));
  let out = convert_unchecked(&docx(&body, &[]), &plain()).unwrap();
  assert!(out.pdf.starts_with(b"%PDF-"));
}

#[test]
fn what_is_not_a_word_file_is_an_error_that_says_so() {
  let ole = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0];
  let legacy = convert_unchecked(&ole, &plain()).unwrap_err();
  assert_eq!(
    legacy.to_string(),
    "not a Word document: OLE compound file: a legacy .doc, or a document protected with a password"
  );
  for bytes in [
    Vec::new(),
    b"not a zip".to_vec(),
    sibling("xlsxdown-node/__test__/fixtures/minimal.xlsx"),
  ] {
    let refused = convert_unchecked(&bytes, &plain());
    assert!(matches!(refused, Err(Error::NotDocx(_))), "{refused:?}");
  }
}

#[test]
fn a_public_document_with_wrapped_bitmaps_is_complete() {
  let out = convert(&fixture("Harvati-2003.docx"), &plain()).unwrap();
  assert!(out.report.complete, "{:?}", out.report.reasons);
  assert!(out.pdf.starts_with(b"%PDF-") && out.pages >= 1);
  assert_eq!(
    out.report.pictures,
    PictureCheck {
      expected: 3,
      matched: 3,
      unchecked: 0,
      linked: 0
    }
  );
  assert!(out.report.text.expected > 10_000);
  assert_eq!(out.report.text.missing, 0);
  assert_eq!(out.report.text.missing_characters, []);
  // What Word last recorded for this file.
  assert_eq!(out.report.recorded_pages, Some(8));
}

#[test]
fn ordinary_pictures_are_matched() {
  let out = convert(&fixture("Muscles-of-mastication.docx"), &plain()).unwrap();
  assert_eq!(
    (out.report.pictures.expected, out.report.pictures.matched),
    (7, 7)
  );
}

#[test]
fn characters_no_font_can_draw_are_reported_missing() {
  let out = convert(&fixture("Ongoing-Research-Notes.docx"), &plain()).unwrap();
  assert!(!out.report.complete);
  let text = &out.report.text;
  assert!(text.missing > 0 && text.missing < text.expected);
  assert_eq!(
    text.missing,
    text.missing_characters.iter().map(|m| m.count).sum::<u32>()
  );
  assert_eq!(
    out.report.reasons,
    [format!(
      "letters and digits missing from the PDF: {} of {}",
      text.missing, text.expected
    )]
  );
  // The PDF is still handed back, for the caller to decide what to do with it.
  assert!(out.pdf.starts_with(b"%PDF-") && out.pages >= 1);
}

#[test]
fn hidden_text_and_a_stale_page_number_are_not_expected() {
  let body = format!(
    r#"{}<w:p><w:r><w:rPr><w:vanish/></w:rPr><w:t>HIDDENXYZ</w:t></w:r><w:r><w:t xml:space="preserve"> Packed in Crate Seven</w:t></w:r></w:p>{}"#,
    p("Delivery Note 60418"),
    section(
      r#"<w:footerReference w:type="default" r:id="rId1"/>"#,
      false
    )
  );
  // The footer says "Sheet" and a page number; the number the file stores for it is 9.
  let footer = part(
    "ftr",
    r#"<w:p><w:r><w:t xml:space="preserve">Sheet </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>9</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
  );
  let bytes = docx(&body, &[("word/footer1.xml", footer.as_bytes())]);
  let out = convert(&bytes, &plain()).unwrap();
  assert!(out.report.complete, "{:?}", out.report.reasons);
  // "Delivery Note 60418", "Packed in Crate Seven" and "Sheet": 17, 18 and 5.
  assert_eq!(out.report.text.expected, 40);
  assert_eq!(out.pages, 1);
}

#[test]
fn a_one_page_letter_does_not_expect_its_continuation_header() {
  let body = format!(
    "{}{}",
    p("Balance Owing 2,904.15"),
    section(
      r#"<w:headerReference w:type="default" r:id="rId1"/><w:headerReference w:type="first" r:id="rId2"/>"#,
      true
    )
  );
  let (continued, letterhead) = (
    part("hdr", &p("CONTINUEDQZ")),
    part("hdr", &p("LETTERHEADQZ")),
  );
  let bytes = docx(
    &body,
    &[
      ("word/header1.xml", continued.as_bytes()),
      ("word/header2.xml", letterhead.as_bytes()),
    ],
  );
  let out = convert(&bytes, &plain()).unwrap();
  assert!(out.report.complete, "{:?}", out.report.reasons);
  // "Balance Owing 2,904.15" and "LETTERHEADQZ": 18 and 12.
  assert_eq!(out.report.text.expected, 30);
}

fn tracked() -> Vec<u8> {
  let change = r#"w:author="Supplier" w:date="2026-01-01T00:00:00Z""#;
  let body = format!(
    r#"<w:p><w:r><w:t xml:space="preserve">Terms </w:t></w:r><w:del w:id="1" {change}><w:r><w:delText>overleaf</w:delText></w:r></w:del><w:ins w:id="2" {change}><w:r><w:t>attached</w:t></w:r></w:ins><w:r><w:t xml:space="preserve"> apply here</w:t></w:r></w:p>{}"#,
    section("", false)
  );
  docx(&body, &[])
}

#[test]
fn printed_as_markup_the_deleted_text_is_expected_too() {
  let marked = convert(&tracked(), &plain().revisions(Revisions::Markup)).unwrap();
  assert!(marked.report.complete, "{:?}", marked.report.reasons);
  let last = convert(&tracked(), &plain()).unwrap();
  assert!(last.report.complete, "{:?}", last.report.reasons);
  // "Terms attached apply here" is 22. With "overleaf" beside "attached", each letter is wanted
  // as often as the reading with more of it has it: o, v, r, l, f, and e once more each.
  assert_eq!(last.report.text.expected, 22);
  assert_eq!(marked.report.text.expected, 28);
}

/// Both ways of converting, each as the error it gave, or `None` when it gave a PDF.
fn refusals(bytes: &[u8], options: &Options) -> [Option<Error>; 2] {
  [
    convert(bytes, options).err(),
    convert_unchecked(bytes, options).err(),
  ]
}

#[test]
fn a_document_past_a_bound_is_refused_before_it_is_converted() {
  let limits = Limits {
    entries: 1,
    ..Limits::default()
  };
  for refusal in refusals(&fixture("Harvati-2003.docx"), &plain().limits(limits)) {
    let Some(Error::Refused(why)) = &refusal else {
      panic!("{refusal:?}");
    };
    assert!(why.starts_with("limit exceeded: the package has "), "{why}");
    assert!(why.ends_with(" entries; the limit is 1"), "{why}");
  }
  // The same document within the bounds converts.
  assert_eq!(
    refusals(&fixture("Harvati-2003.docx"), &plain()),
    [None, None]
  );
}

#[test]
fn tables_nested_ten_thousand_deep_are_refused_and_never_reach_the_engine() {
  // The engine overflows its stack on this, which no caller can catch: were it reached, this
  // test would not fail, it would take the whole test run down with it.
  let depth = 10_000;
  let body = format!(
    "{}{}{}{}",
    "<w:tbl><w:tr><w:tc>".repeat(depth),
    p("deep"),
    "</w:tc></w:tr></w:tbl><w:p/>".repeat(depth),
    section("", false)
  );
  let refused = Error::Refused("limit exceeded: content is nested more than 64 levels deep".into());
  assert_eq!(
    refusals(&docx(&body, &[]), &plain()),
    [Some(refused.clone()), Some(refused)]
  );
}

#[test]
fn a_part_that_inflates_past_its_bound_is_refused() {
  // A megabyte in the package, and 65 MiB once inflated.
  let body = format!(
    r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>{}"#,
    " ".repeat(65 << 20),
    section("", false)
  );
  let bytes = docx(&body, &[]);
  assert!(bytes.len() < 1 << 20, "{} bytes", bytes.len());
  for refusal in refusals(&bytes, &plain()) {
    let Some(Error::Refused(why)) = &refusal else {
      panic!("{refusal:?}");
    };
    assert_eq!(
      why,
      &format!(
        "limit exceeded: part word/document.xml inflates past {} bytes",
        64 << 20
      )
    );
  }
}

#[test]
fn a_picture_claiming_more_than_its_bytes_hold_is_refused() {
  // A PNG's first chunk saying 100,000 pixels each way, and nothing behind it.
  let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
  png.extend_from_slice(&[0, 0, 0, 13]);
  png.extend_from_slice(b"IHDR");
  png.extend_from_slice(&100_000u32.to_be_bytes());
  png.extend_from_slice(&100_000u32.to_be_bytes());
  png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
  let body = format!("{}{}", picture(r#"r:embed="rId1""#), section("", false));
  let bytes = docx(&body, &[("word/media/image1.png", &png)]);
  let refused = Error::Refused(format!(
    "word/media/image1.png claims 100000 by 100000 pixels in {} bytes",
    png.len()
  ));
  assert_eq!(
    refusals(&bytes, &plain()),
    [Some(refused.clone()), Some(refused)]
  );
  // A picture that says nothing of its size is no better.
  let bytes = docx(&body, &[("word/media/image1.png", &png[..8])]);
  let unsaid = Error::Refused("word/media/image1.png does not state its size".into());
  assert_eq!(
    refusals(&bytes, &plain()),
    [Some(unsaid.clone()), Some(unsaid)]
  );
}

#[test]
fn a_ceiling_on_pictures_is_off_until_it_is_set() {
  let photographs = fixture("Muscles-of-mastication.docx");
  assert_eq!(refusals(&photographs, &plain()), [None, None]);
  let generous = plain().max_picture_pixels(Some(1 << 28));
  assert_eq!(refusals(&photographs, &generous), [None, None]);
  for refusal in refusals(&photographs, &plain().max_picture_pixels(Some(1))) {
    let Some(Error::Refused(why)) = &refusal else {
      panic!("{refusal:?}");
    };
    assert!(why.starts_with("limit exceeded: word/media/image"), "{why}");
    assert!(why.ends_with(" pixels; the limit is 1"), "{why}");
  }
}

#[test]
fn comments_are_never_expected() {
  let body = format!(
    r#"<w:p><w:commentRangeStart w:id="1"/><w:r><w:t>Supplier</w:t></w:r><w:commentRangeEnd w:id="1"/><w:r><w:commentReference w:id="1"/></w:r></w:p>{}"#,
    section("", false)
  );
  let comments = part(
    "comments",
    &format!(
      r#"<w:comment w:id="1" w:author="Supplier" w:date="2026-01-01T00:00:00Z" w:initials="S">{}</w:comment>"#,
      p("PRIVATEQZ")
    ),
  );
  let bytes = docx(&body, &[("word/comments.xml", comments.as_bytes())]);
  for options in [plain(), plain().revisions(Revisions::Markup)] {
    let out = convert(&bytes, &options).unwrap();
    assert!(out.report.complete, "{:?}", out.report.reasons);
    assert_eq!(out.report.text.expected, 8);
  }
}

#[test]
fn a_linked_picture_is_counted_and_not_wanted() {
  let body = format!(
    "{}{}{}",
    p("Supplier"),
    picture(r#"r:link="rId1""#),
    section("", false)
  );
  let out = convert(
    &docx(&body, &[("https://example.com/a.png", &[])]),
    &plain(),
  )
  .unwrap();
  assert_eq!(
    out.report.pictures,
    PictureCheck {
      expected: 0,
      matched: 0,
      unchecked: 0,
      linked: 1
    }
  );
  assert_eq!(out.report.warnings, ["linked pictures not in the file: 1"]);
  assert!(out.report.complete, "{:?}", out.report.reasons);
}

#[test]
fn a_drawing_is_unchecked() {
  let lines = emf(&[(54, vec![0u8; 8]), (54, vec![0u8; 8])]);
  let body = format!(
    "{}{}{}",
    p("Supplier"),
    picture(r#"r:embed="rId1""#),
    section("", false)
  );
  let out = convert(&docx(&body, &[("word/media/image1.emf", &lines)]), &plain()).unwrap();
  assert_eq!(
    out.report.pictures,
    PictureCheck {
      expected: 0,
      matched: 0,
      unchecked: 1,
      linked: 0
    }
  );
  assert!(!out.report.complete);
  assert_eq!(
    out.report.reasons,
    ["pictures that could not be checked: 1"]
  );
}

#[test]
fn a_package_whose_body_the_engine_would_not_read_is_refused() {
  // The package names a harmless part as its body, which is what the reader reads. The engine
  // opens `word/document.xml` whatever the package says, and here that is the file of tables
  // nested ten thousand deep.
  let depth = 10_000;
  let hostile = document_xml(&format!(
    "{}{}{}{}",
    "<w:tbl><w:tr><w:tc>".repeat(depth),
    p("deep"),
    "</w:tc></w:tr></w:tbl><w:p/>".repeat(depth),
    section("", false)
  ));
  let body = format!("{}{}", p("Delivery Note 60418"), section("", false));
  let bytes = docx_at(
    "word/ok.xml",
    &body,
    &[("!word/document.xml", hostile.as_bytes())],
  );
  let refused =
    Error::Refused("the main part is word/ok.xml; only word/document.xml can be converted".into());
  assert_eq!(
    refusals(&bytes, &plain()),
    [Some(refused.clone()), Some(refused)]
  );
}

#[test]
fn a_part_nothing_names_is_held_to_the_bounds_all_the_same() {
  let body = format!("{}{}", p("Delivery Note 60418"), section("", false));
  let styles = part("styles", &" ".repeat(65 << 20));
  let bytes = docx(&body, &[("!word/styles.xml", styles.as_bytes())]);
  assert!(bytes.len() < 1 << 20, "{} bytes", bytes.len());
  let refused = Error::Refused(format!(
    "limit exceeded: part word/styles.xml inflates past {} bytes",
    64 << 20
  ));
  assert_eq!(
    refusals(&bytes, &plain()),
    [Some(refused.clone()), Some(refused)]
  );
}

#[test]
fn a_part_of_text_the_document_does_not_name_is_refused() {
  // The reader finds its notes, comments, headers, and footers through what the body names.
  // The engine opens them by their usual names, so one of those the body does not name is
  // text the reader never saw.
  let body = format!("{}{}", p("Delivery Note 60418"), section("", false));
  let stray = part("footnotes", "");
  for name in [
    "word/footnotes.xml",
    "word/endnotes.xml",
    "word/comments.xml",
    "word/header7.xml",
    "word/footer1.xml",
  ] {
    let unnamed = format!("!{name}");
    let bytes = docx(&body, &[(unnamed.as_str(), stray.as_bytes())]);
    let refused = Error::Refused(format!(
      "{name} is in the package and the document does not name it"
    ));
    assert_eq!(
      refusals(&bytes, &plain()),
      [Some(refused.clone()), Some(refused)],
      "{name}"
    );
  }
  // A part of another name that nothing names is no text the engine goes looking for.
  let bytes = docx(&body, &[("!word/notes-to-self.xml", stray.as_bytes())]);
  assert_eq!(refusals(&bytes, &plain()), [None, None]);
}

#[test]
fn an_equation_nested_ten_thousand_deep_is_refused() {
  let depth = 10_000;
  let body = format!(
    r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">{}<m:r><m:t>x</m:t></m:r>{}</m:oMath></w:p>{}"#,
    "<m:f><m:num>".repeat(depth),
    "</m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f>".repeat(depth),
    section("", false)
  );
  let refused = Error::Refused("limit exceeded: content is nested more than 64 levels deep".into());
  assert_eq!(
    refusals(&docx(&body, &[]), &plain()),
    [Some(refused.clone()), Some(refused)]
  );
}

#[test]
fn content_the_reader_passed_over_makes_a_result_not_complete() {
  // A file of another format to be brought in, which the reader does not read: whatever the
  // engine makes of it, nothing here can say it is all there.
  let body = format!(
    r#"{}<w:altChunk r:id="rId9"/>{}"#,
    p("Delivery Note 60418"),
    section("", false)
  );
  let out = convert(&docx(&body, &[]), &plain()).unwrap();
  assert!(!out.report.complete);
  assert_eq!(
    out.report.reasons,
    ["the reader left something out: content brought in from other files was left out: 1"]
  );
}

#[test]
fn a_picture_that_stands_in_for_a_drawing_is_unchecked() {
  // An icon as Word stores one: a PNG the document names, and the SVG it stands in for. An
  // engine that can draws the SVG, as lines, and then there is no painted picture to find.
  let svg = r#"<a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId2"/></a:ext></a:extLst>"#;
  let body = format!(
    "{}{}{}",
    p("Supplier"),
    picture_holding(r#"r:embed="rId1""#, svg),
    section("", false)
  );
  let drawing = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><rect width="96" height="96"/></svg>"#;
  let bytes = docx(
    &body,
    &[
      ("word/media/image1.png", &png(96, 96)),
      ("word/media/image2.svg", drawing),
    ],
  );
  let out = convert(&bytes, &plain()).unwrap();
  assert_eq!(
    out.report.pictures,
    PictureCheck {
      expected: 0,
      matched: 0,
      unchecked: 1,
      linked: 0
    }
  );
  assert_eq!(
    out.report.reasons,
    ["pictures that could not be checked: 1"]
  );
}

#[test]
fn a_real_picture_is_wanted_and_found() {
  let body = format!("{}{}", picture(r#"r:embed="rId1""#), section("", false));
  let out = convert(
    &docx(&body, &[("word/media/image1.png", &png(96, 96))]),
    &plain(),
  )
  .unwrap();
  assert!(out.report.complete, "{:?}", out.report.reasons);
  assert_eq!(
    (out.report.pictures.expected, out.report.pictures.matched),
    (1, 1)
  );
}

/// A Word file of one line of text and one chart, of a kind, with or without a title and a
/// legend, converted and checked.
fn charted(kind: &str, title: bool, legend: bool) -> docx2pdf::Report {
  let body = format!(
    "{}{}{}",
    p("Delivery Note 60418"),
    chart_in_text(),
    section("", false)
  );
  let chart = chart_part(kind, title, legend);
  let bytes = docx(&body, &[("word/charts/chart1.xml", chart.as_bytes())]);
  convert(&bytes, &plain()).unwrap().report
}

#[test]
fn a_chart_drawn_with_its_title_and_its_legend_is_complete() {
  for kind in ["bar", "line", "area", "scatter", "radar"] {
    let report = charted(kind, true, true);
    assert!(report.complete, "{kind}: {:?}", report.reasons);
    // "Delivery Note 60418", the title "Crates Packed", and "Supplier" in the legend.
    assert_eq!(report.text.expected, 17 + 12 + 8, "{kind}");
    assert_eq!(report.pictures.unchecked, 0, "{kind}");
  }
}

#[test]
fn a_pie_names_its_slices_in_its_legend_and_not_its_series() {
  for kind in ["pie", "doughnut"] {
    let report = charted(kind, true, true);
    assert!(report.complete, "{kind}: {:?}", report.reasons);
    // The title, and "Seven" and "Eight" in the legend.
    assert_eq!(report.text.expected, 17 + 12 + 10, "{kind}");
  }
}

#[test]
fn a_chart_with_no_legend_is_found_by_its_title() {
  let report = charted("bar", true, false);
  assert!(report.complete, "{:?}", report.reasons);
  assert_eq!(report.text.expected, 17 + 12);
}

#[test]
fn a_chart_the_engine_cannot_draw_is_reported_missing() {
  // The engine draws no stock chart: it leaves the chart out, and says nothing.
  let report = charted("stock", true, true);
  assert!(!report.complete);
  assert_eq!(
    report.reasons,
    ["letters and digits missing from the PDF: 20 of 37"]
  );
}

#[test]
fn a_chart_with_nothing_to_find_it_by_is_unchecked() {
  let report = charted("bar", false, false);
  assert_eq!(report.text.expected, 17);
  assert_eq!(report.pictures.unchecked, 1);
  assert_eq!(report.reasons, ["pictures that could not be checked: 1"]);
}

#[test]
fn a_chart_whose_part_cannot_be_read_is_left_out_and_said_to_be() {
  let body = format!(
    "{}{}{}",
    p("Delivery Note 60418"),
    chart_in_text(),
    section("", false)
  );
  let bytes = docx(&body, &[("word/charts/chart1.xml", b"<c:chartSpace")]);
  let report = convert(&bytes, &plain()).unwrap().report;
  assert!(!report.complete);
  assert!(
    report.reasons[0].starts_with(
      "the reader left something out: word/charts/chart1.xml was left out: malformed package: "
    ),
    "{:?}",
    report.reasons
  );
}
