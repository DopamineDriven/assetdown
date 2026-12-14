use super::*;
use contentdown::TextWord;

fn page(words: &[(f64, f64, f64, f64, &str)], images: &[(f64, f64, f64, f64)]) -> PageLayout {
  PageLayout {
    page: 1,
    width: 612.0,
    height: 792.0,
    rotate: 0,
    content_rotation: 0,
    source: TextSource::Native,
    words: words
      .iter()
      .map(|&(x0, y0, x1, y1, t)| TextWord {
        text: t.into(),
        x0,
        y0,
        x1,
        y1,
        line: 0,
        font_size: None,
        font_name: None,
        bold: None,
        italic: None,
        symbolic: None,
        confidence: None,
      })
      .collect(),
    lines: Vec::new(),
    images: images
      .iter()
      .enumerate()
      .map(|(i, &(x0, y0, x1, y1))| PlacedImage {
        xobject_name: format!("Im{i}"),
        x0,
        y0,
        x1,
        y1,
      })
      .collect(),
    rulings: Vec::new(),
    warnings: Vec::new(),
  }
}

fn origin_box(p: &PageLayout) -> [f64; 4] {
  [0.0, 0.0, p.width, p.height]
}

#[test]
fn coverage_is_measured_against_the_page_box_not_an_origin_box() {
  // a CropBox at [400, 400, 1012, 1192] with the scan filling it and two stamped words on it:
  // clipped to an origin box the scan would cover 17% and the page would wrongly stay Native
  let bbox = [400.0, 400.0, 1012.0, 1192.0];
  let p = page(
    &[
      (440.0, 1160.0, 480.0, 1170.0, "PO"),
      (485.0, 1160.0, 525.0, 1170.0, "4711"),
    ],
    &[(406.0, 406.0, 1006.0, 1186.0)],
  );
  assert_eq!(page_needs_ocr(&p, 1, 0, bbox), OcrDecision::Ocr);
  assert_eq!(
    page_needs_ocr(&p, 1, 0, origin_box(&p)),
    OcrDecision::Native
  );
}

#[test]
fn ocr_score_weighs_words_by_confidence_and_weak_tier2_needs_words_and_confidence() {
  let row = |conf: f64| -> Vec<Word> {
    (0..4)
      .map(|i| {
        let x = f64::from(i) * 10.0;
        word(x, 0.0, x + 8.0, 10.0, Some(conf))
      })
      .collect()
  };
  let (strong, faint) = (row(0.9), row(0.2));
  assert!((ocr_score(&strong) - 3.6).abs() < 1e-9);
  assert!(ocr_score(&strong) > ocr_score(&faint));
  assert_eq!(ocr_score(&[]), 0.0);
  assert!(!tier2_is_weak(&strong));
  assert!(
    tier2_is_weak(&faint),
    "a mean confidence under WEAK_TIER2_CONFIDENCE is weak"
  );
  assert!(
    tier2_is_weak(&strong[..2]),
    "fewer than WEAK_TIER2_WORDS words is weak"
  );
  assert!(
    !tier2_is_weak(&strong[..WEAK_TIER2_WORDS]),
    "exactly WEAK_TIER2_WORDS words is not weak, and such an image votes on the page's turn"
  );
}

/// A reading of this many words, each as sure as `confidence` says.
fn reading(words: usize, confidence: f64) -> Vec<Word> {
  (0..words)
    .map(|i| {
      let x = i as f64 * 10.0;
      word(x, 0.0, x + 8.0, 10.0, Some(confidence))
    })
    .collect()
}

#[test]
fn auto_left_as_it_is_renders_a_thin_reading_only_on_a_page_drawn_with_paths() {
  let usual = AutoRender::default();
  assert_eq!(usual, AutoRender::Usual);
  assert_eq!(Rendering::default(), Rendering::Auto(AutoRender::Usual));
  let (faint, few, sound) = (reading(40, 0.2), reading(2, 0.95), reading(40, 0.6));
  // On a page drawn with paths: under 0.3, or fewer than three words.
  assert!(usual.renders(&faint, true));
  assert!(usual.renders(&few, true));
  assert!(!usual.renders(&sound, true));
  // On any other page a reading is never thin enough, however faint.
  for read in [&faint, &few, &sound] {
    assert!(!usual.renders(read, false));
  }
  // The text path goes by the number of words alone.
  assert!(usual.renders_text(2, true));
  assert!(!usual.renders_text(3, true));
  assert!(!usual.renders_text(0, false));
}

#[test]
fn auto_with_a_threshold_holds_a_page_drawn_any_way_to_it() {
  let below = |confidence: f64, words: usize| AutoRender::Below { confidence, words };
  let (middling, sure) = (reading(40, 0.6), reading(40, 0.9));
  for outline in [false, true] {
    // The threshold is where the caller put it: a reading at 0.6 is rendered under 0.8, and
    // is not under 0.5.
    assert!(below(0.8, 3).renders(&middling, outline));
    assert!(!below(0.5, 3).renders(&middling, outline));
    assert!(!below(0.8, 3).renders(&sure, outline));
    // A reading exactly at the threshold has not fallen below it.
    assert!(!below(0.6, 3).renders(&middling, outline));
    // At 1 every reading is rendered but one that is sure of every word.
    assert!(below(1.0, 3).renders(&sure, outline));
    assert!(!below(1.0, 3).renders(&reading(40, 1.0), outline));
    // The number of words counts by itself: a sure reading of too few is rendered.
    assert!(below(0.0, 50).renders(&sure, outline));
    assert!(!below(0.0, 40).renders(&sure, outline));
    // At nought for both nothing is thin enough, a page that read as nothing included: that
    // page is rendered by its own rule and not by this one.
    assert!(!below(0.0, 0).renders(&[], outline));
    assert!(below(0.0, 1).renders(&[], outline));
    assert!(below(0.5, 0).renders(&[], outline));
    // The text path has no confidences, and goes by the number of words.
    assert!(below(0.9, 10).renders_text(9, outline));
    assert!(!below(0.9, 10).renders_text(10, outline));
  }
  // A mode that is not `Auto` has `Auto` as it is usually set, which it never asks.
  assert_eq!(auto_of(Rendering::Never), AutoRender::Usual);
  assert_eq!(auto_of(Rendering::Always), AutoRender::Usual);
  assert_eq!(auto_of(Rendering::Auto(below(0.8, 3))), below(0.8, 3));
  assert_eq!(
    (AutoRender::USUAL_CONFIDENCE, AutoRender::USUAL_WORDS),
    (0.3, 3)
  );
}

fn word(x0: f64, y0: f64, x1: f64, y1: f64, confidence: Option<f64>) -> Word {
  Word {
    text: "w".into(),
    x0,
    y0,
    x1,
    y1,
    baseline: y0,
    font_size: None,
    font: None,
    confidence,
  }
}

#[test]
fn coverage_rule_sends_stamped_scan_to_ocr() {
  // two stamped words over a full-page scan: 0.2% word area, 97% image area
  let p = page(
    &[
      (40.0, 760.0, 80.0, 770.0, "PO"),
      (85.0, 760.0, 125.0, 770.0, "4711"),
    ],
    &[(6.0, 6.0, 606.0, 786.0)],
  );
  assert_eq!(page_needs_ocr(&p, 1, 0, origin_box(&p)), OcrDecision::Ocr);
}

#[test]
fn outline_text_with_a_logo_and_a_stamp_is_ocr() {
  // two stamped words, a logo covering 1.6% of the page, and thousands of path operators
  let p = page(
    &[
      (40.0, 760.0, 80.0, 770.0, "PO"),
      (85.0, 760.0, 125.0, 770.0, "4711"),
    ],
    &[(44.0, 695.0, 188.0, 750.0)],
  );
  assert_eq!(
    page_needs_ocr(&p, 1, 50_000, origin_box(&p)),
    OcrDecision::Ocr
  );
}

#[test]
fn ruled_cover_sheet_stays_native() {
  // a few words and a table border (dozens of path operators) is still a native page
  let p = page(
    &[
      (50.0, 700.0, 120.0, 712.0, "Cover"),
      (125.0, 700.0, 180.0, 712.0, "sheet"),
    ],
    &[],
  );
  assert_eq!(
    page_needs_ocr(&p, 1, 80, origin_box(&p)),
    OcrDecision::Native
  );
}

#[test]
fn coverage_rule_keeps_sparse_cover_sheet_native() {
  let p = page(
    &[
      (50.0, 700.0, 120.0, 712.0, "Cover"),
      (125.0, 700.0, 180.0, 712.0, "sheet"),
      (50.0, 680.0, 90.0, 692.0, "for"),
      (95.0, 680.0, 160.0, 692.0, "invoice"),
      (165.0, 680.0, 220.0, 692.0, "bundle"),
    ],
    &[],
  );
  assert_eq!(
    page_needs_ocr(&p, 1, 0, origin_box(&p)),
    OcrDecision::Native
  );
}

#[test]
fn min_text_length_still_forces_ocr() {
  let p = page(&[(50.0, 700.0, 120.0, 712.0, "Cover")], &[]);
  assert_eq!(page_needs_ocr(&p, 999, 0, origin_box(&p)), OcrDecision::Ocr);
}

#[test]
fn outline_page_goes_to_render() {
  let p = page(&[], &[]);
  assert_eq!(
    page_needs_ocr(&p, 1, 5_000, origin_box(&p)),
    OcrDecision::RenderOnly
  );
  assert_eq!(page_needs_ocr(&p, 1, 0, origin_box(&p)), OcrDecision::Ocr);
}

#[test]
fn merge_drops_ocr_duplicates_of_native_words() {
  let native = vec![word(0.0, 0.0, 10.0, 10.0, None)];
  let ocr = vec![
    word(1.0, 1.0, 10.0, 10.0, Some(0.9)),
    word(50.0, 50.0, 60.0, 60.0, Some(0.8)),
  ];
  let (merged, dropped) = merge_native_and_ocr(native, ocr);
  assert_eq!(dropped, 1);
  assert_eq!(merged.len(), 2);
  assert_eq!(merged[0].confidence, None, "native word first, kept as is");
  assert_eq!(
    merged[1].confidence,
    Some(0.8),
    "the disjoint OCR word survives"
  );
}

/// A document of one page whose own content has no text: it draws a form, and "Invoice 42" is
/// set inside the form, in a font the form brings with it.
fn text_inside_a_form() -> Document {
  use lopdf::content::{Content, Operation};
  use lopdf::{Object, Stream, dictionary};

  let op = |name: &str, operands: Vec<Object>| Operation::new(name, operands);
  let mut doc = Document::with_version("1.7");
  let pages_id = doc.new_object_id();
  let font = doc
    .add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
  let form_ops = vec![
    op("BT", vec![]),
    op("Tf", vec!["F9".into(), 10.into()]),
    op("Td", vec![100.into(), 700.into()]),
    op("Tj", vec![Object::string_literal("Invoice 42")]),
    op("ET", vec![]),
  ];
  let form = doc.add_object(Stream::new(
    dictionary! {
      "Type" => "XObject", "Subtype" => "Form",
      "BBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
      "Resources" => Object::Dictionary(dictionary! {
        "Font" => Object::Dictionary(dictionary! { "F9" => Object::Reference(font) }),
      }),
    },
    Content {
      operations: form_ops,
    }
    .encode()
    .unwrap(),
  ));
  let draws = Content {
    operations: vec![
      op("q", vec![]),
      op("Do", vec!["Fx".into()]),
      op("Q", vec![]),
    ],
  };
  let content = doc.add_object(Stream::new(dictionary! {}, draws.encode().unwrap()));
  let page = doc.add_object(dictionary! {
    "Type" => "Page", "Parent" => Object::Reference(pages_id),
    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    "Contents" => Object::Reference(content),
    "Resources" => Object::Dictionary(dictionary! {
      "XObject" => Object::Dictionary(dictionary! { "Fx" => Object::Reference(form) }),
    }),
  });
  doc.objects.insert(
    pages_id,
    Object::Dictionary(
      dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1 },
    ),
  );
  let catalog =
    doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => Object::Reference(pages_id) });
  doc.trailer.set("Root", Object::Reference(catalog));
  doc
}

#[test]
fn a_page_whose_text_is_inside_a_form_gives_that_text_and_is_not_recognized() {
  let doc = text_inside_a_form();
  let pages = extract_text_with_ocr(&doc, &[], "eng", 5, 1, 300, Rendering::Never);
  let [page] = pages.as_slice() else {
    panic!("one page was made, and {} came back", pages.len());
  };
  assert_eq!((page.page, page.text.as_str()), (1, "Invoice 42"));
  assert_eq!(page.source, TextSource::Native);
}

/// A document of one page whose three lines of text run up the page, each further right than
/// the one before it: a page laid out on its side.
fn text_running_up_the_page() -> Document {
  use lopdf::content::{Content, Operation};
  use lopdf::{Object, Stream, dictionary};

  let op = |name: &str, operands: Vec<Object>| Operation::new(name, operands);
  let said = [
    "Delivery Note 60418",
    "Packed in Crate Seven",
    "Balance Owing 2,904.15",
  ];
  let operations = said
    .iter()
    .zip(0i64..)
    .flat_map(|(text, line)| {
      vec![
        op("BT", vec![]),
        op("Tf", vec!["F1".into(), 12.into()]),
        op(
          "Tm",
          vec![
            0.into(),
            1.into(),
            (-1).into(),
            0.into(),
            (100 + 24 * line).into(),
            100.into(),
          ],
        ),
        op("Tj", vec![Object::string_literal(*text)]),
        op("ET", vec![]),
      ]
    })
    .collect::<Vec<_>>();
  let mut doc = Document::with_version("1.7");
  let pages_id = doc.new_object_id();
  let font = doc
    .add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
  let content = doc.add_object(Stream::new(
    dictionary! {},
    Content { operations }.encode().unwrap(),
  ));
  let page = doc.add_object(dictionary! {
    "Type" => "Page", "Parent" => Object::Reference(pages_id),
    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    "Contents" => Object::Reference(content),
    "Resources" => Object::Dictionary(dictionary! {
      "Font" => Object::Dictionary(dictionary! { "F1" => Object::Reference(font) }),
    }),
  });
  doc.objects.insert(
    pages_id,
    Object::Dictionary(
      dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1 },
    ),
  );
  let catalog =
    doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => Object::Reference(pages_id) });
  doc.trailer.set("Root", Object::Reference(catalog));
  doc
}

#[test]
fn a_page_whose_own_text_runs_up_it_is_given_the_way_it_reads_and_is_not_recognized() {
  let doc = text_running_up_the_page();
  let said = "Delivery Note 60418\nPacked in Crate Seven\nBalance Owing 2,904.15";

  let pages = extract_text_with_ocr(&doc, &[], "eng", 5, 1, 300, Rendering::Never);
  let [page] = pages.as_slice() else {
    panic!("one page was made, and {} came back", pages.len());
  };
  assert_eq!(
    (page.text.as_str(), page.source),
    (said, TextSource::Native)
  );

  // The layout is the one the base reader gives: the page turned to where its text is
  // upright, once, with nothing read from a picture to turn it again. It is the same whether
  // the page is one that was asked for or one that was left to its own text.
  let own = page_layout(&doc, 1, *doc.get_pages().get(&1).expect("the page"));
  assert_eq!(
    (own.content_rotation, own.width, own.height),
    (90, 792.0, 612.0)
  );
  for only in [None, Some(&[2u32][..])] {
    let pages = extract_layout_with_ocr(&doc, &[], "eng", 5, 1, 300, Rendering::Never, only);
    assert_eq!(pages, std::slice::from_ref(&own));
  }
  let lines: Vec<&str> = own.lines.iter().map(|line| line.text.as_str()).collect();
  assert_eq!(lines.join("\n"), said);
}
