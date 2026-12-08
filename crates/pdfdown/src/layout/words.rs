//! Glyphs → words. The words then go to `contentdown`, which groups them into lines.

use super::interpreter::Glyph;
use contentdown::Word;

/// A gap wider than this fraction of the font size separates words.
const WORD_GAP_EM: f64 = 0.25;
/// A pen moving backwards by more than this fraction of the font size starts a new word.
const BACKTRACK_EM: f64 = 0.5;
/// Two pieces drawn as text objects of their own are one word where the second stands at the
/// end of the first, to within this fraction of the font size either way and on the same
/// baseline: the rounding a writer leaves when it breaks one word in two. Anything wider is the
/// space between two words, which a writer that places each word itself leaves as a distance
/// and never as a character. The narrowest space of a real face is wider than this.
const ADJOINING_EM: f64 = 0.1;

/// The way a word runs on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Run {
  /// The clockwise turn of the page that stands the word upright: 0, 90, 180, or 270.
  pub turn: u32,
  /// Where the word's baseline is in user space, measured across the way it runs: up the page
  /// for a word that runs along it, either way, and across the page for one that runs up or
  /// down it.
  pub base: f64,
}

/// Where a glyph stands in the frame it reads upright in: from where to where along its
/// baseline, and where that baseline is across it. Two glyphs of one turn are held against
/// each other in it as two upright ones are on the page.
fn upright(g: &Glyph) -> (f64, f64, f64) {
  match g.turn {
    90 => (g.y0, g.y1, -g.base_x),
    180 => (-g.x1, -g.x0, -g.base_y),
    270 => (-g.y1, -g.y0, g.base_x),
    _ => (g.x0, g.x1, g.base_y),
  }
}

/// A word as it is put together, glyph by glyph.
struct Building {
  word: Word,
  run: Run,
  /// Where the word ends along its baseline, and where that baseline is across it, in the
  /// frame the word reads upright in.
  end: f64,
  base: f64,
  /// Whether that end is where the font says it is.
  end_measured: bool,
}

impl Building {
  fn begin(g: &Glyph) -> Building {
    let (_, end, base) = upright(g);
    Building {
      word: Word {
        text: g.text.clone(),
        x0: g.x0,
        y0: g.y0,
        x1: g.x1,
        y1: g.y1,
        // A word on its side has no baseline up the page: it stands on the foot of its box.
        baseline: match g.turn {
          0 => g.base_y,
          _ => g.y0,
        },
        font_size: Some(g.font_size),
        font: Some(g.font),
        confidence: None,
      },
      run: Run {
        turn: g.turn,
        base: match g.turn {
          90 | 270 => g.base_x,
          _ => g.base_y,
        },
      },
      end,
      base,
      end_measured: g.measured,
    }
  }

  fn extend(&mut self, g: &Glyph) {
    let word = &mut self.word;
    word.text.push_str(&g.text);
    word.x0 = word.x0.min(g.x0);
    word.y0 = word.y0.min(g.y0);
    word.x1 = word.x1.max(g.x1);
    word.y1 = word.y1.max(g.y1);
    if g.turn != 0 {
      word.baseline = word.y0;
    }
    if let Some(fs) = word.font_size {
      word.font_size = Some(fs.max(g.font_size));
    }
    let (_, end, _) = upright(g);
    self.end = self.end.max(end);
    self.end_measured = g.measured;
  }

  /// Whether `g` begins a word of its own, and does not carry this one on.
  fn ends_before(&self, g: &Glyph) -> bool {
    let em = g.font_size.max(1e-6);
    let (from, _, base) = upright(g);
    let (gap, drop) = (from - self.end, (base - self.base).abs());
    let apart = if g.starts_object {
      // Where either end is a guess, there is no saying that the two adjoin.
      !(g.measured && self.end_measured)
        || gap.abs() > ADJOINING_EM * em
        || drop > ADJOINING_EM * em
    } else {
      drop > 0.5 * em || gap > WORD_GAP_EM * em || gap < -BACKTRACK_EM * em
    };
    g.break_before || g.turn != self.run.turn || apart
  }
}

/// Group consecutive glyphs into words: split at space glyphs, explicit word
/// gaps, baseline changes, backwards pen moves, and gaps along the baseline. A glyph that opens
/// a text object carries the word before it on only where it adjoins it. Glyphs are held
/// against each other the way they run, so text that runs up or down the page, or backwards,
/// makes words as text that runs across it does; and each word comes with the way it runs.
pub(crate) fn glyphs_to_words(glyphs: &[Glyph]) -> (Vec<Word>, Vec<Run>) {
  let mut words: Vec<Building> = Vec::new();
  let mut current: Option<Building> = None;
  for g in glyphs {
    if g.is_space {
      words.extend(current.take());
      continue;
    }
    match current.as_mut() {
      Some(building) if !building.ends_before(g) => building.extend(g),
      _ => {
        words.extend(current.take());
        current = Some(Building::begin(g));
      }
    }
  }
  words.extend(current);
  words
    .into_iter()
    .filter(|building| !building.word.text.trim().is_empty())
    .map(|building| (building.word, building.run))
    .unzip()
}

#[cfg(test)]
mod tests;
