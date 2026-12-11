use crate::{
    catalog::{Currency, DocumentIdType, DocumentType},
    error::{GreenterError, Result},
    model::{Invoice, Item, Note, Perception, Retention, Reversion},
};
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
    let number = number.parse::<u64>().map_err(|_| {
        GreenterError::Validation("document number must contain only digits".into())
    })?;
    if number == 0 {
        return Err(GreenterError::Validation(
            "document number must be greater than zero".into(),
        ));
    }
    Ok((series, number))
}

fn validate_invoice_id(id: &str, document_type: &DocumentType) -> Result<()> {
    let (series, _) = split_document_id(id)?;
    if series.bytes().all(|byte| byte.is_ascii_digit()) {
        // Contingency documents use a four-digit numeric series.
        return Ok(());
    }
    if !series.as_bytes()[0].is_ascii_alphabetic() {
        return Err(GreenterError::Validation(
            "invoice series must start with a letter".into(),
        ));
    }
    let expected = match document_type {
        DocumentType::Invoice => 'F',
        DocumentType::Receipt => 'B',
        _ => {
            return Err(GreenterError::Validation(
                "invoice document type must be Invoice or Receipt".into(),
            ))
        }
    };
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
    if matches!(client_type, DocumentIdType::TaxId) && number.len() != 11 {
        return Err(GreenterError::Validation(
            "customer RUC must contain 11 digits".into(),
        ));
    }
    Ok(())
}

fn line_total(item: &crate::model::Item) -> Decimal {
    let line = crate::ubl::line_amounts(item);
    line.subtotal + line.igv + line.other_taxes
}

fn validate_items(items: &[Item]) -> Result<()> {
    for item in items {
        if item.quantity <= Decimal::ZERO {
            return Err(GreenterError::Validation(
                "item quantity must be greater than zero".into(),
            ));
        }
        if item.quantity.scale() > 10 {
            return Err(GreenterError::Validation(
                "item quantity supports at most 10 decimal places".into(),
            ));
        }
        if item.unit_price < Decimal::ZERO {
            return Err(GreenterError::Validation(
                "item unit price cannot be negative".into(),
            ));
        }
    }
    Ok(())
}

/// Validates business rules that apply before an invoice is serialized.
pub fn validate_invoice(invoice: &Invoice) -> Result<()> {
    validate_items(&invoice.items)?;
    validate_ruc(&invoice.company.ruc)?;
    validate_invoice_id(&invoice.id, &invoice.document_type)?;
    if !matches!(invoice.client.document_type, DocumentIdType::Other) {
        validate_client(
            &invoice.client.document_type,
            &invoice.client.document_number,
        )?;
    }

    if matches!(invoice.document_type, DocumentType::Receipt)
        && matches!(invoice.currency, Currency::Pen)
    {
        let total: Decimal = invoice.items.iter().map(line_total).sum::<Decimal>()
            + invoice
                .charges
                .iter()
                .map(|value| value.amount)
                .sum::<Decimal>()
            - invoice
                .discounts
                .iter()
                .map(|value| value.amount)
                .sum::<Decimal>()
            - invoice
                .prepaid_payments
                .iter()
                .map(|value| value.amount)
                .sum::<Decimal>();
        if total > Decimal::from(700)
            && (matches!(invoice.client.document_type, DocumentIdType::Other)
                || invoice.client.document_number.trim().is_empty())
        {
            return Err(GreenterError::Validation(
                "boleta over S/700 requires an identified customer".into(),
            ));
        }
    }
    Ok(())
}

/// Validates business rules for a credit or debit note.
pub fn validate_note(note: &Note) -> Result<()> {
    validate_items(&note.items)?;
    validate_ruc(&note.company.ruc)?;
    validate_client(&note.client.document_type, &note.client.document_number)?;

    let expected_prefix = match note.reference_type.as_str() {
        "01" => b'F',
        "03" => b'B',
        _ => {
            return Err(GreenterError::Validation(
                "note reference type must be invoice (01) or receipt (03)".into(),
            ))
        }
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
        catalog::{Currency, DocumentIdType, TaxAffectation},
        model::{Client, Company, Invoice, Item, Note, NoteKind},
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
        }
    }

    fn client(document_type: DocumentIdType) -> Client {
        Client {
            document_type,
            document_number: "20000000001".into(),
            name: "CLIENTE".into(),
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
        note.reference_type = "03".into();
        assert!(note.xml().is_err());
        note.reference_type = "01".into();
        note.company.ruc = "10703410002".into();
        assert!(note.xml().is_err());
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
