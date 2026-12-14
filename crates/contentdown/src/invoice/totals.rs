//! Totals: the subtotal, tax, freight, total and amount-due candidates reconciled into one
//! story. The combination where `subTotal + tax + freight ≈ invoiceTotal` wins and lifts every
//! participant; without one, the lowest `Total` on the page is the invoice total. Noughts that
//! add up to nought are no such combination, and a total of nought gives way to any that is
//! not: a blank totals block says nothing about the amount printed beside it. Amounts are
//! reported absolute; a negative total is flagged for the credit decision.
//!
//! A subtotal with no tax and no freight to add "comes to" any total that merely equals it (one
//! line's amount under a column headed `Total`, say), which is two amounts being equal and
//! not a sum. It does not set aside a larger total, or an amount due, on its own page that is
//! as well labeled and in the same currency. The total of a part of an invoice (`Total
//! Parts`, `Total For This Discrepancy`) is never a candidate here: the vocabulary knows
//! those as labels of something this reader does not extract. A subtotal of nought takes no
//! part in a sum either. And where no sum is found, totals of parts that together come to an
//! amount due on their page leave the amount due the invoice's total.

use super::amounts::Amount;
use super::lexicon::Field;
use crate::invoice::types::{FieldSpan, MoneyField};

#[derive(Debug, Clone)]
pub(crate) struct TotalCandidate {
  pub field: Field,
  pub amount: Amount,
  pub text: String,
  pub span: FieldSpan,
  /// The anchor score before any reconciliation bonus.
  pub base: f64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Totals {
  pub sub_total: Option<MoneyField>,
  pub total_tax: Option<MoneyField>,
  pub shipping_cost: Option<MoneyField>,
  pub invoice_total: Option<MoneyField>,
  pub amount_due: Option<MoneyField>,
  pub reconciled: bool,
  /// The invoice total or amount due was printed negative.
  pub negative: bool,
}

const BONUS: f64 = 0.2;
const CAP: f64 = 0.99;

fn close(sum: f64, target: f64) -> bool {
  (sum - target).abs() <= 0.01f64.max(0.01 * target.abs())
}

fn money(c: &TotalCandidate, currency: Option<&str>, bonus: f64) -> MoneyField {
  MoneyField {
    value: c.amount.value,
    text: c.text.clone(),
    confidence: (c.base + bonus).min(CAP),
    span: Some(c.span.clone()),
    currency_code: c
      .amount
      .code
      .clone()
      .or_else(|| currency.map(str::to_string)),
    currency_symbol: c.amount.symbol.clone(),
  }
}

fn union(spans: &[&FieldSpan]) -> Option<FieldSpan> {
  let first = *spans.first()?;
  Some(spans.iter().fold(first.clone(), |a, b| FieldSpan {
    page: a.page,
    x0: a.x0.min(b.x0),
    y0: a.y0.min(b.y0),
    x1: a.x1.max(b.x1),
    y1: a.y1.max(b.y1),
  }))
}

fn tax_field(taxes: &[&TotalCandidate], currency: Option<&str>, bonus: f64) -> Option<MoneyField> {
  match taxes {
    [] => None,
    [one] => Some(money(one, currency, bonus)),
    many => Some(MoneyField {
      value: many.iter().map(|t| t.amount.value).sum(),
      text: many
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" + "),
      confidence: (many.iter().map(|t| t.base).sum::<f64>() / many.len() as f64 + bonus).min(CAP),
      span: union(&many.iter().map(|t| &t.span).collect::<Vec<_>>()),
      currency_code: many[0]
        .amount
        .code
        .clone()
        .or_else(|| currency.map(str::to_string)),
      currency_symbol: many[0].amount.symbol.clone(),
    }),
  }
}

fn is_nought(c: &TotalCandidate) -> bool {
  c.amount.value == 0.0
}

fn best_by_base<'a>(items: &[&'a TotalCandidate]) -> Option<&'a TotalCandidate> {
  items
    .iter()
    .copied()
    .max_by(|a, b| a.base.total_cmp(&b.base))
}

/// A subtotal and what was added to it that come to a total: how good a sum it is, and its
/// parts.
struct Sum<'a> {
  quality: f64,
  sub: &'a TotalCandidate,
  total: &'a TotalCandidate,
  taxes: Vec<&'a TotalCandidate>,
  freight: Option<&'a TotalCandidate>,
  /// The total is an amount-due line.
  is_due: bool,
}

/// What the pages the candidates stand on are to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pages {
  /// The pages of one document, in their order.
  Document,
  /// The sheets of a workbook. Each may be a document of its own, and a larger total on
  /// another sheet says nothing of this one's.
  Sheets,
}

/// [`resolve_among`] the pages of one document.
#[cfg(test)]
pub(crate) fn resolve(items: &[TotalCandidate], currency: Option<&str>) -> Totals {
  resolve_among(items, currency, Pages::Document)
}

/// Reconcile the candidates. `currency` is the document's code for amounts whose token carries
/// none.
pub(crate) fn resolve_among(
  items: &[TotalCandidate],
  currency: Option<&str>,
  pages: Pages,
) -> Totals {
  // One amount reached from two labels (`TPS / GST`) is one candidate: keep the best-scored.
  let mut unique: Vec<&TotalCandidate> = Vec::new();
  for c in items {
    match unique
      .iter_mut()
      .find(|u| u.field == c.field && u.span == c.span && u.amount.value == c.amount.value)
    {
      Some(u) => {
        if c.base > u.base {
          *u = c;
        }
      }
      None => unique.push(c),
    }
  }
  let of = |f: Field| -> Vec<&TotalCandidate> {
    unique.iter().copied().filter(|c| c.field == f).collect()
  };
  let subs = of(Field::SubTotal);
  let taxes = of(Field::Tax);
  let ships = of(Field::Shipping);
  let totals = of(Field::Total);
  let dues = of(Field::AmountDue);

  let mut tax_sets: Vec<Vec<&TotalCandidate>> = vec![Vec::new()];
  for t in &taxes {
    tax_sets.push(vec![*t]);
  }
  if taxes.len() > 1 {
    tax_sets.push(taxes.clone());
  }

  // With no freight, or with any one freight line.
  let ship_options: Vec<Option<&TotalCandidate>> = std::iter::once(None)
    .chain(ships.iter().copied().map(Some))
    .collect();

  let mut best: Option<Sum<'_>> = None;
  // A subtotal of nought adds up to nothing: what is added to it is the whole of the sum,
  // and comes to any total that merely equals it (the freight, and a line that is the
  // freight's under a column headed `Total`).
  for sub in subs.iter().filter(|sub| !is_nought(sub)) {
    let total_candidates = totals
      .iter()
      .map(|t| (*t, false))
      .chain(dues.iter().map(|d| (*d, true)));
    for (total, is_due) in total_candidates {
      // `0 + 0 = 0` holds on every blank totals block; it reconciles nothing.
      if is_nought(total) {
        continue;
      }
      for set in &tax_sets {
        for ship in &ship_options {
          let tax_sum: f64 = set.iter().map(|t| t.amount.value).sum();
          let added = tax_sum + ship.map_or(0.0, |s| s.amount.value);
          let sum = sub.amount.value + added;
          if !close(sum, total.amount.value) {
            continue;
          }
          // Nothing added: the subtotal and this total are the same amount, which is no sum.
          // It gives way to a larger total, or amount due, on the subtotal's page that is as
          // well labeled and is not in another currency (the same total stated again in a
          // second currency is a larger number, not more owed). An amount that names no
          // currency is in the page's.
          let code_of = |c: &TotalCandidate| c.amount.code.clone().or(currency.map(str::to_string));
          let another_currency = |rival: &TotalCandidate| matches!((code_of(rival), code_of(total)), (Some(a), Some(b)) if a != b);
          let rivaled = added == 0.0
            && totals.iter().chain(&dues).any(|rival| {
              rival.span.page == sub.span.page
                && rival.amount.value > total.amount.value
                && !close(rival.amount.value, total.amount.value)
                && rival.base >= total.base
                && !another_currency(rival)
            });
          if rivaled {
            continue;
          }
          // A match to the cent outranks one merely within a percent; then label quality.
          let exact = if (sum - total.amount.value).abs() <= 0.01 {
            10.0
          } else {
            0.0
          };
          let quality = exact
            + sub.base
            + total.base
            + set.iter().map(|t| t.base).sum::<f64>()
            + 0.1 * set.len() as f64
            + ship.map_or(0.0, |s| s.base + 0.1)
            - if is_due { 0.05 } else { 0.0 };
          if best.as_ref().is_none_or(|b| quality > b.quality) {
            best = Some(Sum {
              quality,
              sub,
              total,
              taxes: set.clone(),
              freight: *ship,
              is_due,
            });
          }
        }
      }
    }
  }

  if let Some(Sum {
    sub,
    total,
    taxes: set,
    freight: ship,
    is_due,
    ..
  }) = best
  {
    let invoice_total = money(total, currency, BONUS);
    let amount_due = if is_due {
      Some(invoice_total.clone())
    } else {
      dues
        .iter()
        .copied()
        .find(|d| close(d.amount.value, total.amount.value))
        .map(|d| money(d, currency, BONUS))
        .or_else(|| best_by_base(&dues).map(|d| money(d, currency, 0.0)))
    };
    // Only the invoice total (or the due line standing in for it) decides a credit.
    let negative = total.amount.negative;
    return Totals {
      sub_total: Some(money(sub, currency, BONUS)),
      total_tax: tax_field(&set, currency, BONUS),
      // The freight that took part in the sum; failing that, the best labeled the page has.
      shipping_cost: ship
        .map(|s| money(s, currency, BONUS))
        .or_else(|| best_by_base(&ships).map(|s| money(s, currency, 0.0))),
      invoice_total: Some(invoice_total),
      amount_due,
      reconciled: true,
      negative,
    };
  }

  // No reconciliation: a Total that is not nought outranks one that is; then one on a page that
  // also carries a totals block (a subtotal, tax or amount-due line) outranks one on a page
  // without; then the last such page, the lowest line on it, the largest amount among ties. An
  // amount-due line alone is the total, one that is not nought before one that is.
  let block_pages: Vec<u32> = subs
    .iter()
    .chain(&taxes)
    .chain(&dues)
    .map(|c| c.span.page)
    .collect();
  // The totals of the parts of an invoice (its labor, its parts, its charges) that together
  // come to an amount due on their page leave that amount the invoice's total: two totals at
  // the least, every one on the page, and the sum to the cent.
  let whole = dues.iter().copied().find(|due| {
    let parts: Vec<&TotalCandidate> = totals
      .iter()
      .copied()
      .filter(|part| part.span.page == due.span.page)
      .collect();
    let sum: f64 = parts.iter().map(|part| part.amount.value).sum();
    parts.len() >= 2 && (sum - due.amount.value).abs() <= 0.005
  });
  let invoice_total = whole.or_else(|| {
    let in_block = |c: &TotalCandidate| block_pages.contains(&c.span.page);
    let standing = |c: &TotalCandidate| (is_nought(c), !in_block(c));
    let best = totals.iter().map(|c| standing(c)).min()?;
    // Each page's own total: the lowest line on it, the largest amount among ties.
    let mut of_pages: Vec<&TotalCandidate> = Vec::new();
    for c in totals.iter().copied().filter(|c| standing(c) == best) {
      match of_pages
        .iter_mut()
        .find(|held| held.span.page == c.span.page)
      {
        Some(held) => {
          let lower = c
            .span
            .y0
            .total_cmp(&held.span.y0)
            .then(held.amount.value.total_cmp(&c.amount.value));
          if lower == std::cmp::Ordering::Less {
            *held = c;
          }
        }
        None => of_pages.push(c),
      }
    }
    // Of the pages' totals, the largest: a smaller one on another page is a part's. Among
    // equals, and among the sheets of a workbook, the last one's.
    of_pages.into_iter().max_by(|a, b| {
      let by_amount = match pages {
        Pages::Document => a.amount.value.total_cmp(&b.amount.value),
        Pages::Sheets => std::cmp::Ordering::Equal,
      };
      by_amount.then(a.span.page.cmp(&b.span.page))
    })
  });
  let invoice_total = invoice_total.or_else(|| {
    let owed: Vec<&TotalCandidate> = dues.iter().copied().filter(|d| !is_nought(d)).collect();
    best_by_base(&owed).or_else(|| best_by_base(&dues))
  });
  let amount_due = best_by_base(&dues);
  Totals {
    sub_total: best_by_base(&subs).map(|c| money(c, currency, 0.0)),
    total_tax: best_by_base(&taxes).map(|c| money(c, currency, 0.0)),
    shipping_cost: best_by_base(&ships).map(|c| money(c, currency, 0.0)),
    invoice_total: invoice_total.map(|c| money(c, currency, 0.0)),
    amount_due: amount_due.map(|c| money(c, currency, 0.0)),
    reconciled: false,
    negative: invoice_total.is_some_and(|c| c.amount.negative),
  }
}

#[cfg(test)]
mod tests;
