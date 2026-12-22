use super::*;
use contentdown::Ruling;
use lopdf::content::{Content, Operation};
use lopdf::{Stream, dictionary};
/// One-page document with Helvetica as /F1 and the given content operations.
fn doc_with_content(ops: Vec<Operation>) -> (Document, ObjectId) {
  let mut doc = Document::with_version("1.7");
  let pages_id = doc.new_object_id();
  let font_id = doc
    .add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
  let content = Content { operations: ops };
  let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
  let resources = dictionary! { "Font" => Object::Dictionary(dictionary! { "F1" => Object::Reference(font_id) }) };
  let page_id = doc.add_object(dictionary! {
    "Type" => "Page", "Parent" => Object::Reference(pages_id),
    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    "Contents" => Object::Reference(content_id), "Resources" => Object::Dictionary(resources),
  });
  doc.objects.insert(
    pages_id,
    Object::Dictionary(
      dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page_id)], "Count" => 1 },
    ),
  );
  let catalog =
    doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => Object::Reference(pages_id) });
  doc.trailer.set("Root", Object::Reference(catalog));
  (doc, page_id)
}

fn op(name: &str, operands: Vec<Object>) -> Operation {
  Operation::new(name, operands)
}

fn text_ops(size: f64, x: f64, y: f64, text: &str) -> Vec<Operation> {
  vec![
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), size.into()]),
    op("Td", vec![x.into(), y.into()]),
    op("Tj", vec![Object::string_literal(text)]),
    op("ET", vec![]),
  ]
}

fn close(a: f64, b: f64) -> bool {
  (a - b).abs() < 1e-6
}

#[test]
fn helvetica_words_land_where_the_metrics_say() {
  let (doc, page) = doc_with_content(text_ops(12.0, 100.0, 700.0, "Hello World"));
  let l = page_layout(&doc, 1, page);
  assert_eq!(l.source, TextSource::Native);
  assert_eq!((l.width, l.height, l.rotate), (612.0, 792.0, 0));
  assert_eq!(l.lines.len(), 1);
  assert_eq!(l.lines[0].text, "Hello World");
  assert_eq!(l.words.len(), 2);
  let hello = &l.words[0];
  // H e l l o = 722 + 556 + 222 + 222 + 556 = 2278 /1000 * 12
  assert!(close(hello.x0, 100.0));
  assert!(close(hello.x1, 100.0 + 2.278 * 12.0));
  assert!(close(hello.y0, 700.0 - 0.207 * 12.0));
  assert!(close(hello.y1, 700.0 + 0.718 * 12.0));
  assert_eq!(hello.font_size, Some(12.0));
  assert_eq!(hello.font_name.as_deref(), Some("Helvetica"));
  assert_eq!(hello.bold, Some(false));
  // "World" starts after the space (278)
  assert!(close(l.words[1].x0, 100.0 + (2.278 + 0.278) * 12.0));
  assert_eq!(l.words[1].line, 0);
}

#[test]
fn lines_come_out_top_to_bottom_regardless_of_stream_order() {
  let mut ops = text_ops(10.0, 50.0, 100.0, "footer");
  ops.extend(text_ops(10.0, 50.0, 700.0, "header"));
  ops.extend(text_ops(10.0, 50.0, 400.0, "body text"));
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  assert_eq!(
    l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
    ["header", "body text", "footer"]
  );
  assert_eq!(
    l.words.iter().map(|w| w.line).collect::<Vec<_>>(),
    [0, 1, 1, 2]
  );
  assert_eq!(l.lines[1].first_word, 1);
  assert_eq!(l.lines[1].word_count, 2);
}

#[test]
fn ctm_scales_positions_and_font_size() {
  let mut ops = vec![op(
    "cm",
    vec![2.into(), 0.into(), 0.into(), 2.into(), 10.into(), 20.into()],
  )];
  ops.extend(text_ops(12.0, 100.0, 300.0, "A"));
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  let a = &l.words[0];
  assert!(close(a.x0, 210.0));
  assert!(close(a.x1, 210.0 + 0.667 * 24.0));
  assert_eq!(a.font_size, Some(24.0));
  assert!(close(a.y0, 620.0 - 0.207 * 24.0));
}

#[test]
fn tj_adjustments_split_words_only_when_large() {
  let ops = vec![
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), 10.into()]),
    op("Td", vec![100.into(), 500.into()]),
    op(
      "TJ",
      vec![Object::Array(vec![
        Object::string_literal("Ke"),
        Object::Integer(-20),
        Object::string_literal("rn"),
        Object::Integer(-500),
        Object::string_literal("Next"),
      ])],
    ),
    op("ET", vec![]),
  ];
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  assert_eq!(
    l.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
    ["Kern", "Next"]
  );
  // Kern: K 667 e 556 + 20 kerning r 333 n 556; Next starts after +500
  let kern_end = 100.0 + (0.667 + 0.556 + 0.020 + 0.333 + 0.556) * 10.0;
  assert!(close(l.words[0].x1, kern_end));
  assert!(close(l.words[1].x0, kern_end + 5.0));
}

#[test]
fn horizontal_scaling_word_spacing_and_leading() {
  let ops = vec![
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), 10.into()]),
    op("Tz", vec![50.into()]),
    op("Tw", vec![4.into()]),
    op("TL", vec![14.into()]),
    op("Td", vec![10.into(), 500.into()]),
    op("Tj", vec![Object::string_literal("ab cd")]),
    op("T*", vec![]),
    op("Tj", vec![Object::string_literal("ef")]),
    op("ET", vec![]),
  ];
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  assert_eq!(
    l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
    ["ab cd", "ef"]
  );
  let ab = &l.words[0];
  assert!(
    close(ab.x1, 10.0 + (0.556 + 0.556) * 10.0 * 0.5),
    "Tz halves advances"
  );
  let cd = &l.words[1];
  // after "ab": space (278/1000*10 + Tw 4) * 0.5
  assert!(close(cd.x0, ab.x1 + (2.78 + 4.0) * 0.5));
  assert!(
    close(l.words[2].y0, 486.0 - 0.207 * 10.0),
    "T* moved down by the leading"
  );
}

#[test]
fn form_xobjects_and_images_are_placed_through_their_matrices() {
  let ops = vec![
    op("q", vec![]),
    op(
      "cm",
      vec![
        1.into(),
        0.into(),
        0.into(),
        1.into(),
        100.into(),
        600.into(),
      ],
    ),
    op("Do", vec!["Fx".into()]),
    op("Q", vec![]),
    op("q", vec![]),
    op(
      "cm",
      vec![
        200.into(),
        0.into(),
        0.into(),
        100.into(),
        50.into(),
        300.into(),
      ],
    ),
    op("Do", vec!["Im1".into()]),
    op("Q", vec![]),
  ];
  let (mut doc, page) = doc_with_content(ops);
  // A form XObject that draws "In form" at its own origin, through /Matrix.
  let form_font = doc.add_object(
    dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold" },
  );
  let mut form_ops = text_ops(10.0, 0.0, 0.0, "In form");
  form_ops[1] = op("Tf", vec!["F9".into(), 10.into()]);
  let form_content = Content {
    operations: form_ops,
  }
  .encode()
  .unwrap();
  let form = doc.add_object(Stream::new(
      dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 100.into(), 20.into()],
        "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 30.into(), 40.into()],
        "Resources" => Object::Dictionary(dictionary! { "Font" => Object::Dictionary(dictionary! { "F9" => Object::Reference(form_font) }) }),
      },
      form_content,
    ));
  let image = doc.add_object(Stream::new(
      dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 2, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
      vec![0, 0, 0, 0],
    ));
  if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&page)
    && let Ok(Object::Dictionary(res)) = p.get_mut(b"Resources")
  {
    res.set(
      "XObject",
      Object::Dictionary(
        dictionary! { "Fx" => Object::Reference(form), "Im1" => Object::Reference(image) },
      ),
    );
  }
  let l = page_layout(&doc, 1, page);
  assert_eq!(l.lines.len(), 1);
  assert_eq!(l.lines[0].text, "In form");
  assert!(close(l.words[0].x0, 130.0), "form matrix then cm");
  assert!(close(l.words[0].y1, 640.0 + 0.718 * 10.0));
  assert_eq!(l.words[0].bold, Some(true));
  assert_eq!(l.images.len(), 1);
  let im = &l.images[0];
  assert_eq!(im.xobject_name, "Im1");
  assert!(close(im.x0, 50.0) && close(im.y0, 300.0) && close(im.x1, 250.0) && close(im.y1, 400.0));
}

#[test]
fn rotation_is_reported_not_applied_and_cropbox_wins() {
  let (mut doc, page) = doc_with_content(text_ops(10.0, 50.0, 700.0, "x"));
  if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&page) {
    p.set("Rotate", 90);
    p.set(
      "CropBox",
      vec![10.into(), 10.into(), 310.into(), 410.into()],
    );
  }
  let l = page_layout(&doc, 1, page);
  assert_eq!(l.rotate, 90);
  assert_eq!((l.width, l.height), (300.0, 400.0));
  assert!(
    close(l.words[0].x0, 50.0),
    "coordinates stay in raw user space"
  );
}

#[test]
fn empty_page_and_malformed_content_degrade_cleanly() {
  let (doc, page) = doc_with_content(vec![]);
  let l = page_layout(&doc, 1, page);
  assert!(l.words.is_empty() && l.lines.is_empty() && l.warnings.is_empty());
  let (mut doc, page) = doc_with_content(text_ops(10.0, 50.0, 700.0, "x"));
  let contents_id = match doc.get_dictionary(page).unwrap().get(b"Contents").unwrap() {
    Object::Reference(id) => *id,
    _ => unreachable!(),
  };
  doc.objects.insert(
    contents_id,
    Object::Stream(Stream::new(
      dictionary! {},
      b"BT /F1 10 Tf ( unterminated".to_vec(),
    )),
  );
  let l = page_layout(&doc, 1, page);
  assert!(
    l.words.is_empty() || !l.words.is_empty(),
    "no panic is the contract"
  );
}

#[test]
fn multi_page_extraction_keeps_page_order() {
  let (doc, _) = doc_with_content(text_ops(10.0, 50.0, 700.0, "only"));
  let all = extract_layout(&doc);
  assert_eq!(all.len(), 1);
  assert_eq!(all[0].page, 1);
  assert_eq!(all[0].lines[0].text, "only");
}

#[test]
fn a_placement_says_how_its_image_lies_on_the_page() {
  let lie = |a: f64, b: f64, c: f64, d: f64| Placement::new([a, b, c, d, 40.0, 60.0]).lie();
  // The usual placement, and the same with a hair of skew.
  assert_eq!(lie(560.0, 0.0, 0.0, 720.0), Lie::AsKept);
  assert_eq!(lie(560.0, 0.2, -0.2, 720.0), Lie::AsKept);
  // A half turn; and the quarter turns, named by the clockwise turn the image is given.
  assert_eq!(lie(-560.0, 0.0, 0.0, -720.0), Lie::Turned(180));
  assert_eq!(lie(0.0, -720.0, 560.0, 0.0), Lie::Turned(90));
  assert_eq!(lie(0.0, 720.0, -560.0, 0.0), Lie::Turned(270));
  // Mirrored left to right, and then turned: a flip top to bottom is a mirroring and a half turn.
  assert_eq!(lie(-560.0, 0.0, 0.0, 720.0), Lie::Mirrored(0));
  assert_eq!(lie(560.0, 0.0, 0.0, -720.0), Lie::Mirrored(180));
  assert_eq!(lie(0.0, 720.0, 560.0, 0.0), Lie::Mirrored(90));
  assert_eq!(lie(0.0, -720.0, -560.0, 0.0), Lie::Mirrored(270));
  // A turn of a few degrees, and a matrix that flattens the image to nothing.
  assert_eq!(lie(558.0, 48.0, -62.0, 717.0), Lie::Askew);
  assert_eq!(lie(0.0, 0.0, 0.0, 0.0), Lie::Askew);
}

#[test]
fn a_placement_carries_a_point_of_its_image_onto_the_page() {
  // Across and up the image, each from 0 to 1, with the image's top at 1.
  let at = |matrix: [f64; 6], across: f64, up: f64| Placement::new(matrix).onto_page(across, up);
  let usual = [200.0, 0.0, 0.0, 100.0, 50.0, 300.0];
  assert_eq!(at(usual, 0.0, 0.0), (50.0, 300.0));
  assert_eq!(at(usual, 1.0, 1.0), (250.0, 400.0));
  // A half turn about the same box: the image's top left corner lands at the bottom right.
  let half = [-200.0, 0.0, 0.0, -100.0, 250.0, 400.0];
  assert_eq!(at(half, 0.0, 1.0), (250.0, 300.0));
  assert_eq!(at(half, 1.0, 0.0), (50.0, 400.0));
  // Mirrored: read the image flipped left to right, and it is a placement that is not.
  let mirrored = Placement::new([-200.0, 0.0, 0.0, 100.0, 250.0, 300.0]);
  let flipped = mirrored.of_the_flipped_image();
  assert_eq!(flipped.lie(), Lie::AsKept);
  assert_eq!(flipped.onto_page(0.25, 0.5), mirrored.onto_page(0.75, 0.5));
}

#[test]
fn every_painted_image_has_its_placement_beside_its_box() {
  let place = |matrix: [i64; 6], name: &str| {
    vec![
      op("q", vec![]),
      op("cm", matrix.iter().map(|value| (*value).into()).collect()),
      op("Do", vec![name.into()]),
      op("Q", vec![]),
    ]
  };
  let ops = [
    place([200, 0, 0, 100, 50, 300], "Kept"),
    place([-200, 0, 0, -100, 450, 600], "Turned"),
  ]
  .concat();
  let (mut doc, page) = doc_with_content(ops);
  let image = doc.add_object(Stream::new(
      dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 2, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
      vec![0, 0, 0, 0],
    ));
  if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&page)
    && let Ok(Object::Dictionary(res)) = p.get_mut(b"Resources")
  {
    res.set(
      "XObject",
      Object::Dictionary(
        dictionary! { "Kept" => Object::Reference(image), "Turned" => Object::Reference(image) },
      ),
    );
  }
  let native = native_layout(&doc, 1, page);
  let names: Vec<&str> = native
    .layout
    .images
    .iter()
    .map(|image| image.xobject_name.as_str())
    .collect();
  assert_eq!(names, ["Kept", "Turned"]);
  let lies: Vec<Lie> = native.placements.iter().map(Placement::lie).collect();
  assert_eq!(lies, [Lie::AsKept, Lie::Turned(180)]);
}

/// The page of `doc_with_content` with `/F1` given this encoding, and a `/ToUnicode` map when
/// one is passed.
fn doc_with_encoding(
  ops: Vec<Operation>,
  encoding: Dictionary,
  to_unicode: Option<&str>,
) -> (Document, ObjectId) {
  let (mut doc, page) = doc_with_content(ops);
  let map =
    to_unicode.map(|cmap| doc.add_object(Stream::new(dictionary! {}, cmap.as_bytes().to_vec())));
  let font = doc
    .objects
    .values_mut()
    .find_map(|object| match object {
      Object::Dictionary(dict) if dict.has(b"BaseFont") => Some(dict),
      _ => None,
    })
    .expect("the page's font");
  font.set("Encoding", encoding);
  if let Some(map) = map {
    font.set("ToUnicode", Object::Reference(map));
  }
  (doc, page)
}

fn lines_of(doc: &Document, page: ObjectId) -> Vec<String> {
  page_layout(doc, 1, page)
    .lines
    .into_iter()
    .map(|line| line.text)
    .collect()
}

#[test]
fn a_character_kept_at_the_code_a_space_usually_has_is_read_as_what_it_is() {
  // A font that keeps the digit one at code 32, where most fonts keep a space.
  let one_at_32 = || {
    dictionary! {
      "Type" => "Encoding", "BaseEncoding" => "WinAnsiEncoding",
      "Differences" => vec![32.into(), Object::Name(b"one".to_vec())],
    }
  };
  let amounts = || {
    [
      text_ops(14.0, 72.0, 700.0, "3,2 6.75"),
      text_ops(14.0, 72.0, 670.0, " 9.08"),
      text_ops(14.0, 72.0, 640.0, "4. 250"),
    ]
    .concat()
  };
  let (doc, page) = doc_with_encoding(amounts(), one_at_32(), None);
  assert_eq!(lines_of(&doc, page), ["3,216.75", "19.08", "4.1250"]);

  // The font's own map to Unicode says the same of that code, and is believed the same.
  let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
    1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
    1 beginbfchar\n<20> <0031>\nendbfchar\nendcmap\nend\nend";
  let (doc, page) = doc_with_encoding(amounts(), one_at_32(), Some(cmap));
  assert_eq!(lines_of(&doc, page), ["3,216.75", "19.08", "4.1250"]);

  // In a font that keeps a space there, it is a space still, and parts two words.
  let (doc, page) = doc_with_content(text_ops(14.0, 72.0, 700.0, "Total Due"));
  let words: Vec<String> = page_layout(&doc, 1, page)
    .words
    .into_iter()
    .map(|word| word.text)
    .collect();
  assert_eq!(words, ["Total", "Due"]);
}

#[test]
fn a_word_drawn_as_two_text_objects_is_one_word_where_they_adjoin() {
  // "Supplier" as "S" and then "upplier", each in a text object of its own. A capital S in
  // Helvetica is 667 thousandths of the size wide.
  let c = 0.667 * 14.0;
  let pieces = |second_at: f64, y: f64| {
    [
      text_ops(14.0, 72.0, y, "S"),
      text_ops(14.0, second_at, y, "upplier"),
    ]
    .concat()
  };
  // Each piece inside a saved and restored graphics state of its own, as some writers do it.
  let kept_apart = [
    vec![op("q", vec![])],
    text_ops(14.0, 72.0, 610.0, "S"),
    vec![op("Q", vec![]), op("q", vec![])],
    text_ops(14.0, 72.0 + c, 610.0, "upplier"),
    vec![op("Q", vec![])],
  ]
  .concat();
  let ops = [
    // The second begins exactly where the first ends, half a point over it, and half a point
    // clear of it: the rounding a writer leaves.
    pieces(72.0 + c, 700.0),
    pieces(72.0 + c - 0.5, 670.0),
    pieces(72.0 + c + 0.5, 640.0),
    kept_apart,
  ]
  .concat();
  let (doc, page) = doc_with_content(ops);
  assert_eq!(lines_of(&doc, page), ["Supplier"; 4]);
}

#[test]
fn words_drawn_as_text_objects_of_their_own_stay_two_words() {
  // A writer that places each word itself leaves the space between two as a distance, and
  // never as a character. "Total" in Helvetica is 2,223 thousandths of the size wide.
  let total = 2.223 * 14.0;
  // The space of a narrow face, a fifth of the size; and a tight one, an eighth.
  for space in [0.2, 0.125] {
    let ops = [
      text_ops(14.0, 72.0, 700.0, "Total"),
      text_ops(14.0, 72.0 + total + space * 14.0, 700.0, "Due"),
    ]
    .concat();
    let (doc, page) = doc_with_content(ops);
    assert_eq!(lines_of(&doc, page), ["Total Due"], "a space of {space}");
  }
  // The same two a line apart are two lines.
  let ops = [
    text_ops(14.0, 72.0, 700.0, "Total"),
    text_ops(14.0, 72.0 + total, 684.0, "Due"),
  ]
  .concat();
  let (doc, page) = doc_with_content(ops);
  assert_eq!(lines_of(&doc, page), ["Total", "Due"]);
}

/// Three lines, each drawn through the text matrix `a b c d` at the place `at` gives for it.
fn turned_lines(matrix: [i64; 4], at: impl Fn(i64) -> (i64, i64)) -> Vec<Operation> {
  let said = [
    "Delivery Note 60418",
    "Packed in Crate Seven",
    "Balance Owing 2,904.15",
  ];
  let [a, b, c, d] = matrix;
  said
    .iter()
    .zip(0..)
    .flat_map(|(text, line)| {
      let (x, y) = at(line);
      vec![
        op("BT", vec![]),
        op("Tf", vec!["F1".into(), 12.into()]),
        op(
          "Tm",
          vec![a.into(), b.into(), c.into(), d.into(), x.into(), y.into()],
        ),
        op("Tj", vec![Object::string_literal(*text)]),
        op("ET", vec![]),
      ]
    })
    .collect()
}

#[test]
fn text_that_runs_up_down_or_backwards_is_read_the_way_it_runs() {
  type Place = fn(i64) -> (i64, i64);
  // Up the page, each line further right; down it, each further left; and upside down, each
  // further up. What turn of the page stands each upright is the last of the three.
  let cases: [([i64; 4], Place, u32); 3] = [
    ([0, 1, -1, 0], |line| (100 + 24 * line, 100), 90),
    ([0, -1, 1, 0], |line| (500 - 24 * line, 700), 270),
    ([-1, 0, 0, -1], |line| (540, 100 + 24 * line), 180),
  ];
  for (matrix, at, turn) in cases {
    // What the page says of how it is shown is reported beside it, and changes nothing.
    for rotate in [0, 90, 270] {
      let (mut doc, page) = doc_with_content(turned_lines(matrix, at));
      if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&page) {
        p.set("Rotate", rotate);
      }
      let l = page_layout(&doc, 1, page);
      assert_eq!(
        l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        [
          "Delivery Note 60418",
          "Packed in Crate Seven",
          "Balance Owing 2,904.15"
        ],
        "through {matrix:?} on a page shown turned by {rotate}"
      );
      assert_eq!((l.content_rotation, l.rotate), (turn, rotate as u32));
      let sides = match turn {
        180 => (612.0, 792.0),
        _ => (792.0, 612.0),
      };
      assert_eq!((l.width, l.height), sides);
      assert!(l.warnings.is_empty());
    }
  }
}

#[test]
fn a_page_of_turned_text_is_given_in_the_frame_it_reads_upright_in() {
  let (doc, page) = doc_with_content(turned_lines([0, 1, -1, 0], |line| (100 + 24 * line, 100)));
  let l = page_layout(&doc, 1, page);
  // The page is turned a quarter clockwise about its box, which is 612 across: what began 100
  // up the page begins 100 across it, and what stood 100 across stands 100 from the top.
  // D e l i v e r y = 722 + 556 + 222 + 222 + 500 + 556 + 333 + 500 = 3611 / 1000 * 12
  let first = &l.words[0];
  assert_eq!(first.text, "Delivery");
  assert!(close(first.x0, 100.0));
  assert!(close(first.x1, 100.0 + 3.611 * 12.0));
  assert!(close(first.y0, 512.0 - 0.207 * 12.0));
  assert!(close(first.y1, 512.0 + 0.718 * 12.0));
  assert_eq!(first.font_size, Some(12.0));
  // Each line is 24 below the one before it.
  assert!(close(l.lines[0].y0 - l.lines[1].y0, 24.0));
  assert!(close(l.lines[1].y0 - l.lines[2].y0, 24.0));
}

#[test]
fn a_turned_label_among_upright_text_is_a_word_where_it_stands() {
  let mut ops = text_ops(12.0, 72.0, 700.0, "Invoice 4711");
  ops.extend(text_ops(12.0, 72.0, 676.0, "Total Due 2,904.15"));
  ops.extend([
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), 12.into()]),
    op(
      "Tm",
      vec![
        0.into(),
        1.into(),
        (-1).into(),
        0.into(),
        40.into(),
        300.into(),
      ],
    ),
    op("Tj", vec![Object::string_literal("Confidential")]),
    op("ET", vec![]),
  ]);
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  // Most of the page reads as it is, so the page is left as it is.
  assert_eq!((l.content_rotation, l.width, l.height), (0, 612.0, 792.0));
  assert_eq!(
    l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
    ["Invoice 4711", "Total Due 2,904.15", "Confidential"]
  );
  assert!(close(l.words[0].x0, 72.0), "the rest stays where it was");
  // The label is one word, standing on its side: as tall as it is long, and as wide as a line.
  // C o n f i d e n t i a l = 5280 / 1000 * 12
  let label = &l.words[5];
  assert_eq!(label.text, "Confidential");
  assert!(close(label.y0, 300.0) && close(label.y1, 300.0 + 5.28 * 12.0));
  assert!(close(label.x0, 40.0 - 0.718 * 12.0) && close(label.x1, 40.0 + 0.207 * 12.0));
}

/// One line of text drawn through the text matrix `a b c d` from the place given.
fn turned_text(matrix: [i64; 4], x: f64, y: f64, text: &str) -> Vec<Operation> {
  let [a, b, c, d] = matrix;
  vec![
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), 12.into()]),
    op(
      "Tm",
      vec![a.into(), b.into(), c.into(), d.into(), x.into(), y.into()],
    ),
    op("Tj", vec![Object::string_literal(text)]),
    op("ET", vec![]),
  ]
}

#[test]
fn text_that_runs_another_way_than_its_page_makes_lines_of_its_own() {
  // The note is as long on its side as the same words are set across a page.
  let (across, page) = doc_with_content(text_ops(12.0, 72.0, 700.0, "Terms overleaf apply here"));
  let across = &page_layout(&across, 1, page).lines[0];
  let note = across.x1 - across.x0;
  // A note in the margin that runs up the page, and one that runs down it. The foot of each is
  // level with the line of the page beside it, where a word on its side would be taken for a
  // word of that line.
  for (matrix, begins, foot) in [
    ([0, 1, -1, 0], 300.0, 300.0),
    ([0, -1, 1, 0], 500.0, 500.0 - note),
  ] {
    let mut ops = text_ops(12.0, 72.0, 700.0, "Invoice 4711");
    ops.extend(text_ops(12.0, 72.0, foot, "Total Due 2,904.15"));
    ops.extend(turned_text(
      matrix,
      40.0,
      begins,
      "Terms overleaf apply here",
    ));
    let (doc, page) = doc_with_content(ops);
    let l = page_layout(&doc, 1, page);
    assert_eq!(l.content_rotation, 0);
    // The page's own lines come first, and then what runs another way, read the way it runs.
    assert_eq!(
      l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
      [
        "Invoice 4711",
        "Total Due 2,904.15",
        "Terms overleaf apply here"
      ],
      "through {matrix:?}"
    );
    let line = &l.lines[2];
    assert_eq!((line.first_word, line.word_count), (5, 4));
    assert!(l.words[5..].iter().all(|word| word.line == 2));
    assert_eq!(
      l.words[..5].iter().map(|w| w.line).collect::<Vec<_>>(),
      [0, 0, 1, 1, 1]
    );
    // The line is where it stands on the page: on its side, as tall as the note is long.
    assert!(
      close(line.y0, foot) && close(line.y1, foot + note),
      "through {matrix:?}: from {} to {}, and not from {foot} to {}",
      line.y0,
      line.y1,
      foot + note
    );
    assert!(line.x1 - line.x0 < 12.0);
  }
}

#[test]
fn a_page_of_turned_text_keeps_what_runs_across_it_in_lines_of_its_own() {
  // Three lines up the page, and a stamp of two words across it.
  let mut ops = turned_lines([0, 1, -1, 0], |line| (100 + 24 * line, 100));
  ops.extend(text_ops(12.0, 300.0, 700.0, "Received Stamp"));
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  assert_eq!(l.content_rotation, 90);
  assert_eq!(
    l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
    [
      "Delivery Note 60418",
      "Packed in Crate Seven",
      "Balance Owing 2,904.15",
      "Received Stamp"
    ]
  );
  // The stamp is given in the page's frame, where it is on its side: what was 300 across
  // the page is 300 from the top, and what was 700 up it is 700 across.
  let stamp = &l.lines[3];
  assert!(close(stamp.x0, 700.0 - 0.207 * 12.0) && close(stamp.x1, 700.0 + 0.718 * 12.0));
  assert!(close(stamp.y1, 612.0 - 300.0));
}

fn n(v: f64) -> Object {
  Object::Real(v as f32)
}

fn path(points: &[(f64, f64)], paint: &str) -> Vec<Operation> {
  let mut ops: Vec<Operation> = points
    .iter()
    .enumerate()
    .map(|(at, &(x, y))| op(if at == 0 { "m" } else { "l" }, vec![n(x), n(y)]))
    .collect();
  ops.push(op(paint, vec![]));
  ops
}

fn rect(x: f64, y: f64, w: f64, h: f64, paint: &str) -> Vec<Operation> {
  vec![op("re", vec![n(x), n(y), n(w), n(h)]), op(paint, vec![])]
}

fn rulings_of(ops: Vec<Operation>) -> Vec<Ruling> {
  let (doc, page) = doc_with_content(ops);
  page_layout(&doc, 1, page).rulings
}

/// The same lines, give or take what a 32-bit number in a content stream loses.
fn same_lines(found: &[Ruling], expected: &[Ruling]) -> bool {
  found.len() == expected.len()
    && found.iter().zip(expected).all(|(a, b)| {
      [(a.x0, b.x0), (a.y0, b.y0), (a.x1, b.x1), (a.y1, b.y1)]
        .iter()
        .all(|(a, b)| (a - b).abs() < 1e-3)
    })
}

#[test]
fn a_stroked_line_across_or_up_the_page_is_a_ruling() {
  let across = rulings_of(path(&[(100.0, 700.0), (300.0, 700.0)], "S"));
  assert_eq!(across, [Ruling::across(700.0, 100.0, 300.0)]);
  // Drawn from its top to its foot: the lesser end still comes first.
  let up = rulings_of(path(&[(100.0, 700.0), (100.0, 500.0)], "S"));
  assert_eq!(up, [Ruling::up(100.0, 500.0, 700.0)]);
  // A page that draws nothing has none.
  assert_eq!(rulings_of(text_ops(12.0, 72.0, 700.0, "Invoice 4711")), []);
}

#[test]
fn a_stroked_box_is_its_four_sides() {
  let sides = [
    Ruling::across(600.0, 100.0, 300.0),
    Ruling::across(500.0, 100.0, 300.0),
    Ruling::up(100.0, 500.0, 600.0),
    Ruling::up(300.0, 500.0, 600.0),
  ];
  assert_eq!(rulings_of(rect(100.0, 500.0, 200.0, 100.0, "S")), sides);
  // The same box drawn a corner at a time and closed, by the path or by the stroke.
  let corners = [
    (100.0, 500.0),
    (300.0, 500.0),
    (300.0, 600.0),
    (100.0, 600.0),
  ];
  assert_eq!(rulings_of(path(&corners, "s")), sides);
  let mut closed = path(&corners, "h");
  closed.push(op("S", vec![]));
  assert_eq!(rulings_of(closed), sides);
  // Left open, it has three.
  assert_eq!(rulings_of(path(&corners, "S")).len(), 3);
  // Filled and stroked at once.
  assert_eq!(rulings_of(rect(100.0, 500.0, 200.0, 100.0, "B")), sides);
}

#[test]
fn a_thin_filled_box_is_a_line_along_its_length_and_a_filled_block_is_none() {
  // Many a writer draws a rule as a box a fraction of a point deep.
  let rule = rulings_of(rect(100.0, 500.0, 200.0, 0.5, "f"));
  assert!(
    same_lines(&rule, &[Ruling::across(500.25, 100.0, 300.0)]),
    "{rule:?}"
  );
  let rule = rulings_of(rect(100.0, 400.0, 0.5, 80.0, "f*"));
  assert!(
    same_lines(&rule, &[Ruling::up(100.25, 400.0, 480.0)]),
    "{rule:?}"
  );
  // Drawn a corner at a time, and never closed: a fill closes it.
  let corners = [
    (100.0, 500.0),
    (300.0, 500.0),
    (300.0, 500.5),
    (100.0, 500.5),
  ];
  let rule = rulings_of(path(&corners, "f"));
  assert!(
    same_lines(&rule, &[Ruling::across(500.25, 100.0, 300.0)]),
    "{rule:?}"
  );
  // The shading behind a heading row is a block, and no line.
  assert_eq!(rulings_of(rect(100.0, 200.0, 200.0, 14.0, "f")), []);
  // As deep as a ruling may be, and a hair deeper.
  assert_eq!(rulings_of(rect(100.0, 200.0, 200.0, 3.0, "f")).len(), 1);
  assert_eq!(rulings_of(rect(100.0, 200.0, 200.0, 3.2, "f")), []);
  // A filled shape that is no box: a wedge, a thin shape set at a slant, and a line with
  // nothing inside it to fill.
  let wedge = [(100.0, 500.0), (300.0, 500.0), (300.0, 502.0)];
  assert_eq!(rulings_of(path(&wedge, "f")), []);
  let slanted = [
    (100.0, 500.0),
    (300.0, 501.0),
    (300.0, 502.5),
    (100.0, 501.5),
  ];
  assert_eq!(rulings_of(path(&slanted, "f")), []);
  assert_eq!(rulings_of(path(&[(100.0, 500.0), (300.0, 500.0)], "f")), []);
  // Filled and stroked: its two long sides and its middle are one line, and its ends, each
  // half a point long, are none.
  let rule = rulings_of(rect(100.0, 500.0, 200.0, 0.5, "B"));
  assert_eq!(rule.len(), 1, "{rule:?}");
}

#[test]
fn slanted_lines_and_curves_are_not_rulings() {
  assert_eq!(rulings_of(path(&[(100.0, 700.0), (300.0, 650.0)], "S")), []);
  assert_eq!(rulings_of(path(&[(100.0, 700.0), (150.0, 500.0)], "S")), []);
  // Nor is a tick two points long.
  assert_eq!(rulings_of(path(&[(100.0, 700.0), (102.0, 700.0)], "S")), []);
  let curve = vec![
    op("m", vec![n(100.0), n(700.0)]),
    op(
      "c",
      vec![n(150.0), n(760.0), n(250.0), n(760.0), n(300.0), n(700.0)],
    ),
    op("S", vec![]),
  ];
  assert_eq!(rulings_of(curve), []);
  // A box with rounded corners: its straight sides are lines, and its corners are not.
  let rounded = vec![
    op("m", vec![n(110.0), n(500.0)]),
    op("l", vec![n(290.0), n(500.0)]),
    op(
      "c",
      vec![n(296.0), n(500.0), n(300.0), n(504.0), n(300.0), n(510.0)],
    ),
    op("l", vec![n(300.0), n(590.0)]),
    op("v", vec![n(300.0), n(600.0), n(290.0), n(600.0)]),
    op("l", vec![n(110.0), n(600.0)]),
    op("y", vec![n(100.0), n(600.0), n(100.0), n(590.0)]),
    op("l", vec![n(100.0), n(510.0)]),
    op(
      "c",
      vec![n(100.0), n(504.0), n(104.0), n(500.0), n(110.0), n(500.0)],
    ),
    op("S", vec![]),
  ];
  assert_eq!(
    rulings_of(rounded),
    [
      Ruling::across(600.0, 110.0, 290.0),
      Ruling::across(500.0, 110.0, 290.0),
      Ruling::up(100.0, 510.0, 590.0),
      Ruling::up(300.0, 510.0, 590.0),
    ]
  );
}

#[test]
fn a_path_that_is_not_painted_draws_nothing() {
  // A clipping box, ended without paint; and then a line that is painted.
  let mut ops = vec![
    op("re", vec![n(100.0), n(500.0), n(200.0), n(100.0)]),
    op("W", vec![]),
    op("n", vec![]),
    // And a box as thin as a rule, ended the same way.
    op("re", vec![n(100.0), n(450.0), n(200.0), n(0.5)]),
    op("n", vec![]),
  ];
  assert_eq!(rulings_of(ops.clone()), []);
  ops.extend(path(&[(100.0, 400.0), (300.0, 400.0)], "S"));
  assert_eq!(rulings_of(ops), [Ruling::across(400.0, 100.0, 300.0)]);
}

#[test]
fn a_broad_stroke_is_a_bar_and_not_a_ruling() {
  let stroked = |width: f64| {
    let mut ops = vec![op("w", vec![n(width)])];
    ops.extend(path(&[(100.0, 700.0), (300.0, 700.0)], "S"));
    rulings_of(ops)
  };
  assert_eq!(stroked(0.0).len(), 1, "the thinnest line there is");
  assert_eq!(stroked(2.0).len(), 1);
  assert_eq!(stroked(3.0).len(), 1);
  assert_eq!(
    stroked(14.0),
    [],
    "a heading row's shading drawn as a stroke"
  );
  // The width is the one in force when the path is stroked, and it is saved and restored.
  let mut ops = vec![op("q", vec![]), op("w", vec![n(14.0)]), op("Q", vec![])];
  ops.extend(path(&[(100.0, 700.0), (300.0, 700.0)], "S"));
  assert_eq!(rulings_of(ops).len(), 1);
}

#[test]
fn rulings_are_placed_and_measured_through_the_matrix_they_are_drawn_under() {
  let under = |scale: f64, width: f64| {
    let mut ops = vec![
      op(
        "cm",
        vec![n(scale), n(0.0), n(0.0), n(scale), n(10.0), n(20.0)],
      ),
      op("w", vec![n(width)]),
    ];
    ops.extend(path(&[(50.0, 100.0), (150.0, 100.0)], "S"));
    rulings_of(ops)
  };
  assert_eq!(under(2.0, 1.0), [Ruling::across(220.0, 110.0, 310.0)]);
  // A stroke of two units is four points broad at twice the size.
  assert_eq!(under(2.0, 2.0), []);
  // A quarter turn: what is drawn across is a line up the page.
  let mut turned = vec![op(
    "cm",
    vec![n(0.0), n(1.0), n(-1.0), n(0.0), n(400.0), n(0.0)],
  )];
  turned.extend(path(&[(50.0, 100.0), (150.0, 100.0)], "S"));
  assert_eq!(rulings_of(turned), [Ruling::up(300.0, 50.0, 150.0)]);
}

#[test]
fn the_pieces_a_page_draws_a_line_in_are_joined() {
  let mut ops = path(&[(100.0, 700.0), (200.0, 700.0)], "S");
  ops.extend(path(&[(200.0, 700.0), (300.0, 700.0)], "S"));
  ops.extend(rect(300.0, 699.75, 100.0, 0.5, "f"));
  assert_eq!(rulings_of(ops), [Ruling::across(700.0, 100.0, 400.0)]);
}

#[test]
fn a_form_s_rulings_are_placed_through_its_matrix() {
  let ops = vec![
    op("q", vec![]),
    op(
      "cm",
      vec![
        1.into(),
        0.into(),
        0.into(),
        1.into(),
        100.into(),
        600.into(),
      ],
    ),
    op("Do", vec!["Fx".into()]),
    op("Q", vec![]),
  ];
  let (mut doc, page) = doc_with_content(ops);
  let form_content = Content {
    operations: path(&[(0.0, 0.0), (80.0, 0.0)], "S"),
  }
  .encode()
  .unwrap();
  let form = doc.add_object(Stream::new(
    dictionary! {
      "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 100.into(), 20.into()],
      "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 30.into(), 40.into()],
    },
    form_content,
  ));
  if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&page)
    && let Ok(Object::Dictionary(res)) = p.get_mut(b"Resources")
  {
    res.set(
      "XObject",
      Object::Dictionary(dictionary! { "Fx" => Object::Reference(form) }),
    );
  }
  assert_eq!(
    page_layout(&doc, 1, page).rulings,
    [Ruling::across(640.0, 130.0, 210.0)]
  );
}

#[test]
fn a_page_of_turned_text_gives_its_rulings_in_the_frame_it_reads_in() {
  // Text that runs up the page, a rule drawn up the page beside it, and one drawn across.
  let mut ops = turned_lines([0, 1, -1, 0], |line| (100 + 24 * line, 100));
  ops.extend(path(&[(90.0, 100.0), (90.0, 400.0)], "S"));
  ops.extend(path(&[(100.0, 700.0), (300.0, 700.0)], "S"));
  let (doc, page) = doc_with_content(ops);
  let l = page_layout(&doc, 1, page);
  assert_eq!(l.content_rotation, 90);
  // The page is turned a quarter clockwise about its box, which is 612 across: a line that
  // stood 90 across stands 522 up, and what ran from 100 to 400 up the page runs across it.
  // The one drawn across the page runs up it now, and comes after, as lines up a page do.
  assert_eq!(
    l.rulings,
    [
      Ruling::across(522.0, 100.0, 400.0),
      Ruling::up(700.0, 312.0, 512.0)
    ]
  );
}

#[test]
fn a_page_set_in_codes_its_font_explains_through_a_reference_reads_as_text() {
  // Text as a mainframe numbers its characters, in a font whose table of differences is an
  // object of its own.
  let shown = Object::String(
    vec![0xC3, 0xC1, 0xC2, 0x40, 0xF1, 0xF2],
    lopdf::StringFormat::Hexadecimal,
  );
  let ops = vec![
    op("BT", vec![]),
    op("Tf", vec!["F1".into(), 12.0.into()]),
    op("Td", vec![72.0.into(), 700.0.into()]),
    op("Tj", vec![shown]),
    op("ET", vec![]),
  ];
  let (mut doc, page) = doc_with_content(ops);
  let table = doc.add_object(Object::Array(vec![
    64.into(),
    Object::Name(b"space".to_vec()),
    193.into(),
    Object::Name(b"A".to_vec()),
    Object::Name(b"B".to_vec()),
    Object::Name(b"C".to_vec()),
    241.into(),
    Object::Name(b"one".to_vec()),
    Object::Name(b"two".to_vec()),
  ]));
  let font = doc
    .objects
    .values_mut()
    .find_map(|object| match object {
      Object::Dictionary(dict) if dict.has(b"BaseFont") => Some(dict),
      _ => None,
    })
    .expect("the page's font");
  font.set(
    "Encoding",
    dictionary! { "Type" => "Encoding", "Differences" => Object::Reference(table) },
  );
  assert_eq!(lines_of(&doc, page), ["CAB 12"]);
}
