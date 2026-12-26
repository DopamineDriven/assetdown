//! What a Word document says must be printed.

use docxdown::{
  Block, ChartKind, Document, Image, ImageRef, Inline, MetafileContent, each_inline, each_paragraph,
};

use super::pictures::Wanted;
use super::text::Counts;

/// What Word would print from a document, as far as the check can hold a PDF to it.
#[derive(Debug, Default)]
pub(crate) struct Expected {
  /// The letters and digits of everything printed.
  pub text: Counts,
  /// Every place a bitmap picture is used.
  pub pictures: Vec<Wanted>,
  /// Pictures that cannot be held against a painted one: true drawings and unknown formats.
  pub unchecked: u32,
  /// Pictures the document links to and does not hold.
  pub linked: u32,
}

/// A width over a height, when both are more than nothing.
fn shape(width: Option<f64>, height: Option<f64>) -> Option<f64> {
  let (width, height) = (width?, height?);
  (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0).then_some(width / height)
}

/// Whether a picture is one an engine paints as a picture, so that its shape can be looked for.
fn is_bitmap(image: &Image) -> bool {
  match (image.metafile, image.mime) {
    (Some(MetafileContent::Bitmap { .. }), _) => true,
    (Some(MetafileContent::Drawing | MetafileContent::Mixed), _) => false,
    // A format the reader does not know, and the one vector format that is not a metafile.
    (None, None | Some("image/svg+xml")) => false,
    (None, Some(_)) => true,
  }
}

impl Expected {
  fn picture(&mut self, document: &Document, used: &ImageRef, repeats: bool) {
    let image = usize::try_from(used.image)
      .ok()
      .and_then(|at| document.images.get(at));
    match image {
      Some(image) if image.linked => self.linked += 1,
      // A picture that stands in for a drawing is not painted where the drawing can be drawn.
      Some(image) if is_bitmap(image) && used.vector.is_none() => self.pictures.push(Wanted {
        placed: shape(used.display_width, used.display_height),
        pixels: shape(image.width.map(f64::from), image.height.map(f64::from)),
        cropped: used.cropped,
        repeats,
      }),
      Some(_) | None => self.unchecked += 1,
    }
  }

  /// Takes the words a chart shows whatever its size and however crowded it is: its title, and
  /// what its legend lists when it has one. A legend names each series, except of a pie or a
  /// doughnut, where it names the slices. An engine that draws the chart prints these; one
  /// that leaves the chart out does not, and its other words (the labels along its axes, which
  /// are thinned to fit) are not asked for. A chart with neither a title nor a legend has
  /// nothing to be found by, and is counted as unchecked.
  fn chart(&mut self, document: &Document, at: u32) {
    let chart = usize::try_from(at)
      .ok()
      .and_then(|at| document.charts.get(at))
      .map(|used| &used.chart);
    let mut words: Vec<&str> = chart
      .and_then(|chart| chart.title.as_deref())
      .into_iter()
      .collect();
    for series in chart
      .filter(|chart| chart.legend)
      .into_iter()
      .flat_map(|chart| &chart.series)
    {
      match series.kind {
        ChartKind::Pie | ChartKind::Doughnut => {
          // Every series of a pie has the same slices, and the legend lists them once.
          for slice in &series.categories {
            if !words.contains(&slice.as_str()) {
              words.push(slice);
            }
          }
        }
        _ => words.extend(series.name.as_deref()),
      }
    }
    let mut counted = Counts::default();
    for word in &words {
      counted.add(word);
    }
    if counted.total() == 0 {
      self.unchecked += 1;
      return;
    }
    for word in words {
      self.text.add(word);
    }
  }

  /// Takes what `blocks` print: for each paragraph, what stands in front of it as a list item,
  /// then its text and its pictures. Hidden text is not printed, and the stored result of a
  /// field Word works out again is not what is printed.
  fn take(&mut self, document: &Document, blocks: &[Block], repeats: bool) {
    each_paragraph(blocks, &mut |paragraph| {
      if let Some(item) = &paragraph.list {
        self.text.add(&item.marker);
      }
      each_inline(&paragraph.inlines, &mut |inline| match inline {
        Inline::Text(run) if !run.hidden && !run.recomputed => self.text.add(&run.text),
        Inline::Image(used) => self.picture(document, used, repeats),
        Inline::Chart(at) => self.chart(document, *at),
        Inline::Text(_)
        | Inline::Link(_)
        | Inline::NoteRef(_)
        | Inline::CommentRef(_)
        | Inline::Break(_)
        | Inline::Tab => {}
      });
    });
  }
}

/// The headers and the footers that are printed, as places in the document's lists of them.
///
/// A document of one section and one page, where that section gives its first page a header and
/// footer of its own, prints those and never the usual ones. Everywhere else the answer is the
/// parts any section prints: which pages a section came to is not known here.
fn printed_parts(document: &Document, pdf_pages: u32) -> (Vec<u32>, Vec<u32>) {
  match document.sections.as_slice() {
    [only] if only.title_page && pdf_pages == 1 => (
      only.headers.first.into_iter().collect(),
      only.footers.first.into_iter().collect(),
    ),
    _ => (document.headers_in_use(), document.footers_in_use()),
  }
}

/// What Word would print from `document`, given how many pages the PDF made from it has: the
/// body, the notes something refers to, and the headers and footers that are printed, with the
/// pictures and the charts in them. Comments are never printed.
pub(crate) fn expected(document: &Document, pdf_pages: u32) -> Expected {
  let mut expected = Expected::default();
  expected.take(document, &document.blocks, false);
  // A note nothing refers to has no page, and is not printed.
  for note in document.notes.iter().filter(|note| note.page > 0) {
    expected.take(document, &note.blocks, false);
  }
  let (headers, footers) = printed_parts(document, pdf_pages);
  let parts = [(&document.headers, headers), (&document.footers, footers)];
  for (all, printed) in parts {
    for part in printed
      .into_iter()
      .filter_map(|at| all.get(usize::try_from(at).ok()?))
    {
      expected.take(document, &part.blocks, true);
    }
  }
  expected
}
