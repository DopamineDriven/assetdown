use super::*;
use crate::testing::{MAIN as MAIN_PART, Parts, SheetSpec, sheet_path};
use crate::workbook::Workbook;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const THREADS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments";
const CELLS: &str = r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>"#;

fn note(row: u32, col: u32, author: Option<&str>, text: &str) -> Comment {
  Comment {
    row,
    col,
    author: author.map(str::to_string),
    text: text.to_string(),
    thread: None,
  }
}

/// A workbook of one sheet, `Data`, with the notes part given and whatever else `more` adds.
fn with_notes(notes: &str, more: impl FnOnce(&mut Parts, &str)) -> Workbook {
  let sheets = [SheetSpec::visible("Data", CELLS)];
  let mut parts = Parts::workbook(&sheets, "").part("xl/comments1.xml", notes);
  let data = sheet_path(1);
  parts.relate(&data, "comments", "xl/comments1.xml");
  more(&mut parts, &data);
  parts.open().unwrap()
}

#[test]
fn a_note_gives_its_cell_who_wrote_it_and_the_whole_of_its_text() {
  // As Excel writes one: the author's name on a line of its own, in bold, then the note,
  // each stretch of formatting a run. A run that says how the text is read aloud is no text.
  let notes = format!(
    r#"<comments xmlns="{MAIN}"><authors><author>jdoe</author><author>A. Reviewer</author></authors><commentList>
      <comment ref="C3" authorId="1"><text><t>Rate agreed by phone</t></text></comment>
      <comment ref="B2" authorId="0"><text><r><rPr><b/></rPr><t>jdoe:</t></r><r><t xml:space="preserve">
Check the </t></r><r><t>labor rate</t></r><rPh sb="0" eb="1"><t>ignored</t></rPh></text></comment>
    </commentList></comments>"#
  );
  let book = with_notes(&notes, |_, _| {});
  assert_eq!(
    book.sheets[0].comments,
    [
      note(1, 1, Some("jdoe"), "jdoe:\nCheck the labor rate"),
      note(2, 2, Some("A. Reviewer"), "Rate agreed by phone"),
    ],
    "in the order of their cells, whatever order the part lists them in"
  );
  assert!(book.sheets[0].warnings.is_empty());
}

#[test]
fn a_note_with_no_author_listed_has_none_and_one_on_no_cell_is_left_out_with_a_warning() {
  let notes = format!(
    r#"<comments xmlns="{MAIN}"><authors><author></author></authors><commentList>
      <comment ref="A1" authorId="0"><text><t>blank author</t></text></comment>
      <comment ref="A2" authorId="7"><text><t>no such author</t></text></comment>
      <comment ref="A3"><text><t>no author at all</t></text></comment>
      <comment ref="nowhere" authorId="0"><text><t>lost</t></text></comment>
      <comment ref="D4:E5" authorId="0"><text><t>on a range</t></text></comment>
    </commentList></comments>"#
  );
  let book = with_notes(&notes, |_, _| {});
  assert_eq!(
    book.sheets[0].comments,
    [
      note(0, 0, None, "blank author"),
      note(1, 0, None, "no such author"),
      note(2, 0, None, "no author at all"),
      note(3, 3, None, "on a range"),
    ]
  );
  assert_eq!(
    book.sheets[0].warnings,
    ["a comment on `nowhere` was left out: that is no cell"]
  );
}

/// The note Excel leaves where a thread is, for a reader that predates threads.
fn placeholder(cell: &str, thread: &str) -> String {
  format!(
    r#"<comments xmlns="{MAIN}"><authors><author>tc={thread}</author><author>jdoe</author></authors><commentList>
      <comment ref="{cell}" authorId="0"><text><t>[Threaded comment]

Your version of Excel allows you to read this threaded comment; however, any edits to it will get removed if the file is opened in a newer version of Excel.

Comment:
    Is this the agreed rate?
Reply:
    Yes, per the contract</t></text></comment>
      <comment ref="A1" authorId="1"><text><t>a note beside it</t></text></comment>
    </commentList></comments>"#
  )
}

const THREAD: &str = "{11111111-1111-1111-1111-111111111111}";

fn thread_part() -> String {
  format!(
    r#"<ThreadedComments xmlns="{THREADS}">
      <threadedComment ref="B2" dT="2031-03-04T09:30:00.00" personId="{{AAAAAAAA-0000-0000-0000-000000000001}}" id="{THREAD}" done="1"><text>Is this the agreed rate?</text></threadedComment>
      <threadedComment ref="B2" dT="2031-03-04T10:05:12.50" personId="{{AAAAAAAA-0000-0000-0000-000000000002}}" id="{{22222222-2222-2222-2222-222222222222}}" parentId="{THREAD}"><text>Yes, per the contract</text></threadedComment>
      <threadedComment ref="B2" dT="2031-03-05T08:00:00.00" personId="{{AAAAAAAA-0000-0000-0000-000000000009}}" id="{{33333333-3333-3333-3333-333333333333}}" parentId="{THREAD}"><text>Thanks</text></threadedComment>
    </ThreadedComments>"#
  )
}

const PEOPLE: &str = r#"<personList xmlns="http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments">
  <person displayName="Jane Doe" id="{AAAAAAAA-0000-0000-0000-000000000001}" userId="jdoe@example.com" providerId="AD"/>
  <person displayName="Sam Reviewer" id="{AAAAAAAA-0000-0000-0000-000000000002}" userId="sam@example.com" providerId="AD"/>
</personList>"#;

#[test]
fn a_thread_gives_its_first_comment_and_its_replies_each_with_who_wrote_it_and_when() {
  let book = with_notes(&placeholder("B2", THREAD), |parts, data| {
    parts.relate(
      data,
      "threadedComment",
      "xl/threadedComments/threadedComment1.xml",
    );
    parts.relate(MAIN_PART, "person", "xl/persons/person.xml");
    *parts = std::mem::take(parts)
      .part("xl/threadedComments/threadedComment1.xml", &thread_part())
      .part("xl/persons/person.xml", PEOPLE);
  });
  let reply = |author: Option<&str>, date: &str, text: &str| Reply {
    author: author.map(str::to_string),
    date: Some(date.to_string()),
    text: text.to_string(),
  };
  assert_eq!(
    book.sheets[0].comments,
    [
      note(0, 0, Some("jdoe"), "a note beside it"),
      Comment {
        row: 1,
        col: 1,
        author: Some("Jane Doe".to_string()),
        text: "Is this the agreed rate?".to_string(),
        thread: Some(Thread {
          date: Some("2031-03-04T09:30:00.00".to_string()),
          resolved: true,
          replies: vec![
            reply(
              Some("Sam Reviewer"),
              "2031-03-04T10:05:12.50",
              "Yes, per the contract"
            ),
            reply(None, "2031-03-05T08:00:00.00", "Thanks"),
          ],
        }),
      },
    ],
    "the thread stands where the note Excel left for older readers was, and is not listed twice"
  );
  assert!(book.sheets[0].warnings.is_empty());
}

#[test]
fn a_thread_is_read_without_the_note_left_for_it_and_without_a_list_of_people() {
  let sheets = [SheetSpec::visible("Data", CELLS)];
  let mut parts =
    Parts::workbook(&sheets, "").part("xl/threadedComments/threadedComment1.xml", &thread_part());
  parts.relate(
    &sheet_path(1),
    "threadedComment",
    "xl/threadedComments/threadedComment1.xml",
  );
  let book = parts.open().unwrap();
  let [comment] = book.sheets[0].comments.as_slice() else {
    panic!(
      "one comment was expected, found {:?}",
      book.sheets[0].comments
    );
  };
  assert_eq!(
    (comment.row, comment.col, comment.author.as_deref()),
    (1, 1, None)
  );
  assert_eq!(comment.text, "Is this the agreed rate?");
  let thread = comment.thread.as_ref().expect("a thread");
  assert_eq!(thread.replies.len(), 2);
  assert!(thread.replies.iter().all(|reply| reply.author.is_none()));
}

#[test]
fn a_note_that_only_looks_like_one_left_for_a_thread_is_a_note() {
  // No thread stands behind it, so it is all the sheet has for that cell.
  let book = with_notes(&placeholder("B2", THREAD), |_, _| {});
  let texts: Vec<&str> = book.sheets[0]
    .comments
    .iter()
    .map(|comment| comment.text.lines().next().unwrap_or(""))
    .collect();
  assert_eq!(texts, ["a note beside it", "[Threaded comment]"]);
  assert_eq!(
    book.sheets[0].comments[1].author.as_deref(),
    Some("tc={11111111-1111-1111-1111-111111111111}")
  );
}

#[test]
fn a_reply_to_nothing_is_a_comment_of_its_own_and_a_part_that_cannot_be_read_is_left_out() {
  let orphan = format!(
    r#"<ThreadedComments xmlns="{THREADS}"><threadedComment ref="C5" dT="2031-03-04T09:30:00.00" id="{{44444444-4444-4444-4444-444444444444}}" parentId="{{99999999-9999-9999-9999-999999999999}}"><text>to nothing</text></threadedComment></ThreadedComments>"#
  );
  let sheets = [SheetSpec::visible("Data", CELLS)];
  let mut parts = Parts::workbook(&sheets, "")
    .part("xl/threadedComments/threadedComment1.xml", &orphan)
    .part("xl/comments1.xml", "<comments");
  let data = sheet_path(1);
  parts.relate(
    &data,
    "threadedComment",
    "xl/threadedComments/threadedComment1.xml",
  );
  parts.relate(&data, "comments", "xl/comments1.xml");
  let book = parts.open().unwrap();
  let [comment] = book.sheets[0].comments.as_slice() else {
    panic!(
      "one comment was expected, found {:?}",
      book.sheets[0].comments
    );
  };
  assert_eq!(
    (comment.row, comment.col, comment.text.as_str()),
    (4, 2, "to nothing")
  );
  assert!(
    book.sheets[0].warnings[0].starts_with("xl/comments1.xml was left out"),
    "{:?}",
    book.sheets[0].warnings
  );
}

#[test]
fn a_file_s_comments_are_reached_through_its_relationships() {
  let notes = format!(
    r#"<comments xmlns="{MAIN}"><authors><author>jdoe</author></authors><commentList><comment ref="B2" authorId="0"><text><t>from a file</t></text></comment></commentList></comments>"#
  );
  let sheets = [SheetSpec::visible("Data", CELLS)];
  let mut parts = Parts::workbook(&sheets, "").part("xl/comments1.xml", &notes);
  parts.relate(&sheet_path(1), "comments", "xl/comments1.xml");
  let bytes =
    parts.package("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml");
  let book = Workbook::open(bytes).unwrap();
  assert_eq!(
    book.sheets[0].comments,
    [note(1, 1, Some("jdoe"), "from a file")]
  );
  assert_eq!(book.metadata().comment_count, 1);
}
