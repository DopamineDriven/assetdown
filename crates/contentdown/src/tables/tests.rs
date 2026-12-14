use super::*;
use crate::invoice::testing::page;
use crate::layout::{PageLayout, Ruling};

/// Where a run in type of ten points begins for it to end at `x1`: the test pages give a
/// character half an em.
fn ending(x1: f64, text: &str) -> f64 {
  x1 - 5.0 * text.chars().count() as f64
}

/// A page of lines, each a baseline and the cells on it, in type of ten points.
fn page_of(lines: &[(f64, Vec<(f64, &str)>)]) -> PageLayout {
  let runs: Vec<(f64, f64, f64, bool, &str)> = lines
    .iter()
    .flat_map(|(y, cells)| {
      cells
        .iter()
        .map(move |&(x, text)| (x, *y, 10.0, false, text))
    })
    .collect();
  page(&runs)
}

/// A line of a parts table: an item, a description, and three columns of figures set flush
/// right at 345, 450, and 540.
fn parts_line(y: f64, cells: [&str; 5]) -> (f64, Vec<(f64, &str)>) {
  let [item, description, quantity, each, amount] = cells;
  let all = [
    (50.0, item),
    (110.0, description),
    (ending(345.0, quantity), quantity),
    (ending(450.0, each), each),
    (ending(540.0, amount), amount),
  ];
  (
    y,
    all
      .into_iter()
      .filter(|(_, text)| !text.is_empty())
      .collect(),
  )
}

const HEADING: [&str; 5] = ["Item", "Description", "Qty", "Unit Price", "Amount"];

fn only_table(page: PageLayout) -> Table {
  let mut found = tables(&[page]);
  assert_eq!(found.len(), 1);
  let tables = &mut found[0].tables;
  assert_eq!(tables.len(), 1, "{tables:#?}");
  tables.remove(0)
}

fn texts(cells: &[TableCell]) -> Vec<&str> {
  cells.iter().map(|cell| cell.text.as_str()).collect()
}

fn value(cell: &TableCell) -> Option<f64> {
  cell.number.as_ref().map(|number| number.value)
}

#[test]
fn a_table_is_read_from_how_the_cells_of_its_lines_stand_over_each_other() {
  let table = only_table(page_of(&[
    (700.0, vec![(50.0, "Parts fitted at the last inspection")]),
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    parts_line(552.0, ["3", "Labor", "3", "95.00", "285.00"]),
  ]));
  assert_eq!(table.source, TableSource::Alignment);
  assert_eq!(texts(&table.heading), HEADING);
  assert_eq!(table.rows.len(), 3);
  assert_eq!(
    texts(&table.rows[0]),
    ["1", "Seal, main gear", "2", "150.00", "300.00"]
  );
  assert_eq!(
    table
      .rows
      .iter()
      .map(|row| value(&row[4]))
      .collect::<Vec<_>>(),
    [Some(300.0), Some(45.5), Some(285.0)]
  );
  assert_eq!(value(&table.rows[1][1]), None, "words are no number");
  let kinds: Vec<ColumnKind> = table.columns.iter().map(|column| column.kind).collect();
  assert_eq!(
    kinds,
    [
      ColumnKind::Number,
      ColumnKind::Text,
      ColumnKind::Number,
      ColumnKind::Number,
      ColumnKind::Number
    ]
  );
  // Cells all as wide as each other share both edges: figures are taken as set to the right,
  // and words to the left.
  let edges: Vec<ColumnAlignment> = table.columns.iter().map(|c| c.alignment).collect();
  assert_eq!(
    edges,
    [
      ColumnAlignment::Right,
      ColumnAlignment::Left,
      ColumnAlignment::Right,
      ColumnAlignment::Right,
      ColumnAlignment::Right
    ]
  );
  // A column is as wide as the cells it holds, its heading cell among them.
  let amount = &table.columns[4];
  assert_eq!((amount.x0, amount.x1), (510.0, 540.0));
  let description = &table.columns[1];
  assert_eq!((description.x0, description.x1), (110.0, 185.0));
  // The table lies where its cells do: the line of words over it is no part of it.
  assert_eq!((table.x0, table.x1), (50.0, 540.0));
  assert_eq!((table.y0, table.y1), (552.0, 610.0));
  assert_eq!(table.continues, None);
}

#[test]
fn a_cell_says_which_words_and_which_stretch_of_which_line_it_is() {
  let page = page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(
      566.0,
      ["2", "Filtre \u{e0} huile \u{1f6e2}", "1", "45.50", "45.50"],
    ),
  ]);
  let table = only_table(page.clone());
  let cells = table.heading.iter().chain(table.rows.iter().flatten());
  for cell in cells {
    let words: Vec<&str> = cell
      .words
      .iter()
      .map(|&at| page.words[at as usize].text.as_str())
      .collect();
    assert_eq!(words.join(" "), cell.text);
    let [span] = cell.spans.as_slice() else {
      panic!("a cell on one line has one span: {cell:?}");
    };
    // The stretch is counted as a JavaScript string counts, which is not as Rust does for
    // a character past the first 65,536.
    let line: Vec<u16> = page.lines[span.line as usize].text.encode_utf16().collect();
    let stretch = String::from_utf16(&line[span.start as usize..span.end as usize]).unwrap();
    assert_eq!(stretch, cell.text);
  }
  assert_eq!(table.rows[1][1].text, "Filtre \u{e0} huile \u{1f6e2}");
}

#[test]
fn a_description_that_wraps_and_an_amount_a_line_below_belong_to_the_row_above() {
  let table = only_table(page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Repair of the cabin", "1", "950.00", ""]),
    (569.0, vec![(110.0, "window shade motor")]),
    (558.0, vec![(ending(540.0, "950.00"), "950.00")]),
    parts_line(540.0, ["2", "Filter element", "1", "45.50", "45.50"]),
  ]));
  assert_eq!(table.rows.len(), 2);
  let first = &table.rows[0];
  assert_eq!(first[1].text, "Repair of the cabin window shade motor");
  assert_eq!(
    first[1].spans.len(),
    2,
    "a stretch of each line it is set on"
  );
  assert_eq!(value(&first[4]), Some(950.0));
  assert_eq!(value(&table.rows[1][4]), Some(45.5));
}

#[test]
fn a_cell_that_runs_up_to_the_next_is_cut_where_the_columns_of_the_table_part_it() {
  // One row's description ends too near its quantity for the line to be cut between them.
  let long = "Seal assembly, main landing gear, left side";
  let line = |y: f64, cells: [&'static str; 5]| {
    let [item, description, quantity, each, amount] = cells;
    (
      y,
      vec![
        (50.0, item),
        (110.0, description),
        (ending(345.0, quantity), quantity),
        (ending(450.0, each), each),
        (ending(540.0, amount), amount),
      ],
    )
  };
  let table = only_table(page_of(&[
    line(600.0, HEADING),
    line(580.0, ["1", "Brake pad", "4", "40.00", "160.00"]),
    line(566.0, ["2", long, "12", "150.00", "1,800.00"]),
    line(552.0, ["3", "Filter element", "1", "45.50", "45.50"]),
  ]));
  assert_eq!(table.columns.len(), 5);
  assert_eq!(
    texts(&table.rows[1]),
    ["2", long, "12", "150.00", "1,800.00"]
  );
  assert_eq!(table.rows.len(), 3);
}

#[test]
fn a_line_of_words_under_a_row_of_words_is_a_row_and_one_far_below_carries_nothing_on() {
  // What the rows under it are, named in the description column right under the heading.
  let table = only_table(page_of(&[
    parts_line(600.0, HEADING),
    (586.0, vec![(110.0, "Labor")]),
    parts_line(572.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    // Words in the description column two lines' depth below the row: no part of it.
    (548.0, vec![(110.0, "Parts")]),
    parts_line(534.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]));
  assert_eq!(texts(&table.heading), HEADING);
  assert_eq!(
    table
      .rows
      .iter()
      .map(|row| row[1].text.as_str())
      .collect::<Vec<_>>(),
    ["Labor", "Inspect brake", "Parts", "Brake pad"]
  );
}

#[test]
fn a_line_across_the_columns_ends_a_table_and_the_rows_after_it_carry_the_table_on() {
  let found = tables(&[page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    (
      552.0,
      vec![(
        50.0,
        "Second job: the left tire was found worn past its limit and was replaced",
      )],
    ),
    parts_line(538.0, ["3", "Fit tire", "1", "95.00", "95.00"]),
    parts_line(524.0, ["4", "Tire", "1", "410.00", "410.00"]),
  ])]);
  let [first, second] = found[0].tables.as_slice() else {
    panic!("two tables: {:#?}", found[0].tables);
  };
  assert_eq!((first.rows.len(), second.rows.len()), (2, 2));
  assert_eq!(texts(&first.heading), HEADING);
  assert!(
    second.heading.is_empty(),
    "the line across is no heading row"
  );
  assert_eq!(first.continues, None);
  assert_eq!(
    second.continues,
    Some(TableLink {
      page: 1,
      position: 0,
      table: 0
    })
  );
}

#[test]
fn a_table_on_the_next_page_with_its_columns_in_the_same_places_carries_it_on() {
  let first = page_of(&[
    (
      700.0,
      vec![(50.0, "Work done this visit"), (400.0, "Sheet one")],
    ),
    (686.0, vec![(50.0, "Hangar four"), (400.0, "Bay two")]),
    (672.0, vec![(50.0, "Day shift"), (400.0, "Crew B")]),
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]);
  let mut second = page_of(&[
    (
      700.0,
      vec![(50.0, "Work done this visit"), (400.0, "Sheet two")],
    ),
    (686.0, vec![(50.0, "Hangar four"), (400.0, "Bay two")]),
    (672.0, vec![(50.0, "Day shift"), (400.0, "Crew B")]),
    parts_line(640.0, HEADING),
    parts_line(620.0, ["3", "Fit tire", "1", "95.00", "95.00"]),
    parts_line(606.0, ["4", "Tire", "1", "410.00", "410.00"]),
  ]);
  second.page = 2;
  let mut third = second.clone();
  third.page = 3;
  let found = tables(&[first, second, third]);
  assert_eq!((found[0].page, found[1].page), (1, 2));
  // Each page has the block of words at its head, in two columns, and the parts table.
  let links: Vec<Vec<Option<TableLink>>> = found
    .iter()
    .map(|page| page.tables.iter().map(|table| table.continues).collect())
    .collect();
  assert_eq!(
    links,
    [
      vec![None, None],
      vec![
        Some(TableLink {
          page: 1,
          position: 0,
          table: 0
        }),
        Some(TableLink {
          page: 1,
          position: 0,
          table: 1
        })
      ],
      // The page before the third is the second, the second of the pages read.
      vec![
        Some(TableLink {
          page: 2,
          position: 1,
          table: 0
        }),
        Some(TableLink {
          page: 2,
          position: 1,
          table: 1
        })
      ]
    ]
  );
  assert_eq!(texts(&found[1].tables[1].heading), HEADING);
}

#[test]
fn a_line_far_below_a_table_is_not_one_of_its_lines() {
  // A row of figures a good way under the table, standing under its columns.
  let found = tables(&[page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    parts_line(500.0, ["", "Carried forward", "", "", "350.00"]),
  ])]);
  assert_eq!(found[0].tables.len(), 1);
  assert_eq!(found[0].tables[0].rows.len(), 2);
  // As near as the next row would be, it is a row.
  let found = tables(&[page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    parts_line(552.0, ["", "Carried forward", "", "", "350.00"]),
  ])]);
  assert_eq!(found[0].tables[0].rows.len(), 3);
}

#[test]
fn words_side_by_side_are_a_table_only_from_three_lines_and_a_line_of_words_is_none() {
  let lines = |count: usize| -> Vec<(f64, Vec<(f64, &'static str)>)> {
    [
      (
        700.0,
        vec![(50.0, "Work done this visit"), (400.0, "Sheet one")],
      ),
      (686.0, vec![(50.0, "Hangar four"), (400.0, "Bay two")]),
      (672.0, vec![(50.0, "Day shift"), (400.0, "Crew B")]),
    ]
    .into_iter()
    .take(count)
    .collect()
  };
  assert_eq!(tables(&[page_of(&lines(2))])[0].tables, []);
  let three = only_table(page_of(&lines(3)));
  assert!(three.heading.is_empty(), "no row of it holds a number");
  assert_eq!(three.rows.len(), 3);
  // With a number in one of its lines it is still words side by side: a label and what it
  // labels on each line, and no heading row over a column of figures.
  let labeled = only_table(page_of(&[
    (700.0, vec![(50.0, "Sheet:"), (400.0, "B-7")]),
    (686.0, vec![(50.0, "Bay:"), (400.0, "North")]),
    (672.0, vec![(50.0, "Crew:"), (400.0, "4")]),
  ]));
  assert!(labeled.heading.is_empty());
  assert_eq!(labeled.rows.len(), 3);
  // Two lines are a table where one of them holds a number: a heading row and a row.
  let two = only_table(page_of(&[
    (700.0, vec![(50.0, "Work"), (400.0, "Hours")]),
    (686.0, vec![(50.0, "Inspect brake"), (400.0, "2.5")]),
  ]));
  assert_eq!(texts(&two.heading), ["Work", "Hours"]);
  // Prose, a line under a line.
  let prose = page_of(&[
    (
      700.0,
      vec![(50.0, "The left tire was found worn past its limit.")],
    ),
    (
      686.0,
      vec![(50.0, "It was replaced, and the wheel was balanced.")],
    ),
    (
      672.0,
      vec![(50.0, "No further work was needed on the gear.")],
    ),
  ]);
  assert_eq!(tables(&[prose])[0].tables, []);
}

#[test]
fn a_cell_that_reads_as_a_number_is_parsed_with_its_sign_its_currency_and_its_mark() {
  let column = |cells: &[&'static str]| -> Vec<TableCell> {
    let mut lines = vec![(700.0, vec![(50.0, "What"), (400.0, "Value")])];
    lines.extend(cells.iter().enumerate().map(|(at, &cell)| {
      (
        680.0 - 14.0 * at as f64,
        vec![(50.0, "Line"), (400.0, cell)],
      )
    }));
    only_table(page_of(&lines))
      .rows
      .into_iter()
      .map(|mut row| row.remove(1))
      .collect()
  };
  let read = column(&[
    "1,234.56",
    "(307.45)",
    "-12.50",
    "40.00-",
    "$7.25",
    "USD 5.00",
    "\u{20ac}9.00",
    "3",
    "N/A",
    "05/09/2031",
    "8.25%",
  ]);
  let values: Vec<Option<f64>> = read.iter().map(value).collect();
  assert_eq!(
    values,
    [
      Some(1234.56),
      Some(-307.45),
      Some(-12.5),
      Some(-40.0),
      Some(7.25),
      Some(5.0),
      Some(9.0),
      Some(3.0),
      None,
      None,
      None
    ]
  );
  let number = |at: usize| read[at].number.clone().unwrap();
  assert_eq!(number(0).decimal, DecimalMark::Point);
  assert_eq!((number(0).currency, number(0).symbol), (None, None));
  // A dollar sign is any dollar; a code, or the euro's sign, is one currency.
  assert_eq!(
    (number(4).currency, number(4).symbol.as_deref()),
    (None, Some("$"))
  );
  assert_eq!(number(5).currency.as_deref(), Some("USD"));
  assert_eq!(
    (number(6).currency.as_deref(), number(6).symbol.as_deref()),
    (Some("EUR"), Some("\u{20ac}"))
  );
  // A page whose figures put a comma before their decimals.
  let read = column(&["1.234,56", "12,00", "7,5"]);
  assert_eq!(
    read.iter().map(value).collect::<Vec<_>>(),
    [Some(1234.56), Some(12.0), Some(7.5)]
  );
  assert_eq!(read[0].number.as_ref().unwrap().decimal, DecimalMark::Comma);
}

#[test]
fn a_column_is_text_or_numbers_by_what_most_of_its_cells_hold_and_says_the_edge_they_share() {
  let line = |y: f64, cells: [(f64, &'static str); 5]| (y, cells.to_vec());
  let table = only_table(page_of(&[
    line(
      600.0,
      [
        (50.0, "Part"),
        (160.0, "Unit"),
        (240.0, "Note"),
        (ending(450.0, "Held"), "Held"),
        (500.0, "Each"),
      ],
    ),
    // Words set to the left; a unit set about a middle at 180; notes set anyhow; figures
    // set to the right, one of them not a number; and figures set to the left.
    line(
      580.0,
      [
        (50.0, "Seal"),
        (170.0, "EACH"),
        (240.0, "Urgent"),
        (ending(450.0, "12"), "12"),
        (500.0, "4.50"),
      ],
    ),
    line(
      566.0,
      [
        (50.0, "Filter element"),
        (175.0, "EA"),
        (262.0, "Hold"),
        (ending(450.0, "none"), "none"),
        (500.0, "45.50"),
      ],
    ),
    line(
      552.0,
      [
        (50.0, "Pad"),
        (165.0, "DOZEN"),
        (251.0, "Back order"),
        (ending(450.0, "1,200"), "1,200"),
        (500.0, "7.00"),
      ],
    ),
  ]));
  let columns: Vec<(ColumnKind, ColumnAlignment)> = table
    .columns
    .iter()
    .map(|column| (column.kind, column.alignment))
    .collect();
  assert_eq!(
    columns,
    [
      (ColumnKind::Text, ColumnAlignment::Left),
      (ColumnKind::Text, ColumnAlignment::Center),
      (ColumnKind::Text, ColumnAlignment::Mixed),
      (ColumnKind::Number, ColumnAlignment::Right),
      (ColumnKind::Number, ColumnAlignment::Left),
    ]
  );
}

#[test]
fn words_all_as_wide_as_each_other_are_set_to_the_left_and_figures_to_the_right() {
  let line = |y: f64, cells: [&'static str; 3]| {
    let [what, unit, count] = cells;
    (y, vec![(50.0, what), (300.0, unit), (400.0, count)])
  };
  let table = only_table(page_of(&[
    line(600.0, ["Part", "Unit", "Held"]),
    line(580.0, ["Seal", "EA", "12"]),
    line(566.0, ["Filter element", "EA", "40"]),
    line(552.0, ["Pad", "EA", "16"]),
  ]));
  let columns: Vec<(ColumnKind, ColumnAlignment)> = table
    .columns
    .iter()
    .map(|column| (column.kind, column.alignment))
    .collect();
  assert_eq!(
    columns,
    [
      (ColumnKind::Text, ColumnAlignment::Left),
      (ColumnKind::Text, ColumnAlignment::Left),
      (ColumnKind::Number, ColumnAlignment::Right),
    ]
  );
}

#[test]
fn a_heading_whose_words_stand_too_close_to_cut_is_fitted_to_the_columns_under_it() {
  // Three columns of figures close together: the rows are cut at their gaps, and the heading,
  // whose words nearly touch, is not.
  let row = |y: f64, cells: [&'static str; 4]| {
    let [work, hours, rate, amount] = cells;
    (
      y,
      vec![
        (50.0, work),
        (ending(200.0, hours), hours),
        (ending(262.0, rate), rate),
        (ending(330.0, amount), amount),
      ],
    )
  };
  let table = only_table(page_of(&[
    row(600.0, ["Work", "Quantity", "Hourly rate", "Amount"]),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert_eq!(
    texts(&table.heading),
    ["Work", "Quantity", "Hourly rate", "Amount"]
  );
  assert_eq!(table.rows.len(), 2);
  assert_eq!(value(&table.rows[1][3]), Some(292.5));
  // The two words over one column are one stretch of the line.
  assert_eq!(
    (table.heading[2].words.len(), table.heading[2].spans.len()),
    (2, 1)
  );
  // A heading row that is cut as the rows are needs no fitting, and a line over it whose
  // words stand over two of the columns does not take its place.
  let table = only_table(page_of(&[
    (614.0, vec![(170.0, "Booked"), (215.0, "Agreed")]),
    row(600.0, ["Work", "Qty", "Rate", "Amount"]),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert_eq!(texts(&table.heading), ["Work", "Qty", "Rate", "Amount"]);
  assert_eq!(table.rows.len(), 2);
  // No heading row: a word over one column alone; a line that holds a number; and a line
  // a long way over the table.
  let over_one = only_table(page_of(&[
    (600.0, vec![(50.0, "Remarks")]),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert!(over_one.heading.is_empty());
  let numbered = only_table(page_of(&[
    (
      600.0,
      vec![
        (50.0, "Work"),
        (ending(200.0, "Hours"), "Hours"),
        (215.0, "2031"),
        (240.0, "rate"),
        (ending(330.0, "Amount"), "Amount"),
      ],
    ),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert!(numbered.heading.is_empty(), "{:?}", numbered.heading);
  let far = only_table(page_of(&[
    row(700.0, ["Work", "Quantity", "Hourly rate", "Amount"]),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert!(far.heading.is_empty());
  // A line over a table whose words lie between its columns is no heading row.
  let table = only_table(page_of(&[
    (
      600.0,
      vec![(
        50.0,
        "Rates agreed for the year, each hour or part of an hour",
      )],
    ),
    row(580.0, ["Inspect brake", "2.00", "195.00", "390.00"]),
    row(566.0, ["Fit tire", "1.50", "195.00", "292.50"]),
  ]));
  assert!(table.heading.is_empty());
}

/// The rulings of a grid: a line up the page at each of `sides`, from `y0` to `y1`, and a
/// line across at each of `rules`, from the first side to the last.
fn grid(sides: &[f64], rules: &[f64], y0: f64, y1: f64) -> Vec<Ruling> {
  let across = rules
    .iter()
    .map(|&y| Ruling::across(y, sides[0], sides[sides.len() - 1]));
  let up = sides.iter().map(|&x| Ruling::up(x, y0, y1));
  crate::join_rulings(across.chain(up).collect())
}

#[test]
fn a_page_that_draws_its_columns_has_its_cells_between_the_lines_it_draws() {
  // Descriptions, and the heading over them, that run up to the quantity beside them: no
  // gap to cut any line at, and no line that shows where the two columns part.
  let description = "Seal assembly, main landing gear, left side";
  let other = "Filter element, hydraulic return, ten micron";
  let over_them = "What was fitted, and where on the airframe";
  let row = |y: f64, cells: [&'static str; 5]| {
    let [item, description, quantity, each, amount] = cells;
    (
      y,
      vec![
        (45.0, item),
        (105.0, description),
        (ending(350.0, quantity), quantity),
        (ending(445.0, each), each),
        (ending(545.0, amount), amount),
      ],
    )
  };
  let heading = ["Item", over_them, "Qty", "Unit Price", "Amount"];
  let mut page = page_of(&[
    row(600.0, heading),
    row(580.0, ["1", description, "12", "150.00", "1,800.00"]),
    row(566.0, ["2", other, "10", "45.50", "455.00"]),
  ]);
  // Cut at its gaps alone, every line has its quantity in its description.
  let by_gaps = only_table(page.clone());
  assert_eq!(by_gaps.source, TableSource::Alignment);
  assert_eq!(by_gaps.columns.len(), 4);
  assert_eq!(by_gaps.rows[0][1].text, format!("{description} 12"));

  let sides = [40.0, 100.0, 330.0, 360.0, 450.0, 550.0];
  page.rulings = grid(&sides, &[615.0, 595.0, 560.0], 560.0, 615.0);
  let table = only_table(page);
  assert_eq!(table.source, TableSource::Grid);
  assert_eq!(texts(&table.heading), heading);
  assert_eq!(
    texts(&table.rows[0]),
    ["1", description, "12", "150.00", "1,800.00"]
  );
  assert_eq!(value(&table.rows[0][2]), Some(12.0));
  assert_eq!(table.rows.len(), 2);
  // The columns are the stretches between the lines, and the table is the box they make.
  let between: Vec<(f64, f64)> = table.columns.iter().map(|c| (c.x0, c.x1)).collect();
  assert_eq!(
    between,
    [
      (40.0, 100.0),
      (100.0, 330.0),
      (330.0, 360.0),
      (360.0, 450.0),
      (450.0, 550.0)
    ]
  );
  assert_eq!(
    (table.x0, table.y0, table.x1, table.y1),
    (40.0, 560.0, 550.0, 615.0)
  );
}

#[test]
fn a_grid_that_rules_off_every_row_has_a_row_between_each_two_lines_across() {
  let sides = [40.0, 300.0, 450.0, 550.0];
  let mut page = page_of(&[
    (
      600.0,
      vec![
        (45.0, "Description"),
        (305.0, "Notes"),
        (ending(545.0, "Amount"), "Amount"),
      ],
    ),
    // Two cells of the row wrap at once, and its amount is set on its first line.
    (
      582.0,
      vec![
        (45.0, "Overhaul of actuator"),
        (305.0, "Returned to"),
        (ending(545.0, "950.00"), "950.00"),
      ],
    ),
    (570.0, vec![(45.0, "and seals"), (305.0, "stock")]),
    (
      542.0,
      vec![
        (45.0, "Filter"),
        (305.0, "New"),
        (ending(545.0, "45.50"), "45.50"),
      ],
    ),
  ]);
  page.rulings = grid(&sides, &[615.0, 595.0, 560.0, 530.0], 530.0, 615.0);
  // A short rule between the two lines of one cell marks off no row.
  page.rulings.push(Ruling::across(581.0, 45.0, 120.0));
  page.rulings = crate::join_rulings(page.rulings);
  let table = only_table(page);
  assert_eq!(table.source, TableSource::Grid);
  assert_eq!(texts(&table.heading), ["Description", "Notes", "Amount"]);
  assert_eq!(table.rows.len(), 2);
  assert_eq!(
    texts(&table.rows[0]),
    [
      "Overhaul of actuator and seals",
      "Returned to stock",
      "950.00"
    ]
  );
  assert_eq!(texts(&table.rows[1]), ["Filter", "New", "45.50"]);
}

#[test]
fn a_grid_that_rules_off_only_its_heading_has_a_row_for_each_line_under_it() {
  let sides = [40.0, 300.0, 450.0, 550.0];
  let line = |y: f64, cells: [&'static str; 3]| {
    let [description, notes, amount] = cells;
    let all = [
      (45.0, description),
      (305.0, notes),
      (ending(545.0, amount), amount),
    ];
    (
      y,
      all
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .collect::<Vec<_>>(),
    )
  };
  let mut page = page_of(&[
    line(600.0, ["Description", "Notes", "Amount"]),
    line(580.0, ["Overhaul of actuator", "Returned", "950.00"]),
    line(569.0, ["and seals", "", ""]),
    line(555.0, ["Filter", "New", "45.50"]),
    line(541.0, ["Pad", "New", "40.00"]),
  ]);
  page.rulings = grid(&sides, &[615.0, 595.0, 530.0], 530.0, 615.0);
  let table = only_table(page);
  assert_eq!(texts(&table.heading), ["Description", "Notes", "Amount"]);
  assert_eq!(
    table
      .rows
      .iter()
      .map(|row| row[0].text.as_str())
      .collect::<Vec<_>>(),
    ["Overhaul of actuator and seals", "Filter", "Pad"]
  );
}

#[test]
fn a_box_round_the_heading_row_alone_leaves_the_table_to_be_read_by_alignment() {
  let mut page = page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]);
  let sides = [40.0, 100.0, 320.0, 360.0, 460.0, 550.0];
  page.rulings = grid(&sides, &[615.0, 595.0], 595.0, 615.0);
  let table = only_table(page);
  assert_eq!(table.source, TableSource::Alignment);
  assert_eq!(texts(&table.heading), HEADING);
  assert_eq!(table.rows.len(), 2);
}

#[test]
fn a_table_as_wide_as_its_lines_across_has_a_column_outside_its_lines_up() {
  // Lines up the page between the columns only, and lines across that run on past them.
  let mut page = page_of(&[
    (
      600.0,
      vec![
        (45.0, "Work"),
        (305.0, "Hours"),
        (ending(545.0, "Amount"), "Amount"),
      ],
    ),
    (
      580.0,
      vec![
        (45.0, "Inspect brake"),
        (305.0, "2.00"),
        (ending(545.0, "190.00"), "190.00"),
      ],
    ),
    (
      566.0,
      vec![
        (45.0, "Fit tire"),
        (305.0, "1.50"),
        (ending(545.0, "142.50"), "142.50"),
      ],
    ),
    // Words beside the table, past where its lines across end.
    (580.0, vec![(570.0, "Checked")]),
  ]);
  page.rulings = crate::join_rulings(vec![
    Ruling::up(300.0, 555.0, 615.0),
    Ruling::up(450.0, 555.0, 615.0),
    Ruling::across(615.0, 40.0, 550.0),
    Ruling::across(595.0, 40.0, 550.0),
    Ruling::across(555.0, 40.0, 550.0),
  ]);
  let table = only_table(page);
  assert_eq!(table.source, TableSource::Grid);
  assert_eq!(texts(&table.heading), ["Work", "Hours", "Amount"]);
  assert_eq!(texts(&table.rows[0]), ["Inspect brake", "2.00", "190.00"]);
  assert_eq!((table.x0, table.x1), (40.0, 550.0));
}

#[test]
fn a_table_carries_on_the_nearest_before_it_with_as_many_columns_in_the_same_places() {
  let prose = |y: f64| {
    (
      y,
      vec![(
        50.0,
        "The work below was found to be needed once the wheel had been taken off",
      )],
    )
  };
  // Five cells, each in a gap between two of the table's columns.
  let elsewhere = |y: f64| {
    (
      y,
      vec![
        (85.0, "AA"),
        (200.0, "BB"),
        (250.0, "7"),
        (360.0, "8"),
        (470.0, "9"),
      ],
    )
  };
  let three = |y: f64| {
    (
      y,
      vec![(50.0, "9"), (110.0, "Hose"), (ending(345.0, "4"), "4")],
    )
  };
  let found = tables(&[page_of(&[
    parts_line(700.0, HEADING),
    parts_line(680.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    prose(662.0),
    parts_line(644.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    parts_line(630.0, ["3", "Fit tire", "1", "95.00", "95.00"]),
    prose(612.0),
    parts_line(594.0, ["4", "Tire", "1", "410.00", "410.00"]),
    parts_line(580.0, ["5", "Balance wheel", "1", "60.00", "60.00"]),
    prose(562.0),
    // Five columns, none of them under any of the table's.
    elsewhere(544.0),
    elsewhere(530.0),
    prose(512.0),
    // The table's first three columns, and no more.
    three(494.0),
    three(480.0),
  ])]);
  let links: Vec<Option<u32>> = found[0]
    .tables
    .iter()
    .map(|table| table.continues.map(|link| link.table))
    .collect();
  assert_eq!(links, [None, Some(0), Some(1), None, None]);
}

#[test]
fn a_table_whose_column_runs_under_another_s_next_column_does_not_carry_it_on() {
  // A label and what it labels on each line; and under them two lines of what was done and
  // what it came to, whose words run on under the values above.
  let found = tables(&[page_of(&[
    (700.0, vec![(90.0, "Sheet:"), (306.0, "B-7")]),
    (
      686.0,
      vec![(90.0, "Bay:"), (306.0, "North hangar, bay two")],
    ),
    (672.0, vec![(90.0, "Crew:"), (306.0, "4")]),
    (
      630.0,
      vec![
        (100.0, "Wheel taken off, inspected, and put back on"),
        (ending(411.0, "190.00"), "190.00"),
      ],
    ),
    (
      616.0,
      vec![
        (100.0, "Brake pads changed on both of the main wheels"),
        (ending(411.0, "160.00"), "160.00"),
      ],
    ),
  ])]);
  let [labels, work] = found[0].tables.as_slice() else {
    panic!("two tables: {:#?}", found[0].tables);
  };
  // Each of the lower table's columns is under the one in its place, and its first is under
  // the upper table's second as well.
  assert!(work.columns[0].x0 < labels.columns[0].x1);
  assert!(work.columns[1].x0 < labels.columns[1].x1);
  assert!(work.columns[0].x1 > labels.columns[1].x0);
  assert_eq!(work.continues, None);
}

#[test]
fn the_tables_of_a_page_come_from_the_top_down_however_each_was_found() {
  // A table read by alignment, and under it one the page draws a grid round.
  let mut page = page_of(&[
    parts_line(740.0, HEADING),
    parts_line(720.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(706.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    (
      600.0,
      vec![(45.0, "Work"), (305.0, "Hours"), (455.0, "Amount")],
    ),
    (
      580.0,
      vec![(45.0, "Inspect brake"), (305.0, "2.00"), (455.0, "190.00")],
    ),
    (
      566.0,
      vec![(45.0, "Fit tire"), (305.0, "1.50"), (455.0, "142.50")],
    ),
  ]);
  page.rulings = grid(
    &[40.0, 300.0, 450.0, 550.0],
    &[615.0, 595.0, 555.0],
    555.0,
    615.0,
  );
  let found = tables(&[page]);
  let sources: Vec<TableSource> = found[0].tables.iter().map(|t| t.source).collect();
  assert_eq!(sources, [TableSource::Alignment, TableSource::Grid]);
}

#[test]
fn a_cell_where_no_row_had_one_before_makes_a_column_in_its_place_from_the_left() {
  // No heading over the fourth column, and nothing in it until the second row.
  let table = only_table(page_of(&[
    parts_line(600.0, ["Item", "Description", "Qty", "", "Amount"]),
    parts_line(580.0, ["1", "Seal, main gear", "2", "", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
  ]));
  assert_eq!(table.columns.len(), 5);
  assert!(table.columns.windows(2).all(|pair| pair[0].x1 < pair[1].x0));
  assert_eq!(
    texts(&table.rows[0]),
    ["1", "Seal, main gear", "2", "", "300.00"]
  );
  assert_eq!(
    texts(&table.rows[1]),
    ["2", "Filter element", "1", "45.50", "45.50"]
  );
  assert_eq!(
    texts(&table.heading),
    ["Item", "Description", "Qty", "", "Amount"]
  );
}

#[test]
fn a_line_that_does_not_keep_to_the_columns_is_not_a_line_of_the_table() {
  let with = |line: (f64, Vec<(f64, &'static str)>)| {
    let found = tables(&[page_of(&[
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
      parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
      line,
    ])]);
    let table = found[0].tables[0].clone();
    (table.columns.len(), table.rows.len())
  };
  // One word that lies over two of the columns.
  assert_eq!(
    with((
      552.0,
      vec![
        (50.0, "3"),
        (110.0, "Hose"),
        (335.0, "ABCDEFGHIJKLMNOPQRSTUVWX"),
        (ending(540.0, "12.00"), "12.00"),
      ],
    )),
    (5, 2)
  );
  // Words that run on past a narrow column with no word of them over it.
  assert_eq!(
    with((
      552.0,
      vec![
        (110.0, "Hose assembly with fittings and clamps, left"),
        (348.0, "side"),
      ],
    )),
    (5, 2)
  );
  // Two cells, one of them over a column and the other over none.
  assert_eq!(
    with((552.0, vec![(110.0, "Checked"), (570.0, "ok")])),
    (5, 2)
  );
  // A line of one cell a little way under the last row, with nothing after it: a line of
  // words under a table, and no row of it.
  assert_eq!(with((541.0, vec![(110.0, "Thank you")])), (5, 2));
}

#[test]
fn a_line_under_a_row_carries_it_on_only_where_the_row_leaves_room_for_it() {
  let rows = |between: (f64, Vec<(f64, &'static str)>), first: [&'static str; 5]| {
    only_table(page_of(&[
      parts_line(600.0, HEADING),
      parts_line(580.0, first),
      between,
      parts_line(555.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
    ]))
    .rows
  };
  // A number under a cell that holds one already is a row of its own.
  let found = rows(
    (569.0, vec![(ending(540.0, "25.00"), "25.00")]),
    ["1", "Seal, main gear", "2", "150.00", "300.00"],
  );
  assert_eq!(found.len(), 3);
  assert_eq!(
    texts(&found[0]),
    ["1", "Seal, main gear", "2", "150.00", "300.00"]
  );
  assert_eq!(texts(&found[1]), ["", "", "", "", "25.00"]);
  // Words under a cell the row leaves empty are a row of their own.
  let found = rows(
    (569.0, vec![(110.0, "Seal")]),
    ["1", "", "2", "150.00", "300.00"],
  );
  assert_eq!(found.len(), 3);
  assert_eq!(
    (found[0][1].text.as_str(), found[1][1].text.as_str()),
    ("", "Seal")
  );
  // Words under a number are a row of their own.
  let found = rows(
    (569.0, vec![(ending(345.0, "EA"), "EA")]),
    ["1", "Seal, main gear", "2", "150.00", "300.00"],
  );
  assert_eq!(found.len(), 3);
  assert_eq!(
    (found[0][2].text.as_str(), found[1][2].text.as_str()),
    ("2", "EA")
  );
}

#[test]
fn two_grids_down_a_page_are_two_tables_and_a_box_is_none() {
  let hours = |y: f64| -> Vec<(f64, Vec<(f64, &'static str)>)> {
    vec![
      (y, vec![(45.0, "Work"), (305.0, "Hours"), (455.0, "Amount")]),
      (
        y - 20.0,
        vec![(45.0, "Inspect brake"), (305.0, "2.00"), (455.0, "190.00")],
      ),
      (
        y - 34.0,
        vec![(45.0, "Fit tire"), (305.0, "1.50"), (455.0, "142.50")],
      ),
    ]
  };
  let mut page = page_of(&[hours(600.0), hours(400.0)].concat());
  let sides = [40.0, 300.0, 450.0, 550.0];
  let mut rulings = grid(&sides, &[615.0, 595.0, 555.0], 555.0, 615.0);
  rulings.extend(grid(&sides, &[415.0, 395.0, 355.0], 355.0, 415.0));
  page.rulings = crate::join_rulings(rulings);
  let found = tables(&[page]);
  let shape: Vec<(TableSource, usize)> = found[0]
    .tables
    .iter()
    .map(|table| (table.source, table.rows.len()))
    .collect();
  assert_eq!(shape, [(TableSource::Grid, 2), (TableSource::Grid, 2)]);

  // One row in a box, with a line up the page between its two cells: no table.
  let mut boxed = page_of(&[(
    600.0,
    vec![(45.0, "Total"), (ending(545.0, "630.50"), "630.50")],
  )]);
  boxed.rulings = grid(&[40.0, 300.0, 550.0], &[615.0, 595.0], 595.0, 615.0);
  assert_eq!(tables(&[boxed])[0].tables, []);

  // A line up the page with nothing across it frames nothing, and the table beside it is
  // read by alignment.
  let mut lone = page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]);
  lone.rulings = vec![Ruling::up(30.0, 500.0, 700.0)];
  assert_eq!(only_table(lone).source, TableSource::Alignment);
  // Nor does it with a word set right across it.
  let mut crossed = page_of(&[
    (614.0, vec![(20.0, "Note")]),
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]);
  crossed.rulings = vec![Ruling::up(30.0, 500.0, 700.0)];
  assert_eq!(only_table(crossed).source, TableSource::Alignment);
}

#[test]
fn the_lines_of_a_page_are_read_from_the_top_down_whatever_order_they_are_given_in() {
  let page = page_of(&[
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Inspect brake", "2", "95.00", "190.00"]),
    parts_line(566.0, ["2", "Brake pad", "4", "40.00", "160.00"]),
  ]);
  // The same page with its lines listed from the foot up.
  let mut upended = page.clone();
  upended.lines.reverse();
  let last = upended.lines.len() as u32 - 1;
  for word in &mut upended.words {
    word.line = last - word.line;
  }
  let (read, upended) = (only_table(page), only_table(upended));
  assert_eq!(texts(&upended.heading), HEADING);
  assert_eq!(
    upended
      .rows
      .iter()
      .map(|row| texts(row))
      .collect::<Vec<_>>(),
    read.rows.iter().map(|row| texts(row)).collect::<Vec<_>>()
  );
}
