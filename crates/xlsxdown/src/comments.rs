//! What people wrote on a sheet's cells: notes, and threads of comments.
//!
//! A note is one text on one cell, with its author. Excel opens it with the author's name
//! and a colon on a line of their own, and that is part of the text as the sheet keeps it.
//! A thread, which a later Excel writes, is a comment and the replies to it, each with who
//! wrote it and when. The people are listed once for the workbook, and a thread names them
//! by an id. Where a thread is, Excel also leaves a note for a reader that predates threads,
//! under an author spelled `tc=` and the thread's id; the thread stands in its place here.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use crate::address::{CellRange, parse_cell_ref};
use crate::workbook::rich_text;

/// A reply to the comment that opens a thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
  pub author: Option<String>,
  /// When it was written, as the file says: `2031-03-04T09:30:00.00`.
  pub date: Option<String>,
  pub text: String,
}

/// What a thread of comments has that a note has not.
#[derive(Debug, Clone, PartialEq)]
pub struct Thread {
  /// When the comment that opens it was written, as the file says.
  pub date: Option<String>,
  /// Whether it was marked as resolved.
  pub resolved: bool,
  pub replies: Vec<Reply>,
}

/// A note on a cell, or the comment that opens a thread on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
  /// The cell it is on: its row and its column, each from nought. One written on a range is
  /// on the range's first cell.
  pub row: u32,
  pub col: u32,
  /// Who wrote it, where the file says.
  pub author: Option<String>,
  /// Its text, whole, as the sheet keeps it.
  pub text: String,
  /// The rest of the thread it opens; none for a note.
  pub thread: Option<Thread>,
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
  node.attribute(name)
}

fn named<'a, 'input>(
  node: Node<'a, 'input>,
  name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
  node
    .descendants()
    .filter(move |n| n.is_element() && n.tag_name().name() == name)
}

/// The cell a comment says it is on.
fn cell_of(reference: &str) -> Option<(u32, u32)> {
  parse_cell_ref(reference)
    .or_else(|| CellRange::parse(reference).map(|range| (range.r0, range.c0)))
}

/// The notes of a sheet, as its comments part lists them. A note that names no cell is left
/// out, with a warning.
pub(crate) fn notes(doc: &Document<'_>, warnings: &mut Vec<String>) -> Vec<Comment> {
  let authors: Vec<&str> = named(doc.root_element(), "author")
    .map(|author| author.text().unwrap_or("").trim())
    .collect();
  let mut notes = Vec::new();
  for comment in named(doc.root_element(), "comment") {
    let reference = attr(comment, "ref").unwrap_or("");
    let Some((row, col)) = cell_of(reference) else {
      warnings.push(format!(
        "a comment on `{reference}` was left out: that is no cell"
      ));
      continue;
    };
    let author = attr(comment, "authorId")
      .and_then(|id| id.parse::<usize>().ok())
      .and_then(|id| authors.get(id))
      .filter(|author| !author.is_empty())
      .map(|author| author.to_string());
    notes.push(Comment {
      row,
      col,
      author,
      text: rich_text(comment),
      thread: None,
    });
  }
  notes
}

/// The people a workbook lists for its threads, each by the id a thread names them by.
pub(crate) fn people(doc: &Document<'_>) -> HashMap<String, String> {
  named(doc.root_element(), "person")
    .filter_map(|person| {
      let name = attr(person, "displayName").filter(|name| !name.trim().is_empty())?;
      Some((attr(person, "id")?.to_string(), name.to_string()))
    })
    .collect()
}

/// A thread as a sheet's part lists it: the id of the comment that opens it, and the
/// comment.
pub(crate) struct Threaded {
  id: Option<String>,
  comment: Comment,
}

/// The threads of a sheet, each comment that answers another set under the one it answers.
/// A reply to a comment the part does not hold is a comment of its own.
pub(crate) fn threads(
  doc: &Document<'_>,
  people: &HashMap<String, String>,
  warnings: &mut Vec<String>,
) -> Vec<Threaded> {
  let mut opened: Vec<Threaded> = Vec::new();
  let mut replies = Vec::new();
  for said in named(doc.root_element(), "threadedComment") {
    let author = attr(said, "personId").and_then(|id| people.get(id).cloned());
    let date = attr(said, "dT").map(str::to_string);
    let text = named(said, "text")
      .next()
      .and_then(|text| text.text())
      .unwrap_or("")
      .to_string();
    if let Some(parent) = attr(said, "parentId") {
      replies.push((parent.to_string(), said, Reply { author, date, text }));
      continue;
    }
    let reference = attr(said, "ref").unwrap_or("");
    let Some((row, col)) = cell_of(reference) else {
      warnings.push(format!(
        "a comment on `{reference}` was left out: that is no cell"
      ));
      continue;
    };
    opened.push(Threaded {
      id: attr(said, "id").map(str::to_string),
      comment: Comment {
        row,
        col,
        author,
        text,
        thread: Some(Thread {
          date,
          resolved: matches!(attr(said, "done"), Some("1" | "true")),
          replies: Vec::new(),
        }),
      },
    });
  }
  for (parent, said, reply) in replies {
    let answered = opened
      .iter_mut()
      .find(|thread| thread.id.as_deref() == Some(parent.as_str()))
      .and_then(|thread| thread.comment.thread.as_mut());
    match answered {
      Some(thread) => thread.replies.push(reply),
      None => {
        let Some((row, col)) = cell_of(attr(said, "ref").unwrap_or("")) else {
          continue;
        };
        opened.push(Threaded {
          id: attr(said, "id").map(str::to_string),
          comment: Comment {
            row,
            col,
            author: reply.author,
            text: reply.text,
            thread: Some(Thread {
              date: reply.date,
              resolved: false,
              replies: Vec::new(),
            }),
          },
        });
      }
    }
  }
  opened
}

/// A sheet's comments, in the order of their cells: its notes, with each thread in place of
/// the note Excel left for it. That note is on the thread's cell, under an author spelled
/// `tc=` and the thread's id.
pub(crate) fn settled(mut notes: Vec<Comment>, threads: Vec<Threaded>) -> Vec<Comment> {
  for Threaded { id, comment } in threads {
    let left_for_it = id.map(|id| format!("tc={id}"));
    notes.retain(|note| {
      (note.row, note.col) != (comment.row, comment.col)
        || left_for_it.is_none()
        || note.author != left_for_it
    });
    notes.push(comment);
  }
  notes.sort_by_key(|comment| (comment.row, comment.col));
  notes
}

#[cfg(test)]
mod tests;
