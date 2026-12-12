use xlsxdown::{Reply, Thread};

use super::*;

fn form() -> Workbook {
  let path = concat!(env!("CARGO_MANIFEST_DIR"), "/__test__/fixtures/form.xlsx");
  let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"));
  Workbook::open(bytes).unwrap()
}

fn every_sheet() -> SpreadsheetOptions {
  SpreadsheetOptions {
    hidden_sheets: Some(true),
    ..SpreadsheetOptions::default()
  }
}

#[test]
fn a_workbook_with_no_comments_lists_each_selected_sheet_with_none() {
  let book = form();
  let visible = comments_of(&book, &SpreadsheetOptions::default());
  assert!(!visible.is_empty());
  assert!(
    visible
      .iter()
      .all(|sheet| !sheet.hidden && sheet.comments.is_empty())
  );
  assert_eq!(comments_of(&book, &every_sheet()).len(), book.sheets.len());
}

#[test]
fn a_note_and_a_thread_are_given_by_cell_with_who_wrote_each_and_when() {
  let mut book = form();
  book.sheets[0].comments = vec![
    Comment {
      row: 1,
      col: 1,
      author: Some("jdoe".to_string()),
      text: "jdoe:\nCheck the labor rate".to_string(),
      thread: None,
    },
    Comment {
      row: 11,
      col: 27,
      author: None,
      text: "Is this the agreed rate?".to_string(),
      thread: Some(Thread {
        date: Some("2031-03-04T09:30:00.00".to_string()),
        resolved: true,
        replies: vec![Reply {
          author: Some("Sam Reviewer".to_string()),
          date: None,
          text: "Yes, per the contract".to_string(),
        }],
      }),
    },
  ];
  let listed = comments_of(&book, &SpreadsheetOptions::default());
  let first = &listed[0];
  assert_eq!(
    (first.sheet.as_str(), first.index),
    (book.sheets[0].name.as_str(), 0)
  );
  assert_eq!(
    first.comments,
    [
      CellComment {
        r#ref: "B2".to_string(),
        row: 1,
        col: 1,
        author: Some("jdoe".to_string()),
        text: "jdoe:\nCheck the labor rate".to_string(),
        thread: None,
      },
      CellComment {
        r#ref: "AB12".to_string(),
        row: 11,
        col: 27,
        author: None,
        text: "Is this the agreed rate?".to_string(),
        thread: Some(CommentThread {
          date: Some("2031-03-04T09:30:00.00".to_string()),
          resolved: true,
          replies: vec![CommentReply {
            author: Some("Sam Reviewer".to_string()),
            date: None,
            text: "Yes, per the contract".to_string(),
          }],
        }),
      },
    ]
  );
}
