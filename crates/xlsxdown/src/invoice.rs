//! A workbook read as an invoice.
//!
//! Each visible sheet is laid out as a page, and `contentdown`'s invoice reader reads the
//! pages by their labels, as it reads a PDF's. A workbook also has what a page does not: its
//! formulas. So the total is then taken from them (see `audit`), and the lines it adds up
//! become the invoice's items. The labels say what a sheet's maker called things; the
//! formulas say what is added to what.
//!
//! The two are set against each other. Where the labels gave the same amount, the two
//! agree. Where they gave another, the formulas have it, with two exceptions that leave the
//! labels' reading as it was: a formula total of nought, and one shown as a plain number
//! (hours added up, a count) against a labeled amount shown as money. The labels are never
//! asked which formula is the total: that was tried, and measured, and was wrong far more
//! often than right.
//!
//! A workbook has its cells, too. The invoice's number and its date are taken from the
//! cell beside their label where there is one (see `header`), over what the page reader
//! made of the same sheet as words; and a date worked out from today's date is given for
//! what it is, the day the file was last saved.

use std::collections::HashMap;

use contentdown::PageLayout;
use contentdown::invoice::{
  DateField, FieldSpan, InvoiceDocumentType, InvoiceItem, InvoiceOptions, InvoiceResult,
  MoneyField, NumberField, StringField, document_confidence, read_pages_by_labels,
};

use crate::address::{cell_ref, parse_cell_ref};
use crate::audit::{Audit, AuditLine, CellAt, reads_as_money};
use crate::header::{Header, Pair, header, today_in};
use crate::workbook::{Cell, CellValue, Workbook};

/// How sure a total taken from the formulas is: as sure as a field gets when the labels on
/// the page read the same amount, less when only its lines come to it, and least when they
/// do not, or it has none.
const AGREED: f64 = 0.99;
const ADDS_UP: f64 = 0.9;
const ALONE: f64 = 0.75;
/// How sure a line of a total is, when the lines come to the total and when they do not.
const LINE: f64 = 0.9;
const LINE_ADRIFT: f64 = 0.6;
/// How sure a number or a date held by the cell beside its label is, where the page reader
/// made something else of the sheet, or nothing. Where it read the same, the field is
/// `AGREED`.
const BESIDE: f64 = 0.95;
/// How sure an invoice date is that its cell works out from today's date: what was read is
/// the day the file was last saved, which need not be the invoice's. It is still given, just
/// over the floor a field is withheld under, with a warning.
const SAVED_ON: f64 = 0.35;

/// A number as a spreadsheet shows it in full: to fifteen figures, which leaves out the
/// noise that adding in binary puts past them (a tenth and a fifth come to
/// 0.30000000000000004).
fn in_full(value: f64) -> f64 {
  format!("{value:.14e}").parse().unwrap_or(value)
}

/// Whether two amounts are the same to the cent.
fn same(a: f64, b: f64) -> bool {
  (a - b).abs() <= 0.005 + 1e-9
}

/// An amount as its cell shows it, where the cell shows cents or finer: the number the text
/// spells, when that is the amount rounded to the places shown (1,250.38 for a cell that
/// holds 1250.3756). None where the cell shows fewer than two places, and where what it shows
/// is not the amount rounded (a percentage, a number scaled to thousands).
fn as_shown(value: f64, text: &str) -> Option<f64> {
  let last = text.rfind(|c: char| c.is_ascii_digit())?;
  let number = &text[..=last];
  let (whole, places) = number.rsplit_once(['.', ','])?;
  if places.len() < 2 || !places.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  // A comma before three digits groups thousands; before two it stands for the point.
  if number[whole.len()..].starts_with(',') && places.len() != 2 {
    return None;
  }
  let digits: String = whole
    .chars()
    .filter(char::is_ascii_digit)
    .chain(places.chars())
    .collect();
  let scale = 10f64.powi(i32::try_from(places.len()).ok()?);
  let shown = digits.parse::<f64>().ok()? / scale;
  ((shown - value.abs()).abs() <= 0.5 / scale + 1e-9).then(|| shown.copysign(value))
}

/// Where the cells of the visible sheets were laid out: for each sheet, by its place among
/// the workbook's, its page and the box round each cell's words.
struct Places {
  pages: HashMap<usize, (u32, HashMap<String, [f64; 4]>)>,
}

impl Places {
  /// `cells` names, for each page, the cell each of its words was laid out from.
  fn of(workbook: &Workbook, pages: &[PageLayout], cells: &[Vec<String>]) -> Places {
    // The pages are the visible sheets, in the workbook's order.
    let visible = workbook
      .sheets
      .iter()
      .enumerate()
      .filter(|(_, sheet)| !sheet.hidden)
      .map(|(index, _)| index);
    let pages = visible
      .zip(pages.iter().zip(cells))
      .map(|(index, (page, cells))| {
        let mut boxes: HashMap<String, [f64; 4]> = HashMap::new();
        for (word, cell) in page.words.iter().zip(cells) {
          let around = [word.x0, word.y0, word.x1, word.y1];
          boxes
            .entry(cell.clone())
            .and_modify(|held| *held = union(*held, around))
            .or_insert(around);
        }
        (index, (page.page, boxes))
      })
      .collect();
    Places { pages }
  }

  /// The box round the words of the given cells of one sheet. None when the sheet is not
  /// shown, or none of the cells put a word on its page.
  fn span(&self, sheet: usize, cells: impl IntoIterator<Item = CellAt>) -> Option<FieldSpan> {
    let (page, boxes) = self.pages.get(&sheet)?;
    let [x0, y0, x1, y1] = cells
      .into_iter()
      .filter(|cell| cell.sheet == sheet)
      .filter_map(|cell| boxes.get(&cell_ref(cell.row, cell.col)).copied())
      .reduce(union)?;
    Some(FieldSpan {
      page: *page,
      x0,
      y0,
      x1,
      y1,
    })
  }

  /// The cell whose words a span lies among: the one whose box holds the span's middle, and
  /// the smallest of them where the words of two cells run over each other.
  fn cell_under(&self, span: &FieldSpan) -> Option<CellAt> {
    let (&sheet, (_, boxes)) = self
      .pages
      .iter()
      .find(|(_, (page, _))| *page == span.page)?;
    let (x, y) = ((span.x0 + span.x1) / 2.0, (span.y0 + span.y1) / 2.0);
    let area = |held: &[f64; 4]| (held[2] - held[0]) * (held[3] - held[1]);
    let (reference, _) = boxes
      .iter()
      .filter(|(_, held)| held[0] <= x && x <= held[2] && held[1] <= y && y <= held[3])
      .min_by(|a, b| area(a.1).total_cmp(&area(b.1)).then_with(|| a.0.cmp(b.0)))?;
    let (row, col) = parse_cell_ref(reference)?;
    Some(CellAt { sheet, row, col })
  }
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
  [
    a[0].min(b[0]),
    a[1].min(b[1]),
    a[2].max(b[2]),
    a[3].max(b[3]),
  ]
}

/// What turns the cells of an audit into the fields of an invoice.
struct Fields<'a> {
  workbook: &'a Workbook,
  places: &'a Places,
  /// The currency the page's reading settled on, for amounts whose cells name none.
  currency: Option<String>,
}

impl<'a> Fields<'a> {
  fn cell(&self, at: CellAt) -> Option<&'a Cell> {
    self
      .workbook
      .sheets
      .get(at.sheet)?
      .cells
      .get(&(at.row, at.col))
  }

  /// A cell as it is named in a warning: `Invoice!D7`.
  fn named(&self, at: CellAt) -> String {
    let sheet = self
      .workbook
      .sheets
      .get(at.sheet)
      .map_or("", |sheet| sheet.name.as_str());
    format!("{sheet}!{}", cell_ref(at.row, at.col))
  }

  fn money(&self, at: CellAt, value: f64, confidence: f64) -> Option<MoneyField> {
    let cell = self.cell(at)?;
    Some(MoneyField {
      value: as_shown(value, &cell.text).unwrap_or_else(|| in_full(value)),
      text: cell.text.clone(),
      confidence,
      span: self.places.span(at.sheet, [at]),
      currency_code: self.currency.clone(),
      currency_symbol: cell.currency_symbol.clone(),
    })
  }

  fn number(&self, at: CellAt, confidence: f64) -> Option<NumberField> {
    let cell = self.cell(at)?;
    let CellValue::Number(value) = cell.value else {
      return None;
    };
    Some(NumberField {
      value: in_full(value),
      text: cell.text.clone(),
      confidence,
      span: self.places.span(at.sheet, [at]),
    })
  }

  /// A line as an item. `turned` is -1 for the lines of a total below nought, which is
  /// reported as an amount, so that the items still come to it.
  fn item(&self, line: &AuditLine, turned: f64, confidence: f64) -> InvoiceItem {
    let price = |at: CellAt| {
      let CellValue::Number(value) = self.cell(at)?.value else {
        return None;
      };
      self.money(at, value, confidence)
    };
    // The item is its row: the words that describe it there, how many, the price of each,
    // and the amount. A heading far above it is not part of it.
    let row = line
      .described_by
      .iter()
      .copied()
      .filter(|cell| cell.row == line.at.row)
      .chain(line.quantity)
      .chain(line.unit_price)
      .chain([line.at]);
    InvoiceItem {
      description: line.description.as_ref().map(|text| StringField {
        value: text.clone(),
        text: text.clone(),
        confidence,
        span: self
          .places
          .span(line.at.sheet, line.described_by.iter().copied()),
      }),
      quantity: line.quantity.and_then(|at| self.number(at, confidence)),
      unit_price: line.unit_price.and_then(price),
      amount: self.money(line.at, turned * line.amount, confidence),
      span: self.places.span(line.at.sheet, row),
      ..InvoiceItem::default()
    }
  }
}

/// What the cell beside a label gives its field, set against what the page gave.
struct Beside {
  value: String,
  text: String,
  confidence: f64,
  span: Option<FieldSpan>,
  /// The warning that says both, where the page read something else.
  set_aside: Option<String>,
}

/// A reading as a warning says it: the text it was read from, and what was made of the text
/// where that is something else (a day, from a date as its cell shows it).
fn as_read(text: &str, value: &str) -> String {
  if text == value {
    text.to_string()
  } else {
    format!("{text} ({value})")
  }
}

impl Fields<'_> {
  /// `by_page` is the value and the text of the page's reading of the same field.
  fn beside(&self, pair: &Pair, by_page: Option<(&str, &str)>) -> Option<Beside> {
    let cell = self.cell(pair.value)?;
    let agreed = by_page.is_some_and(|(value, _)| value == pair.read);
    let set_aside = by_page.filter(|_| !agreed).map(|(value, text)| {
      format!(
        "the cell beside `{}` ({}) holds {}; the reading of the page gave {}, which was set aside",
        self.cell(pair.label).map_or("", |label| label.text.trim()),
        self.named(pair.value),
        as_read(cell.text.trim(), &pair.read),
        as_read(text, value)
      )
    });
    Some(Beside {
      value: pair.read.clone(),
      text: cell.text.trim().to_string(),
      confidence: if agreed { AGREED } else { BESIDE },
      span: self.places.span(pair.value.sheet, [pair.value]),
      set_aside,
    })
  }
}

/// Write what the cells beside their labels hold into what the page gave: the invoice's
/// number and its date. Then ask the cell the date came from, whichever reading it is, how
/// it is worked out. `reconciled` is what the page's reading says of its amounts.
fn headed(
  workbook: &Workbook,
  places: &Places,
  header: &Header,
  reconciled: bool,
  result: &mut InvoiceResult,
) {
  let fields = Fields {
    workbook,
    places,
    currency: None,
  };
  let mut changed = false;
  if let Some(pair) = &header.invoice_id {
    let by_page = result.fields.invoice_id.as_ref();
    if let Some(read) = fields.beside(pair, by_page.map(|f| (f.value.as_str(), f.text.as_str()))) {
      result.warnings.extend(read.set_aside);
      result.fields.invoice_id = Some(StringField {
        value: read.value,
        text: read.text,
        confidence: read.confidence,
        span: read.span,
      });
      changed = true;
    }
  }
  let mut dated_by = None;
  if let Some(pair) = &header.invoice_date {
    let by_page = result.fields.invoice_date.as_ref();
    if let Some(read) = fields.beside(pair, by_page.map(|f| (f.value.as_str(), f.text.as_str()))) {
      result.warnings.extend(read.set_aside);
      result.fields.invoice_date = Some(DateField {
        value: read.value,
        text: read.text,
        confidence: read.confidence,
        span: read.span,
      });
      dated_by = Some(pair.value);
      changed = true;
    }
  }
  if let Some(date) = result.fields.invoice_date.as_mut() {
    let at = dated_by.or_else(|| date.span.as_ref().and_then(|span| places.cell_under(span)));
    let today = at
      .and_then(|at| Some((at, fields.cell(at)?.formula.as_deref()?)))
      .and_then(|(at, formula)| Some((at, today_in(formula)?)));
    if let Some((at, today)) = today {
      date.confidence = SAVED_ON;
      result.warnings.push(format!(
        "the invoice date ({}) is worked out from today's date (`{}`), so the date read is the one the file was last saved with",
        fields.named(at),
        today.name()
      ));
      changed = true;
    }
  }
  if changed {
    if result.document_type == InvoiceDocumentType::Unknown {
      result.document_type = InvoiceDocumentType::Invoice;
    }
    result.confidence = document_confidence(&result.fields, reconciled);
  }
}

/// Write what the formulas say into what the labels gave. A total of nought says nothing (a
/// form not filled in yet, or charges and credits that cancel), so it changes nothing; and
/// nought is anything under half a cent, which is what adding in binary leaves of it.
fn audited(workbook: &Workbook, places: &Places, audit: &Audit, result: &mut InvoiceResult) {
  if same(audit.value, 0.0) {
    return;
  }
  let fields = Fields {
    workbook,
    places,
    currency: result.fields.currency_code.clone(),
  };
  let amount = audit.value.abs();
  let by_labels = result.fields.invoice_total.as_ref();
  let agreed = by_labels.is_some_and(|read| same(read.value, amount));
  let confidence = match (agreed, audit.adds_up) {
    (true, _) => AGREED,
    (false, true) => ADDS_UP,
    (false, false) => ALONE,
  };
  // A total the formulas show as a plain number (hours added up, a count) does not set aside
  // an amount the page labels as the total and shows as money.
  if let Some(read) = by_labels
    && !agreed
    && !audit.shown_as_money
    && (read.currency_symbol.is_some() || reads_as_money(&read.text))
  {
    result.warnings.push(format!(
      "the formulas add up to a total ({}) that is not shown as money, so the amount the labels gave, {}, was kept",
      fields.named(audit.total),
      read.text
    ));
    return;
  }
  let Some(total) = fields.money(audit.total, amount, confidence) else {
    return;
  };
  if let Some(read) = by_labels.filter(|_| !agreed) {
    result.warnings.push(format!(
      "the formulas add up to {} ({}); the labels on the page gave {}, which was set aside",
      total.text,
      fields.named(audit.total),
      read.text
    ));
  }
  if audit.value < 0.0 {
    let signal = format!("negative total: {}", total.text);
    if !result.credit_signals.contains(&signal) {
      result.credit_signals.push(signal);
    }
    result.document_type = InvoiceDocumentType::CreditNote;
  } else if result.document_type == InvoiceDocumentType::Unknown {
    result.document_type = InvoiceDocumentType::Invoice;
  }
  result.fields.invoice_total = Some(total);

  if audit.lines.is_empty() {
    result.warnings.push(format!(
      "the total ({}) is worked out by more than adding cells up, so no lines were read from it",
      fields.named(audit.total)
    ));
  } else if result.fields.items.is_empty() {
    let turned = audit.value.signum();
    let line_confidence = if audit.adds_up { LINE } else { LINE_ADRIFT };
    result.fields.items = audit
      .lines
      .iter()
      .map(|line| fields.item(line, turned, line_confidence))
      .collect();
    if !audit.adds_up {
      let sum: f64 = audit.lines.iter().map(|line| turned * line.amount).sum();
      result.warnings.push(format!(
        "the lines the total adds up come to {sum:.2}, not {amount:.2}"
      ));
    }
  }
  result.confidence = document_confidence(&result.fields, audit.adds_up);
}

impl Workbook {
  /// Invoice fields read from the workbook's visible sheets, each laid out as a page, with
  /// the total and the items taken from the workbook's formulas where they give a total (see
  /// [`Workbook::audit`]): the total is the formula that nothing reads which is shown as
  /// money and reaches the most cells, and the items are the lines it adds up. An amount is given as its cell
  /// shows it, where the cell shows cents. Where the labels on the page gave another total,
  /// a warning says both; where the lines do not come to the total, a warning says what they
  /// come to. Where neither the formulas nor the labels give a total, the page reader's last
  /// resort is taken, at its low confidence and with its warning.
  ///
  /// The invoice's number and its date are the cell beside their label, on the sheet the
  /// page reader took them from, where a label has such a cell: the whole of the cell for
  /// the number, and for the date a date cell's own day, whichever way round its text shows
  /// it. Where the page reader made something else of the sheet, a warning says both. A date
  /// whose cell is worked out with `TODAY()` or `NOW()` is the day the file was last saved:
  /// it is given at a low confidence, with a warning that names the cell.
  pub fn invoice(&self, options: Option<&InvoiceOptions>) -> InvoiceResult {
    let (pages, cells): (Vec<PageLayout>, Vec<Vec<String>>) = self
      .layout(None, false, false)
      .into_iter()
      .map(|layout| (layout.page, layout.cells))
      .unzip();
    // The labels first, then the cells and the formulas over them; the page reader's guess
    // at a total is taken only when neither the labels nor the formulas gave one.
    // A workbook's line items are the cells its total adds up, never rows read off the page.
    let mut read = read_pages_by_labels(&pages, options);
    let places = Places::of(self, &pages, &cells);
    // The pages are the visible sheets, in the workbook's order.
    let read_from = read.header_page.and_then(|page| {
      self
        .sheets
        .iter()
        .enumerate()
        .filter(|(_, sheet)| !sheet.hidden)
        .nth(page)
    });
    if let Some((index, sheet)) = read_from {
      headed(
        self,
        &places,
        &header(sheet, index),
        read.reconciled,
        &mut read.result,
      );
    }
    if let Some(audit) = self.audit() {
      audited(self, &places, &audit, &mut read.result);
    }
    read.settled()
  }
}

#[cfg(test)]
mod tests;
