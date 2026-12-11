//! How a document is converted.

use std::path::PathBuf;

use docxdown::Limits;

use crate::engine::Setup;

/// Which view of a document's tracked changes to print.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Revisions {
  /// As the document reads with every change accepted: insertions plain, deletions dropped.
  #[default]
  Final,
  /// Insertions underlined and deletions struck through where they stand, with a bar in the
  /// margin beside each changed line. Comments are not printed.
  Markup,
}

/// How documents are converted. Build one and keep it: a font passed as bytes is parsed when it
/// is added, once, however many conversions follow.
///
/// With nothing set, the fonts are the machine's and the ones a document embeds, the machine's
/// font list is cached on disk, tracked changes print as final text, the reader's bounds are
/// its defaults, and no picture is turned away for its size. No fonts ship with this crate.
#[derive(Debug, Clone, Default)]
pub struct Options {
  pub(crate) engine: Setup,
  pub(crate) revisions: Revisions,
  pub(crate) limits: Limits,
  pub(crate) max_picture_pixels: Option<u64>,
}

// One `Options` is shared by conversions on many threads.
const _: () = {
  const fn send_sync<T: Send + Sync>() {}
  send_sync::<Options>();
};

impl Options {
  pub fn new() -> Options {
    Options::default()
  }

  /// A TrueType or OpenType file, or a collection of them, used before an installed face of
  /// the same family and style. Bytes that hold no usable face are passed over.
  pub fn font(self, data: Vec<u8>) -> Options {
    Options {
      engine: self.engine.font(data),
      ..self
    }
  }

  /// Folders of fonts searched before the machine's own; the first one listed wins. Replaces
  /// any folders set before.
  pub fn font_dirs(self, dirs: impl IntoIterator<Item = impl Into<PathBuf>>) -> Options {
    Options {
      engine: self
        .engine
        .font_dirs(dirs.into_iter().map(Into::into).collect()),
      ..self
    }
  }

  /// Whether the machine's fonts are searched (they are unless this is turned off). Turned off,
  /// the fonts are the ones passed, the folders named, and the ones a document embeds.
  pub fn system_fonts(self, on: bool) -> Options {
    Options {
      engine: self.engine.system_fonts(on),
      ..self
    }
  }

  /// Whether the list of the machine's fonts is kept on disk between conversions (it is unless
  /// this is turned off). A font folder is read again when its modification time changes.
  /// Under WebAssembly there is nowhere to keep it, and it is off whatever is asked.
  pub fn font_cache(self, on: bool) -> Options {
    Options {
      engine: self.engine.font_cache(on),
      ..self
    }
  }

  /// Which view of the tracked changes to print.
  pub fn revisions(self, view: Revisions) -> Options {
    Options {
      engine: self.engine.revisions(view),
      revisions: view,
      ..self
    }
  }

  /// The bounds the source is read within, before the engine sees it. A document past one of
  /// them is refused and not converted. A caller that trusts its documents can raise any.
  pub fn limits(self, limits: Limits) -> Options {
    Options { limits, ..self }
  }

  /// The most pixels a picture may claim, as its width times its height. A document holding a
  /// raster picture that claims more is refused and not converted. There is no ceiling unless
  /// one is set here: `None`, which is where this starts, turns no picture away for its size.
  pub fn max_picture_pixels(self, pixels: Option<u64>) -> Options {
    Options {
      max_picture_pixels: pixels,
      ..self
    }
  }
}
