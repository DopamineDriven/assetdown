//! The tables of a page as JavaScript sees them: mirrors of `contentdown`'s table types. They
//! go one way, out: a table is read from pages, and pages are what a caller hands in.

use napi_derive::napi;

/// What a table's columns were found by: `Grid`, the lines the page draws up it, or
/// `Alignment`, how the cells of its lines stand over each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(string_enum)]
pub enum TableSource {
  Grid,
  Alignment,
}

/// The edge the cells of a column share. `Mixed` is no edge, and no middle, that they share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(string_enum)]
pub enum ColumnAlignment {
  Left,
  Right,
  Center,
  Mixed,
}

/// What most cells of a column hold: `Number` where more than half of the cells that hold
/// anything read as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(string_enum)]
pub enum ColumnKind {
  Text,
  Number,
}

/// The mark a number's decimals follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(string_enum)]
pub enum DecimalMark {
  Point,
  Comma,
}

/// One column of a table: where it lies across the page, and what its cells are like.
#[derive(Debug, Clone, PartialEq)]
#[napi(object, object_from_js = false)]
pub struct TableColumn {
  pub x0: f64,
  pub x1: f64,
  pub alignment: ColumnAlignment,
  pub kind: ColumnKind,
}

/// A number as a cell writes it.
#[derive(Debug, Clone, PartialEq)]
#[napi(object, object_from_js = false)]
pub struct TableNumber {
  /// What it comes to: below nought where the cell writes a minus before or after it, or puts
  /// it in brackets.
  pub value: f64,
  /// The currency's code, where the cell gives one or a sign that only one currency has.
  pub currency: Option<String>,
  /// The currency's sign as the cell writes it (`$`, `€`), where it writes one.
  pub symbol: Option<String>,
  /// The mark its decimals follow: the one the page's numbers use.
  pub decimal: DecimalMark,
}

/// Where a part of a cell's text is in the page's lines: the line, by its index in
/// `PageLayout.lines`, and the stretch of that line's `text`, so that
/// `lines[line].text.slice(start, end)` is the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(object, object_from_js = false)]
pub struct CellSpan {
  pub line: u32,
  pub start: u32,
  pub end: u32,
}

/// One cell: its text, the number it reads as where it reads as one, and where it came from.
/// A cell with nothing in it has an empty text and no words.
#[derive(Debug, Clone, PartialEq)]
#[napi(object, object_from_js = false)]
pub struct TableCell {
  /// The cell's words, a space between each two. The lines of a cell that wraps are joined
  /// the same way.
  pub text: String,
  pub number: Option<TableNumber>,
  /// The cell's words, by their indexes in `PageLayout.words`.
  pub words: Vec<u32>,
  /// The stretch of each line the cell takes its text from, in reading order.
  pub spans: Vec<CellSpan>,
}

/// Which table another carries on: the page it is on, by the page's number (`page`) and by
/// its place in the array the tables came back in (`position`), and its place among that
/// page's tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(object, object_from_js = false)]
pub struct TableLink {
  pub page: u32,
  pub position: u32,
  pub table: u32,
}

/// One table of a page.
#[derive(Debug, Clone, PartialEq)]
#[napi(object, object_from_js = false)]
pub struct Table {
  /// The box its cells lie in, in the frame of the page's words.
  pub x0: f64,
  pub y0: f64,
  pub x1: f64,
  pub y1: f64,
  pub source: TableSource,
  /// Its columns, from the left.
  pub columns: Vec<TableColumn>,
  /// The cell of the heading row that stands over each column, in the order of the columns.
  /// Empty when the table has no heading row.
  pub heading: Vec<TableCell>,
  /// Its rows, from the top, each with one cell for each column.
  pub rows: Vec<Vec<TableCell>>,
  /// The table this one carries on: the nearest before it, on its page or on the page before,
  /// whose columns stand where its own do.
  pub continues: Option<TableLink>,
}

/// The tables of one page.
#[derive(Debug, Clone, PartialEq)]
#[napi(object, object_from_js = false)]
pub struct PageTables {
  /// The page's number, as its layout gives it.
  pub page: u32,
  pub tables: Vec<Table>,
}

impl From<contentdown::tables::TableCell> for TableCell {
  fn from(value: contentdown::tables::TableCell) -> Self {
    TableCell {
      text: value.text,
      number: value.number.map(|number| TableNumber {
        value: number.value,
        currency: number.currency,
        symbol: number.symbol,
        decimal: match number.decimal {
          contentdown::tables::DecimalMark::Point => DecimalMark::Point,
          contentdown::tables::DecimalMark::Comma => DecimalMark::Comma,
        },
      }),
      words: value.words,
      spans: value
        .spans
        .into_iter()
        .map(|span| CellSpan {
          line: span.line,
          start: span.start,
          end: span.end,
        })
        .collect(),
    }
  }
}

impl From<contentdown::tables::TableColumn> for TableColumn {
  fn from(value: contentdown::tables::TableColumn) -> Self {
    TableColumn {
      x0: value.x0,
      x1: value.x1,
      alignment: match value.alignment {
        contentdown::tables::ColumnAlignment::Left => ColumnAlignment::Left,
        contentdown::tables::ColumnAlignment::Right => ColumnAlignment::Right,
        contentdown::tables::ColumnAlignment::Center => ColumnAlignment::Center,
        contentdown::tables::ColumnAlignment::Mixed => ColumnAlignment::Mixed,
      },
      kind: match value.kind {
        contentdown::tables::ColumnKind::Text => ColumnKind::Text,
        contentdown::tables::ColumnKind::Number => ColumnKind::Number,
      },
    }
  }
}

impl From<contentdown::tables::Table> for Table {
  fn from(value: contentdown::tables::Table) -> Self {
    let cells = |row: Vec<contentdown::tables::TableCell>| -> Vec<TableCell> {
      row.into_iter().map(Into::into).collect()
    };
    Table {
      x0: value.x0,
      y0: value.y0,
      x1: value.x1,
      y1: value.y1,
      source: match value.source {
        contentdown::tables::TableSource::Grid => TableSource::Grid,
        contentdown::tables::TableSource::Alignment => TableSource::Alignment,
      },
      columns: value.columns.into_iter().map(Into::into).collect(),
      heading: cells(value.heading),
      rows: value.rows.into_iter().map(cells).collect(),
      continues: value.continues.map(|link| TableLink {
        page: link.page,
        position: link.position,
        table: link.table,
      }),
    }
  }
}

impl From<contentdown::tables::PageTables> for PageTables {
  fn from(value: contentdown::tables::PageTables) -> Self {
    PageTables {
      page: value.page,
      tables: value.tables.into_iter().map(Into::into).collect(),
    }
  }
}

/// The tables of pages a caller hands in, as JavaScript takes them.
pub(crate) fn of_pages(pages: Vec<crate::layout::PageLayout>) -> Vec<PageTables> {
  let pages: Vec<contentdown::PageLayout> = pages.into_iter().map(Into::into).collect();
  of_layout(&pages)
}

/// The tables of pages read here.
pub(crate) fn of_layout(pages: &[contentdown::PageLayout]) -> Vec<PageTables> {
  contentdown::tables::tables(pages)
    .into_iter()
    .map(Into::into)
    .collect()
}
