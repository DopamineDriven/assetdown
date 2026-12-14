//! Invoice extraction orchestration: track 1 reads embedded e-invoice XML; track 2, the
//! layout track in `layout.rs` and the modules beside it, reads the pages when there is none.

pub(crate) mod amounts;
pub(crate) mod anchors;
pub(crate) mod dates;
pub(crate) mod einvoice;
pub(crate) mod figures;
pub(crate) mod identifiers;
pub(crate) mod items;
pub(crate) mod layout;
pub(crate) mod lexicon;
mod paired;
pub(crate) mod parties;
pub(crate) mod priors;
pub(crate) mod segments;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod totals;
mod types;

pub use layout::{
  LastResort, PagesRead, document_confidence, extract_from_pages, read_pages, read_pages_by_labels,
};
pub use paired::{HeaderField, HeaderLabel, header_label, identifier_in_full, opens_with_label};
pub use types::{
  AddressField, AircraftReference, CurrencySource, DateField, DateOrder, EInvoiceStandard,
  EmbeddedFile, EmbeddedInvoiceXml, FieldSpan, InvoiceDocumentType, InvoiceFields, InvoiceItem,
  InvoiceOptions, InvoiceResult, InvoiceSource, MoneyField, NumberField, PaymentDetail,
  StringField, TaxDetail,
};

use crate::layout::PageLayout;

pub(crate) const NO_XML_WARNING: &str = "no embedded e-invoice XML (Factur-X / ZUGFeRD / XRechnung / UBL) was found; the pages were read instead";

/// Embedded XML first when preferred, else the layout track over `pages`. `files` are the files
/// embedded in the source document, where an e-invoice's XML travels; a document with none
/// passes an empty slice.
pub fn extract_invoice(
  files: &[EmbeddedFile],
  opts: Option<&InvoiceOptions>,
  pages: &[PageLayout],
) -> InvoiceResult {
  let mut warnings = Vec::new();
  let prefer_xml = opts.and_then(|o| o.prefer_embedded_xml).unwrap_or(true);

  if prefer_xml {
    if let Some(found) = einvoice::detect(files, &mut warnings) {
      // The text parsed once in `detect`; parse again here to borrow the tree locally.
      match roxmltree::Document::parse(&found.xml) {
        Ok(xml_doc) => {
          let root = xml_doc.root_element();
          let (fields, document_type) = match found.syntax {
            einvoice::XmlSyntax::Cii => einvoice::map_cii(root),
            einvoice::XmlSyntax::Ubl => einvoice::map_ubl(root),
          };
          return InvoiceResult {
            source: InvoiceSource::EmbeddedXml,
            document_type,
            confidence: 1.0,
            fields,
            warnings,
            embedded_xml: Some(EmbeddedInvoiceXml {
              filename: files[found.attachment_index].name.clone(),
              standard: found.standard,
              profile: found.profile,
              xml: found.xml,
            }),
            currency_source: None,
            credit_signals: Vec::new(),
          };
        }
        Err(e) => warnings.push(format!("embedded XML could not be re-parsed: {e}")),
      }
    }
  } else {
    warnings.push("preferEmbeddedXml is false; embedded XML was not consulted".to_string());
  }

  if prefer_xml {
    warnings.push(NO_XML_WARNING.to_string());
  }
  let mut result = layout::extract_from_pages(pages, opts);
  warnings.append(&mut result.warnings);
  result.warnings = warnings;
  result
}
