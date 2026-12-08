use super::*;
use contentdown::{FontMeta, words_to_lines};

fn glyph(text: &str, x0: f64, base_y: f64, width: f64, size: f64) -> Glyph {
  Glyph {
    text: text.into(),
    x0,
    y0: base_y - 0.2 * size,
    x1: x0 + width,
    y1: base_y + 0.7 * size,
    base_x: x0,
    base_y,
    turn: 0,
    font_size: size,
    font: 0,
    is_space: text == " ",
    break_before: false,
    starts_object: false,
    measured: true,
  }
}

#[test]
fn words_split_on_spaces_gaps_and_baselines() {
  let g = vec![
    glyph("H", 10.0, 700.0, 7.0, 10.0),
    glyph("i", 17.0, 700.0, 2.0, 10.0),
    glyph(" ", 19.0, 700.0, 3.0, 10.0),
    glyph("x", 22.0, 700.0, 5.0, 10.0),
    glyph("y", 40.0, 700.0, 5.0, 10.0), // gap of 13 > 0.25 em
    glyph("z", 45.0, 680.0, 5.0, 10.0), // new baseline
  ];
  let (w, _) = glyphs_to_words(&g);
  assert_eq!(
    w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
    ["Hi", "x", "y", "z"]
  );
  assert_eq!((w[0].x0, w[0].x1), (10.0, 19.0));
}

#[test]
fn break_before_and_backtracking_start_new_words() {
  let mut g = vec![
    glyph("a", 10.0, 700.0, 5.0, 10.0),
    glyph("b", 15.0, 700.0, 5.0, 10.0),
  ];
  g[1].break_before = true;
  let (w, _) = glyphs_to_words(&g);
  assert_eq!(w.len(), 2);
  let g = vec![
    glyph("a", 50.0, 700.0, 5.0, 10.0),
    glyph("b", 10.0, 700.0, 5.0, 10.0),
  ];
  assert_eq!(glyphs_to_words(&g).0.len(), 2);
}

#[test]
fn lines_cluster_by_baseline_and_order_top_down_left_right() {
  let fonts = vec![FontMeta {
    name: "Helvetica".into(),
    bold: false,
    italic: false,
    symbolic: false,
    weight_known: true,
  }];
  let g = vec![
    glyph("low", 10.0, 600.0, 20.0, 10.0),
    glyph("right", 200.0, 700.5, 30.0, 10.0),
    glyph("left", 10.0, 700.0, 25.0, 10.0),
  ];
  let (words, lines) = words_to_lines(glyphs_to_words(&g).0, &fonts);
  assert_eq!(lines.len(), 2);
  assert_eq!(lines[0].text, "left right");
  assert_eq!(lines[1].text, "low");
  assert_eq!((lines[0].first_word, lines[0].word_count), (0, 2));
  assert_eq!((lines[1].first_word, lines[1].word_count), (2, 1));
  assert_eq!(words.iter().map(|w| w.line).collect::<Vec<_>>(), [0, 0, 1]);
  assert_eq!(words[0].font_name.as_deref(), Some("Helvetica"));
  assert_eq!(words[0].bold, Some(false));
}

#[test]
fn a_glyph_that_opens_a_text_object_carries_a_word_on_only_where_it_adjoins_it() {
  let opens = |x0: f64, base_y: f64, measured: bool| Glyph {
    starts_object: true,
    measured,
    ..glyph("b", x0, base_y, 5.0, 10.0)
  };
  let after = |next: Glyph| {
    let (words, _) = glyphs_to_words(&[glyph("a", 10.0, 700.0, 5.0, 10.0), next]);
    words.into_iter().map(|word| word.text).collect::<Vec<_>>()
  };
  // The first ends at 15. A tenth of the size either way is one word, and so is the same
  // baseline to within as much.
  for x0 in [15.0, 14.0, 16.0] {
    assert_eq!(after(opens(x0, 700.0, true)), ["ab"], "at {x0}");
  }
  assert_eq!(after(opens(15.0, 700.9, true)), ["ab"]);
  // Further off either way, or on another baseline, it opens a word of its own: a gap that
  // would join two glyphs of one text object does not join two text objects.
  for x0 in [16.5, 13.5, 17.0] {
    assert_eq!(after(opens(x0, 700.0, true)), ["a", "b"], "at {x0}");
  }
  assert_eq!(after(opens(15.0, 702.0, true)), ["a", "b"]);
  // Where the font does not say how wide its glyphs are, where the first ends is a guess.
  assert_eq!(after(opens(15.0, 700.0, false)), ["a", "b"]);
  // The same gap inside one text object is the usual rule's to judge.
  assert_eq!(after(glyph("b", 17.0, 700.0, 5.0, 10.0)), ["ab"]);
}

/// A glyph of a word that runs up the page (a turn of 90) or down it (270): `along` is how far
/// along the word it begins, and the word's baseline is `base` across the page.
fn on_its_side(text: &str, turn: u32, along: f64, base: f64, width: f64, size: f64) -> Glyph {
  // Running up, a glyph's top is to the left of its baseline; running down, to the right.
  let (y0, x0, x1) = match turn {
    90 => (along, base - 0.7 * size, base + 0.2 * size),
    _ => (-along - width, base - 0.2 * size, base + 0.7 * size),
  };
  Glyph {
    x0,
    y0,
    x1,
    y1: y0 + width,
    base_x: base,
    base_y: match turn {
      90 => y0,
      _ => y0 + width,
    },
    turn,
    ..glyph(text, 0.0, 0.0, width, size)
  }
}

#[test]
fn glyphs_that_run_up_or_down_the_page_make_words_along_the_way_they_run() {
  for turn in [90, 270] {
    let side = |text: &str, along: f64, base: f64| on_its_side(text, turn, along, base, 5.0, 10.0);
    let g = vec![
      side("H", 100.0, 50.0),
      side("i", 105.0, 50.0),
      side(" ", 110.0, 50.0),
      side("y", 113.0, 50.0),
      side("o", 118.0, 50.0),
      // a gap of more than a quarter of the size along the way they run
      side("u", 130.0, 50.0),
      // and the next line of it, which is across the page from the last
      side("x", 100.0, 62.0),
    ];
    let (words, runs) = glyphs_to_words(&g);
    assert_eq!(
      words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
      ["Hi", "yo", "u", "x"],
      "a turn of {turn}"
    );
    assert!(runs.iter().all(|run| run.turn == turn));
    assert_eq!(
      runs.iter().map(|run| run.base).collect::<Vec<_>>(),
      [50.0, 50.0, 50.0, 62.0]
    );
    // A word on its side is as tall as it is long, and stands on the foot of its box.
    let hi = &words[0];
    assert_eq!((hi.y1 - hi.y0, hi.x1 - hi.x0), (10.0, 9.0));
    assert_eq!(hi.baseline, hi.y0);
  }
}

#[test]
fn a_glyph_that_runs_another_way_begins_a_word_of_its_own() {
  // An upright glyph, and one on its side that begins where the first ends.
  let g = vec![
    glyph("a", 10.0, 700.0, 5.0, 10.0),
    on_its_side("b", 90, 700.0, 15.0, 5.0, 10.0),
  ];
  let (words, runs) = glyphs_to_words(&g);
  assert_eq!(words.len(), 2);
  assert_eq!(runs.iter().map(|run| run.turn).collect::<Vec<_>>(), [0, 90]);
  assert_eq!((runs[0].base, words[0].baseline), (700.0, 700.0));
}
