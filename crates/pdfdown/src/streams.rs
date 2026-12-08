//! Streams as the rest of this crate reads them: with their filters written in their own
//! dictionaries.
//!
//! A stream says how its bytes are coded in `/Filter`, and what the coding needs in
//! `/DecodeParms`. Either may be written as a reference to another object. The library this
//! crate sits on reads them only where they are written in the stream's own dictionary, and
//! takes a stream whose `/Filter` is a reference for one that is not coded at all: the bytes
//! come back as they are kept, a page's content parses as nothing, and the page reads as empty.
//! So the references are followed once, when a document is loaded, and every reader after that
//! finds the filters where it looks for them.

use lopdf::{DecompressError, Dictionary, Document, Object, ObjectId, Stream};

/// The entries of a stream's dictionary that say how its bytes are coded.
const CODING: [&[u8]; 2] = [b"Filter", b"DecodeParms"];

/// A document parsed from `bytes`, with every stream's filters written out.
pub fn load(bytes: &[u8]) -> Result<Document, lopdf::Error> {
  let mut document = Document::load_mem(bytes)?;
  write_filters_out(&mut document);
  Ok(document)
}

/// Write each stream's filters and their parameters into the stream's own dictionary, where
/// either was written as a reference, or holds one.
pub fn write_filters_out(document: &mut Document) {
  // What each reference leads to is read first, while nothing in the document is changing.
  let written: Vec<(ObjectId, &[u8], Object)> = document
    .objects
    .iter()
    .filter_map(|(id, object)| Some((*id, object.as_stream().ok()?)))
    .flat_map(|(id, stream)| {
      CODING
        .iter()
        .filter_map(move |key| Some((id, *key, stream.dict.get(key).ok()?)))
    })
    .filter_map(|(id, key, held)| Some((id, key, written_out(document, held, &mut Vec::new())?)))
    .collect();
  for (id, key, value) in written {
    if let Some(Object::Stream(stream)) = document.objects.get_mut(&id) {
      stream.dict.set(key, value);
    }
  }
}

/// `held` with every reference in it followed: a name, an array of names, a dictionary of
/// parameters, or an array of those. None when there is nothing in it to follow, which leaves
/// what was written as it is.
///
/// Two kinds of reference are not followed. One that leads back to an object already being
/// followed goes round, and `seen` is how that is known. One that leads to a stream is how a
/// stream has to be named: the tables a JBIG2 picture shares with others are kept that way.
fn written_out(document: &Document, held: &Object, seen: &mut Vec<ObjectId>) -> Option<Object> {
  match held {
    Object::Reference(id) => {
      if seen.contains(id) {
        return None;
      }
      let target = document.get_object(*id).ok()?;
      if matches!(target, Object::Stream(_)) {
        return None;
      }
      seen.push(*id);
      let out = written_out(document, target, seen).unwrap_or_else(|| target.clone());
      seen.pop();
      Some(out)
    }
    Object::Array(items) => {
      let outs: Vec<Option<Object>> = items
        .iter()
        .map(|item| written_out(document, item, seen))
        .collect();
      outs.iter().any(Option::is_some).then(|| {
        let written = items
          .iter()
          .zip(outs)
          .map(|(item, out)| out.unwrap_or_else(|| item.clone()));
        Object::Array(written.collect())
      })
    }
    Object::Dictionary(entries) => {
      let outs: Vec<(&Vec<u8>, &Object, Option<Object>)> = entries
        .iter()
        .map(|(key, value)| (key, value, written_out(document, value, seen)))
        .collect();
      outs.iter().any(|(_, _, out)| out.is_some()).then(|| {
        let mut written = Dictionary::new();
        for (key, value, out) in outs {
          written.set(key.clone(), out.unwrap_or_else(|| value.clone()));
        }
        Object::Dictionary(written)
      })
    }
    _ => None,
  }
}

/// What a stream says of how its bytes are coded.
enum Coding<'a> {
  /// It names no filter: its bytes are its content.
  Plain,
  /// The filters to undo, in order.
  Filters(Vec<&'a [u8]>),
  /// It names a filter, in a way that cannot be read: a reference that leads nowhere, or
  /// something that is neither a name nor a list of names.
  Unreadable,
}

fn coding(stream: &Stream) -> Coding<'_> {
  match stream.dict.get(b"Filter") {
    Err(_) | Ok(Object::Null) => Coding::Plain,
    Ok(_) => stream.filters().map_or(Coding::Unreadable, Coding::Filters),
  }
}

/// A page's content, and what could not be read of it.
pub(crate) struct PageContent {
  /// The page's content streams decoded and joined, a line break after each.
  pub bytes: Vec<u8>,
  /// One entry for each stream that did not decode, saying why.
  pub unread: Vec<String>,
}

/// The content of a page, holding no more than `limit` bytes of it at once.
///
/// A stream that cannot be decoded is read as it is kept, as the library underneath reads it:
/// a writer that names a filter it did not apply is still read. What is new here is that it is
/// said, so that a page that comes back empty for this reason never does so in silence.
pub(crate) fn page_content(
  document: &Document,
  page_id: ObjectId,
  limit: usize,
) -> Result<PageContent, lopdf::Error> {
  let over = || lopdf::Error::Decompress(DecompressError::MemoryLimitExceeded { limit });
  let mut content = PageContent {
    bytes: Vec::new(),
    unread: Vec::new(),
  };
  for id in document.get_page_contents(page_id) {
    let Ok(stream) = document.get_object(id).and_then(Object::as_stream) else {
      continue;
    };
    let remaining = limit.saturating_sub(content.bytes.len());
    let decoded = match coding(stream) {
      Coding::Plain => None,
      Coding::Unreadable => {
        content.unread.push(
          "a content stream names its filter in a way that cannot be read, and was read as it is kept"
            .to_string(),
        );
        None
      }
      Coding::Filters(names) => match stream.decompressed_content_with_limit(remaining) {
        Ok(decoded) => Some(decoded),
        Err(error @ lopdf::Error::Decompress(DecompressError::MemoryLimitExceeded { .. })) => {
          return Err(error);
        }
        Err(error) => {
          let named: Vec<_> = names
            .iter()
            .map(|name| String::from_utf8_lossy(name))
            .collect();
          content.unread.push(format!(
            "a content stream coded as {} could not be decoded ({error}), and was read as it is kept",
            named.join(", ")
          ));
          None
        }
      },
    };
    match decoded {
      Some(decoded) => content.bytes.extend_from_slice(&decoded),
      None if stream.content.len() <= remaining => content.bytes.extend_from_slice(&stream.content),
      None => return Err(over()),
    }
    content.bytes.push(b'\n');
  }
  Ok(content)
}

#[cfg(test)]
mod tests;
