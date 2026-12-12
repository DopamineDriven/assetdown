//! `xlsxdown`'s notes and comment threads to the comments JavaScript sees.

use xlsxdown::{Comment, Workbook, cell_ref};

use crate::types::{CellComment, CommentReply, CommentThread, SheetComments, SpreadsheetOptions};

fn public_comment(comment: &Comment) -> CellComment {
  CellComment {
    r#ref: cell_ref(comment.row, comment.col),
    row: comment.row,
    col: comment.col,
    author: comment.author.clone(),
    text: comment.text.clone(),
    thread: comment.thread.as_ref().map(|thread| CommentThread {
      date: thread.date.clone(),
      resolved: thread.resolved,
      replies: thread
        .replies
        .iter()
        .map(|reply| CommentReply {
          author: reply.author.clone(),
          date: reply.date.clone(),
          text: reply.text.clone(),
        })
        .collect(),
    }),
  }
}

/// The comments of the sheets `opts` selects, a sheet with none included. A comment is listed
/// whether or not the row or the column of its cell is hidden.
pub(crate) fn comments_of(workbook: &Workbook, opts: &SpreadsheetOptions) -> Vec<SheetComments> {
  workbook
    .selected_sheets(opts.sheets.as_deref(), opts.hidden_sheets.unwrap_or(false))
    .into_iter()
    .map(|sheet| SheetComments {
      sheet: sheet.name.clone(),
      index: sheet.index,
      hidden: sheet.hidden,
      comments: sheet.comments.iter().map(public_comment).collect(),
    })
    .collect()
}

#[cfg(test)]
mod tests;
