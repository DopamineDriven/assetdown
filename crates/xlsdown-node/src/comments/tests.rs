use super::*;
use crate::testing::workbook;

#[test]
fn a_note_is_given_by_its_cell_with_who_wrote_it_and_a_hidden_sheet_only_when_asked_for() {
  let mut book = workbook();
  for sheet in &mut book.sheets {
    sheet.comments = vec![Comment {
      row: 2,
      col: 0,
      author: Some("jdoe".to_string()),
      text: format!("jdoe:\non {}", sheet.name),
      thread: None,
    }];
  }
  let hidden = book.sheets.iter().filter(|sheet| sheet.hidden).count();
  assert!(hidden > 0, "the workbook of the tests has a hidden sheet");

  let visible = comments_of(&book, &SpreadsheetOptions::default());
  assert_eq!(visible.len(), book.sheets.len() - hidden);
  let first = &visible[0];
  assert_eq!(
    first.comments,
    [CellComment {
      r#ref: "A3".to_string(),
      row: 2,
      col: 0,
      author: Some("jdoe".to_string()),
      text: format!("jdoe:\non {}", first.sheet),
      thread: None,
    }]
  );

  let every = comments_of(
    &book,
    &SpreadsheetOptions {
      hidden_sheets: Some(true),
      ..SpreadsheetOptions::default()
    },
  );
  assert_eq!(every.len(), book.sheets.len());
  assert!(every.iter().any(|sheet| sheet.hidden));
}
