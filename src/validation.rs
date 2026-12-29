use crate::{
    catalog::{Currency, DebitNoteReason, DocumentIdType, DocumentType, TaxAffectation},
    error::{GreenterError, Result},
    model::{
        Client, CollaborationContract, Invoice, Item, Note, NoteKind, NoteReason, Perception,
        Retention, Reversion, Summary, Voided,
    },
};
use jiff::civil::Date;
use quick_xml::{events::Event, Reader};
use rust_decimal::Decimal;

/// Validates XML well-formedness and the minimum UBL envelope required by SUNAT.
pub fn validate_document(xml: &str) -> Result<()> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut root = None;
    let mut has_extensions = false;
    let mut has_id = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                let name = String::from_utf8_lossy(tag.local_name().as_ref()).into_owned();
                if root.is_none() {
                    root = Some(name.clone());
                }
                has_extensions |= name == "UBLExtensions";
                has_id |= name == "ID";
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
        }
    }
    let valid_root = matches!(
        root.as_deref(),
        Some("Invoice")
            | Some("CreditNote")
            | Some("DebitNote")
            | Some("SummaryDocuments")
            | Some("VoidedDocuments")
    );
    if !valid_root {
        return Err(GreenterError::Validation(
            "document root is not a supported SUNAT UBL document".into(),
        ));
    }
    if !has_extensions || !has_id {
        return Err(GreenterError::Validation(
            "document must contain UBLExtensions and cbc:ID".into(),
        ));
    }
    Ok(())
}

/// Validates a Peruvian RUC, including its SUNAT check digit.
pub fn validate_ruc(ruc: &str) -> Result<()> {
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(GreenterError::Validation(
            "issuer RUC must contain exactly 11 digits".into(),
        ));
    }

    let weights = [5u32, 4, 3, 2, 7, 6, 5, 4, 3, 2];
    let sum: u32 = ruc
        .bytes()
        .take(10)
        .zip(weights)
        .map(|(digit, weight)| u32::from(digit - b'0') * weight)
        .sum();
    let check_digit = (11 - (sum % 11)) % 10;
    if check_digit != u32::from(ruc.as_bytes()[10] - b'0') {
        return Err(GreenterError::Validation(
            "issuer RUC has an invalid check digit".into(),
        ));
    }
    Ok(())
}

fn split_document_id(id: &str) -> Result<(&str, u64)> {
    let (series, number) = id.split_once('-').ok_or_else(|| {
        GreenterError::Validation("document ID must use the SERIES-NUMBER format".into())
    })?;
    if series.len() != 4 || !series.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(GreenterError::Validation(
            "document series must contain four letters or digits".into(),
        ));
    }
    if number.is_empty() || number.len() > 8 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(GreenterError::Validation(
            "document number must contain 1 to 8 digits".into(),
        ));
    }
    let number = number.parse::<u64>().expect("up to eight ASCII digits");
    if number == 0 {
        return Err(GreenterError::Validation(
            "document number must be greater than zero".into(),
        ));
    }
    Ok((series, number))
}

fn validate_invoice_id(id: &str, document_type: &DocumentType) -> Result<()> {
    let expected = match document_type {
        DocumentType::Invoice => 'F',
        DocumentType::Receipt => 'B',
        _ => {
            return Err(GreenterError::Validation(
                "invoice document type must be Invoice or Receipt".into(),
            ))
        }
    };
    let (series, _) = split_document_id(id)?;
    if series.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(());
    }
    if !series.as_bytes()[0].eq_ignore_ascii_case(&(expected as u8)) {
        return Err(GreenterError::Validation(format!(
            "series {series} is inconsistent with document type {}",
            document_type.code()
        )));
    }
    Ok(())
}

fn validate_note_id(id: &str, expected_prefix: u8) -> Result<()> {
    let (series, _) = split_document_id(id)?;
    if !series.as_bytes()[0].eq_ignore_ascii_case(&expected_prefix) {
        return Err(GreenterError::Validation(
            "note series must match the referenced document type".into(),
        ));
    }
    Ok(())
}

fn validate_client(client_type: &DocumentIdType, number: &str) -> Result<()> {
    if number.trim().is_empty() {
        return Err(GreenterError::Validation(
            "customer document number cannot be empty when a document type is provided".into(),
        ));
    }
    if client_type.code() == "6"
        && (number.len() != 11 || !number.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(GreenterError::Validation(
            "customer RUC must contain 11 digits".into(),
        ));
    }
    Ok(())
}

/// Start of the validations that SUNAT postponed from 01/08/2026 to 01/01/2027.
///
/// SUNAT compares it with the date it processes the document, not with the issue
/// date. Rules that both periods accept are therefore checked unconditionally;
/// this date is only used where the old and new formats exclude each other.
const RULES_2027: Date = jiff::civil::date(2027, 1, 1);

/// SUNAT text rule: a length range, not blank and with no whitespace other than spaces.
pub(crate) fn valid_text(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.chars().count())
        && !value.trim().is_empty()
        && !value.chars().any(|ch| ch.is_whitespace() && ch != ' ')
}

/// Rules 3497 to 3502. The model already guarantees a valid contract type, a
/// single contract and the presence of every field.
fn validate_contract(contract: &CollaborationContract) -> Result<()> {
    if !valid_text(&contract.number, 1, 50) {
        return Err(GreenterError::Validation(
            "contract number must contain 1 to 50 characters on one line".into(),
        ));
    }
    if !valid_text(&contract.description, 1, 250) {
        return Err(GreenterError::Validation(
            "contract description must contain 1 to 250 characters on one line".into(),
        ));
    }
    let percent = contract.participation_percent;
    if percent <= Decimal::ZERO || percent >= Decimal::from(100) || percent.normalize().scale() > 2
    {
        return Err(GreenterError::Validation(
            "contract participation must be greater than 0 and lower than 100, with up to two decimals"
                .into(),
        ));
    }
    Ok(())
}

fn validate_contract_data(
    contract: Option<&CollaborationContract>,
    participants: &[Client],
) -> Result<()> {
    contract.map(validate_contract).transpose()?;
    participants.iter().try_for_each(|participant| {
        validate_client(&participant.document_type, &participant.document_number)
    })
}

fn validate_items(items: &[Item], nrus_receipt: bool) -> Result<()> {
    if items.is_empty() {
        return Err(GreenterError::Validation(
            "document needs at least one item".into(),
        ));
    }
    if items.len() > 999 {
        return Err(GreenterError::Validation(
            "line IDs are limited to three digits".into(),
        ));
    }
    let mut igv_rate = None;
    for item in items {
        if item.unit_code.trim().is_empty() {
            return Err(GreenterError::Validation(
                "item unit code is required".into(),
            ));
        }
        // Rule 3496 (format). Membership in catalog 25 is left to SUNAT.
        if item
            .sunat_code
            .as_deref()
            .is_some_and(|code| code.len() != 8 || !code.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(GreenterError::Validation(
                "item SUNAT product code must contain exactly 8 digits (catalog 25)".into(),
            ));
        }
        if item.quantity <= Decimal::ZERO {
            return Err(GreenterError::Validation(
                "item quantity must be greater than zero".into(),
            ));
        }
        if item.quantity.scale() > 10 || item.quantity >= Decimal::from(1_000_000_000_000u64) {
            return Err(GreenterError::Validation(
                "item quantity supports at most 12 integer digits and 10 decimal places".into(),
            ));
        }
        if item.unit_price < Decimal::ZERO
            || crate::ubl::rounded(item.unit_price) >= Decimal::from(1_000_000_000_000u64)
        {
            return Err(GreenterError::Validation(
                "item unit price must be nonnegative and fit in 12 integer digits".into(),
            ));
        }
        if [item.isc_amount, item.icbper_amount, item.other_tax_amount]
            .into_iter()
            .flatten()
            .any(|amount| amount < Decimal::ZERO)
        {
            return Err(GreenterError::Validation(
                "item tax amounts cannot be negative".into(),
            ));
        }
        if crate::ubl::is_taxed(item.tax_affectation) {
            let rate = crate::ubl::rounded(item.tax_percent);
            if item.tax_percent < Decimal::ZERO || rate >= Decimal::from(1000) {
                return Err(GreenterError::Validation(
                    "item tax rate must be nonnegative and fit in three integer digits".into(),
                ));
            }
            let free = crate::ubl::is_free(item.tax_affectation);
            let base = if free {
                crate::ubl::rounded(item.quantity * item.unit_price)
            } else {
                crate::ubl::line_amounts(item).subtotal
            };
            if base <= Decimal::ZERO {
                continue;
            }
            // Rule 2993: boletas NRUS are exempt for IGV/IVAP lines, but not for
            // taxed free-of-charge lines.
            if rate.is_zero() && (!nrus_receipt || free) {
                return Err(GreenterError::Validation(
                    "item tax rate must be positive when the taxable base is positive".into(),
                ));
            }
            // Rule 3462: compare the IGV rate that will be written to the XML.
            // IVAP uses its own rate; boletas NRUS are exempt.
            if !nrus_receipt && item.tax_affectation != TaxAffectation::TaxedIvap {
                if igv_rate.is_some_and(|previous| previous != rate) {
                    return Err(GreenterError::Validation(
                        "items with a positive IGV base must use the same IGV rate".into(),
                    ));
                }
                igv_rate = Some(rate);
            }
        }
    }
    Ok(())
}

/// Validates business rules that apply before an invoice is serialized.
pub fn validate_invoice(invoice: &Invoice) -> Result<()> {
    let nrus_receipt =
        invoice.document_type == DocumentType::Receipt && invoice.operation_type.code() == "0113";
    validate_items(&invoice.items, nrus_receipt)?;
    if invoice
        .items
        .iter()
        .any(|item| item.description.trim().is_empty() || item.description.chars().count() > 500)
    {
        return Err(GreenterError::Validation(
            "item description must contain 1 to 500 characters".into(),
        ));
    }
    validate_ruc(&invoice.company.ruc)?;
    validate_contract_data(invoice.contract.as_ref(), &invoice.participants)?;
    validate_invoice_id(&invoice.id, &invoice.document_type)?;
    let client_type = invoice.client.document_type.code();
    if client_type != "0" {
        validate_client(
            &invoice.client.document_type,
            &invoice.client.document_number,
        )?;
    }
    if invoice.document_type == DocumentType::Invoice
        && client_type == "1"
        && (invoice.client.document_number.len() != 8
            || !invoice
                .client
                .document_number
                .bytes()
                .all(|byte| byte.is_ascii_digit()))
    {
        return Err(GreenterError::Validation(
            "customer DNI must contain 8 digits".into(),
        ));
    }

    if invoice.document_type == DocumentType::Invoice {
        validate_line_adjustments(&invoice.items)?;
    }
    let anonymous_receipt = invoice.document_type == DocumentType::Receipt
        && invoice.currency.code() == Currency::Pen.code()
        && client_type == "0";
    let credit_invoice =
        invoice.document_type == DocumentType::Invoice && !invoice.installments.is_empty();
    if invoice.installments.len() > 999 {
        return Err(GreenterError::Validation(
            "installment IDs are limited to three digits".into(),
        ));
    }
    if anonymous_receipt || credit_invoice {
        let total = crate::ubl::sale_totals(
            &invoice.items,
            &invoice.charges,
            &invoice.discounts,
            &invoice.prepaid_payments,
        )?
        .payable;
        if anonymous_receipt && total > Decimal::from(700) {
            return Err(GreenterError::Validation(
                "boleta over S/700 requires an identified customer".into(),
            ));
        }
        if credit_invoice {
            validate_invoice_installments(invoice, total)?;
        }
    }
    Ok(())
}

// Rule 3290: compare amounts and the factor at the precision emitted in UBL.
fn validate_line_adjustments(items: &[Item]) -> Result<()> {
    for adjustment in items
        .iter()
        .flat_map(|item| item.charges.iter().chain(&item.discounts))
    {
        let Some(factor) = adjustment.factor.map(|factor| factor.trunc_with_scale(5)) else {
            continue;
        };
        if factor > Decimal::ZERO {
            let base = crate::ubl::rounded(adjustment.base_amount);
            let amount = crate::ubl::rounded(adjustment.amount);
            let within_tolerance = base
                .checked_mul(factor)
                .and_then(|expected| expected.checked_sub(amount))
                .is_some_and(|difference| difference.abs() <= Decimal::ONE);
            if !within_tolerance {
                return Err(GreenterError::Validation(
                    "item charge or discount amount differs from base times factor by more than 1"
                        .into(),
                ));
            }
        }
    }
    Ok(())
}

fn validate_invoice_installments(invoice: &Invoice, total: Decimal) -> Result<()> {
    let requires_dates_and_total = invoice.client.document_type.code() == "6";
    let mut installment_total = Decimal::ZERO;
    for installment in &invoice.installments {
        let amount = crate::ubl::rounded(installment.amount);
        if amount <= Decimal::ZERO || amount > total {
            return Err(GreenterError::Validation(
                "installment must be positive and cannot exceed the invoice payable amount".into(),
            ));
        }
        match installment.due_date {
            None if requires_dates_and_total => {
                return Err(GreenterError::Validation(
                    "installment due date is required for a customer with RUC".into(),
                ));
            }
            Some(date) if date <= invoice.issue_date => {
                return Err(GreenterError::Validation(
                    "installment due date must be after invoice issue date".into(),
                ));
            }
            _ => {}
        }
        installment_total += amount;
    }
    if requires_dates_and_total && installment_total != total {
        return Err(GreenterError::Validation(
            "installments must sum to the invoice payable amount".into(),
        ));
    }
    Ok(())
}

/// Validates business rules for a credit or debit note.
pub fn validate_note(note: &Note) -> Result<()> {
    validate_items(&note.items, false)?;
    validate_ruc(&note.company.ruc)?;
    validate_contract_data(note.contract.as_ref(), &note.participants)?;
    validate_client(&note.client.document_type, &note.client.document_number)?;
    if !matches!(
        (note.kind, note.reason_code),
        (NoteKind::Credit, NoteReason::Credit(_)) | (NoteKind::Debit, NoteReason::Debit(_))
    ) {
        return Err(GreenterError::Validation(
            "note reason does not match note kind".into(),
        ));
    }
    if note.reason.trim().is_empty()
        || note.reason.chars().count() > 500
        || note
            .reason
            .chars()
            .any(|ch| ch.is_whitespace() && ch != ' ')
    {
        return Err(GreenterError::Validation(
            "note reason must contain 1 to 500 characters on one line".into(),
        ));
    }
    if note.items.iter().any(|item| item.cargo_transport.is_some()) {
        return Err(GreenterError::Validation(
            "cargo transport is only supported in invoice lines".into(),
        ));
    }
    if let NoteReason::Debit(reason) = note.reason_code {
        validate_debit_affectations(reason, &note.items)?;
    }
    if note.installments.len() > 999 {
        return Err(GreenterError::Validation(
            "installment IDs are limited to three digits".into(),
        ));
    }

    let expected_prefix = match note.reference_type.as_str() {
        "01" => b'F',
        "03" => b'B',
        "28" | "56" => {
            validate_note_id(&note.id, b'F')?;
            return validate_authorized_reference(&note.reference_type, &note.reference_id);
        }
        _ => return Err(GreenterError::Validation(
            "note reference type must be invoice (01), receipt (03), TUUA label (28) or SEAE (56)"
                .into(),
        )),
    };
    validate_note_id(&note.id, expected_prefix)?;
    let (series, _) = split_document_id(&note.reference_id)?;
    if !series.as_bytes()[0].eq_ignore_ascii_case(&expected_prefix) {
        return Err(GreenterError::Validation(
            "note reference series is inconsistent with its document type".into(),
        ));
    }
    Ok(())
}

/// Rules 3507 (penalties are unaffected operations), 2644 and 3230 (IVAP).
fn validate_debit_affectations(reason: DebitNoteReason, items: &[Item]) -> Result<()> {
    for item in items {
        let affectation = item.tax_affectation;
        let ivap = affectation == TaxAffectation::TaxedIvap;
        if reason == DebitNoteReason::UnaffectedPenalty
            && !crate::ubl::is_free(affectation)
            && affectation != TaxAffectation::Unaffected
        {
            return Err(GreenterError::Validation(
                "penalty debit notes (13) only accept unaffected operations".into(),
            ));
        }
        if ivap != (reason == DebitNoteReason::IvapAdjustment) {
            return Err(GreenterError::Validation(
                "IVAP items require a debit note for IVAP adjustments (12), and vice versa".into(),
            ));
        }
    }
    Ok(())
}

/// Rules 2117 and 2205 for the documents authorized from 2027.
fn validate_authorized_reference(document_type: &str, id: &str) -> Result<()> {
    let valid = id.split_once('-').is_some_and(|(series, number)| {
        valid_authorized_series(document_type, series)
            && (1..=9).contains(&number.len())
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && number.bytes().any(|byte| byte != b'0')
    });
    if !valid {
        return Err(GreenterError::Validation(format!(
            "referenced document {id} has an invalid format for type {document_type}"
        )));
    }
    Ok(())
}

fn valid_authorized_series(document_type: &str, series: &str) -> bool {
    let alphanumeric = series.len() == 4
        && series
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    let digits = !series.is_empty() && series.bytes().all(|byte| byte.is_ascii_digit());
    match document_type {
        "56" => alphanumeric && series.starts_with('C'),
        "28" => alphanumeric,
        "25" => alphanumeric && (series.starts_with('F') || digits),
        _ => (alphanumeric && series.starts_with('F')) || (digits && series.len() <= 4),
    }
}

/// Validates business rules for a voided-documents communication
/// (rules 2308, 2310 and 2312).
pub fn validate_voided(voided: &Voided) -> Result<()> {
    validate_ruc(&voided.company.ruc)?;
    if voided.details.is_empty() {
        return Err(GreenterError::Validation(
            "voided communication needs at least one detail".into(),
        ));
    }
    for detail in &voided.details {
        let code = detail.document_type.code();
        if !matches!(
            code,
            "01" | "07" | "08" | "11" | "14" | "25" | "28" | "30" | "34" | "42" | "56"
        ) {
            return Err(GreenterError::Validation(format!(
                "document type {code} cannot be voided; receipts (03) are voided in a daily summary"
            )));
        }
        if !valid_authorized_series(code, &detail.serie) {
            return Err(GreenterError::Validation(format!(
                "voided series {} is invalid for document type {code}",
                detail.serie
            )));
        }
        if detail.correlativo > 99_999_999 {
            return Err(GreenterError::Validation(
                "voided document number must contain up to 8 digits".into(),
            ));
        }
    }
    Ok(())
}

/// Daily summary rules in force since 01/01/2027 (2256, 2992, 3504 and 2022).
///
/// `generation_date` is the date the summary is issued, so it stands for the
/// processing date that SUNAT uses to enable them.
pub(crate) fn validate_summary_2027(summary: &Summary) -> Result<()> {
    if summary.generation_date < RULES_2027 {
        return Ok(());
    }
    for detail in &summary.details {
        if !detail.free.combined.is_zero() {
            return Err(GreenterError::Validation(
                "summary code 05 was disabled on 2027-01-01; report free amounts by category (06-09)"
                    .into(),
            ));
        }
        if detail.igv_percent <= Decimal::ZERO {
            return Err(GreenterError::Validation(
                "summary lines require the IGV rate in force since 2027-01-01".into(),
            ));
        }
        if detail
            .customer_name
            .as_deref()
            .is_some_and(|name| !valid_text(name, 3, 250))
        {
            return Err(GreenterError::Validation(
                "summary customer name must contain 3 to 250 characters on one line".into(),
            ));
        }
    }
    Ok(())
}

fn validate_series_prefix(id: &str, prefix: u8) -> Result<()> {
    let (series, _) = split_document_id(id)?;
    if !series.as_bytes()[0].eq_ignore_ascii_case(&prefix) {
        return Err(GreenterError::Validation(format!(
            "document series must start with {}",
            prefix as char
        )));
    }
    Ok(())
}

fn validate_document_reference(id: &str) -> Result<()> {
    split_document_id(id)?;
    Ok(())
}

/// Validates business rules for a withholding receipt.
pub fn validate_retention(retention: &Retention) -> Result<()> {
    validate_ruc(&retention.company.ruc)?;
    validate_client(
        &retention.provider.document_type,
        &retention.provider.document_number,
    )?;
    validate_series_prefix(&retention.id, b'R')?;
    if retention.details.is_empty() {
        return Err(GreenterError::Validation(
            "retention needs at least one detail".into(),
        ));
    }
    if retention.percent < Decimal::ZERO || retention.retained_amount < Decimal::ZERO {
        return Err(GreenterError::Validation(
            "retention percent and amount cannot be negative".into(),
        ));
    }
    // The SUNAT schema accepts one payment per referenced document.
    if retention
        .details
        .iter()
        .any(|value| value.payments.len() > 1)
    {
        return Err(GreenterError::Validation(
            "each retention detail accepts one payment; add a detail per payment".into(),
        ));
    }
    for detail in &retention.details {
        validate_document_reference(&detail.document_id)?;
    }
    Ok(())
}

/// Validates business rules for a perception receipt.
pub fn validate_perception(perception: &Perception) -> Result<()> {
    validate_ruc(&perception.company.ruc)?;
    validate_client(
        &perception.provider.document_type,
        &perception.provider.document_number,
    )?;
    validate_series_prefix(&perception.id, b'P')?;
    if perception.details.is_empty() {
        return Err(GreenterError::Validation(
            "perception needs at least one detail".into(),
        ));
    }
    if perception.percent < Decimal::ZERO || perception.perceived_amount < Decimal::ZERO {
        return Err(GreenterError::Validation(
            "perception percent and amount cannot be negative".into(),
        ));
    }
    if perception
        .details
        .iter()
        .any(|value| value.collections.len() > 1)
    {
        return Err(GreenterError::Validation(
            "each perception detail accepts one collection; add a detail per collection".into(),
        ));
    }
    for detail in &perception.details {
        validate_document_reference(&detail.document_id)?;
    }
    Ok(())
}

/// Validates business rules for a reversion summary.
pub fn validate_reversion(reversion: &Reversion) -> Result<()> {
    validate_ruc(&reversion.company.ruc)?;
    if reversion.details.is_empty() {
        return Err(GreenterError::Validation(
            "reversion needs at least one detail".into(),
        ));
    }
    if reversion.details.iter().any(|detail| {
        !matches!(
            detail.document_type,
            DocumentType::Withholding | DocumentType::Perception
        )
    }) {
        return Err(GreenterError::Validation(
            "reversion details must be withholding or perception documents".into(),
        ));
    }
    Ok(())
}

#[cfg(feature = "xsd")]
/// Validates an XML document against an XSD schema using libxml2.
pub fn validate_xsd(xml: &str, schema: &str) -> Result<()> {
    use libxml::{
        parser::Parser,
        schemas::{SchemaParserContext, SchemaValidationContext},
    };

    let parser = Parser::default();
    let document = parser
        .parse_string(xml)
        .map_err(|error| GreenterError::Xml(error.to_string()))?;
    let mut schema_parser = if schema.trim_start().starts_with('<') {
        SchemaParserContext::try_from_buffer(schema.as_bytes())
            .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?
    } else {
        SchemaParserContext::try_from_file(schema)
            .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?
    };
    let mut context = SchemaValidationContext::from_parser(&mut schema_parser)
        .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?;
    context
        .validate_document(&document)
        .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))
}

#[cfg(test)]
mod tests {
    use super::{validate_document, validate_invoice, validate_note, validate_ruc};
    use crate::{
        catalog::{Currency, DebitNoteReason, DocumentIdType, TaxAffectation},
        model::{
            AllowanceCharge, Client, Company, Invoice, Item, Note, NoteKind, NoteReason,
            PaymentInstallment,
        },
        ubl::Document,
    };
    use rust_decimal_macros::dec;

    fn company() -> Company {
        Company {
            ruc: "10703410001".into(),
            name: "DEMO".into(),
            commercial_name: None,
            telephone: None,
            email: None,
            address: None,
        }
    }

    fn item(price: rust_decimal::Decimal) -> Item {
        Item {
            description: "ITEM".into(),
            quantity: dec!(1),
            unit_code: "NIU".into(),
            unit_price: price,
            tax_percent: dec!(18),
            tax_affectation: TaxAffectation::Taxed,
            product_code: None,
            gtin: None,
            sunat_code: None,
            attributes: vec![],
            charges: vec![],
            discounts: vec![],
            isc_amount: None,
            icbper_amount: None,
            other_tax_amount: None,
            cargo_transport: None,
        }
    }

    fn client(document_type: DocumentIdType) -> Client {
        Client {
            document_type,
            document_number: "20000000001".into(),
            name: "CLIENTE".into(),
            commercial_name: None,
            address: None,
        }
    }

    #[test]
    fn rejects_malformed_xml() {
        assert!(validate_document("<Invoice>").is_err());
    }

    #[test]
    fn validates_ruc_check_digit() {
        assert!(validate_ruc("10703410001").is_ok());
        assert!(validate_ruc("10703410002").is_err());
        assert!(validate_ruc("123").is_err());
    }

    #[test]
    fn rejects_inconsistent_invoice_series() {
        let invoice = Invoice::builder(
            "B001-1",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
        )
        .add_item(item(dec!(100)))
        .build();
        assert!(invoice.is_err());
    }

    #[test]
    fn requires_identified_customer_for_expensive_receipt() {
        let receipt = Invoice::builder(
            "B001-1",
            jiff::civil::date(2026, 12, 11),
            company(),
            Client {
                document_type: DocumentIdType::Other,
                document_number: String::new(),
                name: "PUBLICO GENERAL".into(),
                commercial_name: None,
                address: None,
            },
        )
        .boleta()
        .add_item(item(dec!(700)))
        .build();
        assert!(receipt.is_err());

        let identified = Invoice::builder(
            "B001-2",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::NationalId),
        )
        .boleta()
        .add_item(item(dec!(700)))
        .build();
        assert!(identified.is_ok());
    }

    #[test]
    fn receipt_identification_threshold_only_applies_to_pen() {
        let anonymous = Client {
            document_type: DocumentIdType::Other,
            document_number: String::new(),
            name: "PUBLICO GENERAL".into(),
            commercial_name: None,
            address: None,
        };
        let receipt = |currency, amount| {
            let mut exempt = item(amount);
            exempt.tax_affectation = TaxAffectation::Exonerated;
            Invoice::builder(
                "B001-3",
                jiff::civil::date(2026, 12, 11),
                company(),
                anonymous.clone(),
            )
            .boleta()
            .currency(currency)
            .add_item(exempt)
            .build()
        };

        assert!(receipt(Currency::Pen, dec!(700)).is_ok());
        assert!(receipt(Currency::Pen, dec!(700.01)).is_err());
        assert!(receipt(Currency::Usd, dec!(701)).is_ok());
        assert!(receipt(Currency::Eur, dec!(701)).is_ok());
    }

    #[test]
    fn xml_revalidates_public_invoice_fields() {
        let mut invoice = Invoice::builder(
            "F001-4",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
        )
        .add_item(item(dec!(100)))
        .build()
        .unwrap();
        assert!(invoice.xml().is_ok());
        invoice.id = "B001-4".into();
        assert!(invoice.xml().is_err());

        invoice.id = "F001-4".into();
        invoice.company.ruc = "10703410002".into();
        assert!(invoice.xml().is_err());

        let mut anonymous_receipt = Invoice::builder(
            "B001-4",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::NationalId),
        )
        .boleta()
        .add_item(item(dec!(700)))
        .build()
        .unwrap();
        anonymous_receipt.client.document_type = DocumentIdType::Other;
        anonymous_receipt.client.document_number.clear();
        assert!(anonymous_receipt.xml().is_err());
    }

    #[test]
    fn xml_revalidates_public_note_fields() {
        let mut note = Note::builder(
            "FC01-5",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
            NoteKind::Credit,
            "F001-5",
        )
        .reason("Corrección")
        .add_item(item(dec!(100)))
        .build()
        .unwrap();
        assert!(note.xml().is_ok());
        let reason_code = note.reason_code;
        note.reason_code = NoteReason::Debit(DebitNoteReason::Penalty);
        assert!(note.xml().is_err());
        note.reason_code = reason_code;
        note.reason = "Motivo\ninválido".into();
        assert!(note.xml().is_err());
        note.reason = "Corrección".into();
        note.reference_type = "03".into();
        assert!(note.xml().is_err());
        note.reference_type = "01".into();
        note.company.ruc = "10703410002".into();
        assert!(note.xml().is_err());
    }

    #[test]
    fn validates_tax_id_and_correlative_formats() {
        let date = jiff::civil::date(2026, 12, 11);
        let build = |id, number: &str| {
            let mut buyer = client(DocumentIdType::TaxId);
            buyer.document_number = number.into();
            Invoice::builder(id, date, company(), buyer)
                .add_item(item(dec!(100)))
                .build()
        };
        assert!(build("F001-12345678", "20000000001").is_ok());
        assert!(build("F001-123456789", "20000000001").is_err());
        assert!(build("F001-+1", "20000000001").is_err());
        assert!(build("F001-1", "2000000000X").is_err());
    }

    #[test]
    fn rejects_invalid_item_fields_on_serialization() {
        let mut invoice = Invoice::builder(
            "F001-1",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
        )
        .add_item(item(dec!(100)))
        .build()
        .unwrap();
        let valid = invoice.items[0].clone();
        assert!(invoice.xml().is_ok());
        invoice.items[0].description = "á".repeat(500);
        assert!(invoice.xml().is_ok());
        invoice.items[0].description.push('á');
        assert!(invoice.xml().is_err());
        invoice.items[0] = valid.clone();
        invoice.items[0].quantity = dec!(1000000000000);
        assert!(invoice.xml().is_err());
        invoice.items[0] = valid.clone();
        invoice.items[0].unit_code.clear();
        assert!(invoice.xml().is_err());
        invoice.items[0] = valid.clone();
        invoice.items[0].tax_percent = dec!(0);
        assert!(invoice.xml().is_err());
        invoice.items[0].tax_affectation = TaxAffectation::Exonerated;
        assert!(invoice.xml().is_ok());
        invoice.items[0].isc_amount = Some(dec!(-1));
        assert!(invoice.xml().is_err());
        invoice.items = vec![valid; 1000];
        assert!(invoice.xml().is_err());
        invoice.items.clear();
        assert!(invoice.xml().is_err());
    }

    #[test]
    fn enforces_the_official_line_adjustment_tolerance() {
        let build = |amount| {
            let mut line = item(dec!(100));
            line.discounts.push(AllowanceCharge {
                reason_code: "00".into(),
                amount,
                base_amount: dec!(100),
                factor: Some(dec!(0.10)),
            });
            Invoice::builder(
                "F001-1",
                jiff::civil::date(2026, 12, 11),
                company(),
                client(DocumentIdType::TaxId),
            )
            .add_item(line)
            .build()
        };
        assert!(build(dec!(9)).is_ok());
        assert!(build(dec!(11)).is_ok());
        assert!(build(dec!(11.01)).is_err());
    }

    #[test]
    fn checks_uniform_igv_rates_without_comparing_ivap_or_nrus() {
        let standard = item(dec!(100));
        let mut free = item(dec!(25));
        free.tax_affectation = TaxAffectation::TaxedDonation;
        let mut ivap = item(dec!(100));
        ivap.tax_affectation = TaxAffectation::TaxedIvap;
        ivap.tax_percent = dec!(4);
        let build = |second: Item, nrus| {
            let mut builder = Invoice::builder(
                if nrus { "B001-1" } else { "F001-1" },
                jiff::civil::date(2026, 12, 11),
                company(),
                client(DocumentIdType::TaxId),
            )
            .add_item(standard.clone())
            .add_item(second);
            if nrus {
                builder = builder.boleta().operation_type("0113".to_owned().into());
            }
            builder.build()
        };
        assert!(build(ivap, false).is_ok());
        assert!(build(free.clone(), false).is_ok());
        free.tax_percent = dec!(10);
        assert!(build(free.clone(), false).is_err());
        assert!(build(free.clone(), true).is_ok());
        free.tax_percent = dec!(0);
        assert!(build(free, true).is_err());

        let mut zero_base = item(dec!(0));
        zero_base.tax_percent = dec!(10);
        assert!(build(zero_base, false).is_ok());
    }

    #[test]
    fn validates_credit_installment_amount_and_due_date() {
        let date = jiff::civil::date(2026, 12, 11);
        let tomorrow = date.tomorrow().unwrap();
        let build = |amount, due_date| {
            Invoice::builder("F001-1", date, company(), client(DocumentIdType::TaxId))
                .add_item(item(dec!(100)))
                .installment(PaymentInstallment {
                    amount,
                    due_date,
                    currency: None,
                })
                .build()
        };
        assert!(build(dec!(118), Some(tomorrow)).is_ok());
        assert!(build(dec!(117.99), Some(tomorrow)).is_err());
        assert!(build(dec!(118.01), Some(tomorrow)).is_err());
        assert!(build(dec!(0), Some(tomorrow)).is_err());
        assert!(build(dec!(118), Some(date)).is_err());
        assert!(build(dec!(118), None).is_err());
    }

    #[test]
    fn validates_note_reference_type_and_series() {
        let note = Note::builder(
            "FC01-1",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
            NoteKind::Credit,
            "B001-1",
        )
        .reason("Corrección")
        .add_item(item(dec!(100)))
        .build();
        assert!(note.is_err());

        let note = Note::builder(
            "FC01-1",
            jiff::civil::date(2026, 12, 11),
            company(),
            client(DocumentIdType::TaxId),
            NoteKind::Credit,
            "F001-1",
        )
        .reason("Corrección")
        .add_item(item(dec!(100)))
        .build()
        .unwrap();
        assert_eq!(note.reference_type, "01");
        assert!(validate_note(&note).is_ok());
        assert!(validate_invoice(
            &Invoice::builder(
                "F001-1",
                jiff::civil::date(2026, 12, 11),
                company(),
                client(DocumentIdType::TaxId),
            )
            .add_item(item(dec!(100)))
            .build()
            .unwrap()
        )
        .is_ok());
    }

    #[test]
    fn rejects_quantities_with_more_than_ten_decimals() {
        let date = jiff::civil::date(2026, 12, 11);
        let invoice = |quantity| {
            let mut line = item(dec!(1));
            line.quantity = quantity;
            Invoice::builder("F001-6", date, company(), client(DocumentIdType::TaxId))
                .add_item(line)
                .build()
        };
        assert!(invoice(dec!(1.1234567890)).is_ok());
        assert!(invoice(dec!(1.12345678901)).is_err());
    }

    #[test]
    fn accepts_numeric_contingency_series() {
        let date = jiff::civil::date(2026, 12, 11);
        for id in ["0001-1", "0002-10"] {
            let invoice = Invoice::builder(id, date, company(), client(DocumentIdType::TaxId))
                .add_item(item(dec!(100)))
                .build();
            assert!(
                invoice.is_ok(),
                "contingency series {id} should be accepted"
            );
        }
    }

    #[test]
    fn rejects_non_positive_quantities_and_negative_prices() {
        let date = jiff::civil::date(2026, 12, 11);
        let line = |quantity, unit_price| {
            let mut line = item(dec!(1));
            line.quantity = quantity;
            line.unit_price = unit_price;
            line
        };
        let invoice = |quantity, unit_price| {
            Invoice::builder("F001-7", date, company(), client(DocumentIdType::TaxId))
                .add_item(line(quantity, unit_price))
                .build()
        };
        assert!(invoice(dec!(1), dec!(0)).is_ok());
        assert!(invoice(dec!(0), dec!(1)).is_err());
        assert!(invoice(dec!(-1), dec!(1)).is_err());
        assert!(invoice(dec!(1), dec!(-1)).is_err());

        let note = |quantity, unit_price| {
            Note::builder(
                "FC01-7",
                date,
                company(),
                client(DocumentIdType::TaxId),
                NoteKind::Credit,
                "F001-7",
            )
            .reason("Corrección")
            .add_item(line(quantity, unit_price))
            .build()
        };
        assert!(note(dec!(1), dec!(0)).is_ok());
        assert!(note(dec!(0), dec!(1)).is_err());
        assert!(note(dec!(-1), dec!(1)).is_err());
        assert!(note(dec!(1), dec!(-1)).is_err());
    }

    #[cfg(feature = "xsd")]
    #[test]
    fn validates_xml_against_inline_xsd() {
        let schema = r#"
            <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
              <xs:element name="Invoice">
                <xs:complexType>
                  <xs:sequence>
                    <xs:element name="ID" type="xs:string"/>
                  </xs:sequence>
                </xs:complexType>
              </xs:element>
            </xs:schema>
        "#;
        assert!(super::validate_xsd("<Invoice><ID>F001-1</ID></Invoice>", schema).is_ok());
        assert!(super::validate_xsd("<Invoice/>", schema).is_err());
    }
}
