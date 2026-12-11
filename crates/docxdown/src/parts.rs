//! Which headers and footers a document prints.
//!
//! A package can hold headers and footers that no page shows: one for the first page of a
//! section that has no title page, one for even pages in a document that does not tell odd and
//! even pages apart.

use std::collections::BTreeSet;

use crate::model::{Document, PartRefs, Section};
use crate::xml::{child, on_off};

/// Whether the settings part says the document tells odd and even pages apart.
pub(crate) fn odd_and_even(settings: Option<&roxmltree::Document<'_>>) -> bool {
  settings.is_some_and(|doc| on_off(child(doc.root_element(), "evenAndOddHeaders")) == Some(true))
}

impl Document {
  /// The parts the sections print, from the refs `of` picks: a section prints its default part
  /// always, its first-page part when it has a title page, and its even-page part when the
  /// document tells odd and even pages apart.
  fn in_use(&self, of: fn(&Section) -> PartRefs) -> Vec<u32> {
    let mut used = BTreeSet::new();
    for section in &self.sections {
      let refs = of(section);
      used.extend(refs.default);
      if section.title_page {
        used.extend(refs.first);
      }
      if self.odd_and_even {
        used.extend(refs.even);
      }
    }
    used.into_iter().collect()
  }

  /// The headers a section prints, as indices into [`Document::headers`], ascending, each once.
  pub fn headers_in_use(&self) -> Vec<u32> {
    self.in_use(|section| section.headers)
  }

  /// The footers a section prints, as indices into [`Document::footers`], ascending, each once.
  pub fn footers_in_use(&self) -> Vec<u32> {
    self.in_use(|section| section.footers)
  }
}
