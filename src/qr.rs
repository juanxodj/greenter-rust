use crate::{
    error::{GreenterError, Result},
    ubl::money,
};
use jiff::civil::Date;
use rust_decimal::Decimal;

/// Builds the SUNAT QR payload for a sale document.
///
/// The ten fields follow the order required by SUNAT:
/// `RUC|tipo|serie|número|IGV|total|fecha|tipo doc cliente|nro doc cliente|hash`.
/// The digest is the `ds:DigestValue` of the signed XML.
#[allow(clippy::too_many_arguments)]
pub fn build(
    ruc: &str,
    document_type: &str,
    document_id: &str,
    igv: Decimal,
    total: Decimal,
    issue_date: Date,
    client_document_type: &str,
    client_document_number: &str,
    digest_value: &str,
) -> Result<String> {
    let (series, number) = document_id.split_once('-').ok_or_else(|| {
        GreenterError::Validation("document id must have the form SERIE-NUMERO".into())
    })?;
    if series.is_empty() || number.is_empty() {
        return Err(GreenterError::Validation(
            "document id must have the form SERIE-NUMERO".into(),
        ));
    }
    let client_number = if client_document_number.trim().is_empty() {
        "-"
    } else {
        client_document_number
    };
    Ok(format!(
        "{ruc}|{document_type}|{series}|{number}|{}|{}|{issue_date}|{client_document_type}|{client_number}|{digest_value}",
        money(igv),
        money(total),
    ))
}

#[cfg(test)]
mod tests {
    use super::build;
    use jiff::civil::date;
    use rust_decimal_macros::dec;

    #[test]
    fn builds_the_ten_sunat_fields_in_order() {
        let qr = build(
            "10703410001",
            "01",
            "F001-1",
            dec!(18),
            dec!(118),
            date(2026, 12, 11),
            "6",
            "20000000001",
            "abc123==",
        )
        .unwrap();
        assert_eq!(
            qr,
            "10703410001|01|F001|1|18.00|118.00|2026-12-11|6|20000000001|abc123=="
        );
    }

    #[test]
    fn uses_a_dash_for_an_empty_client_document() {
        let qr = build(
            "10703410001",
            "03",
            "B001-7",
            dec!(18),
            dec!(118),
            date(2026, 12, 11),
            "0",
            "",
            "hash",
        )
        .unwrap();
        assert!(qr.contains("|0|-|hash"));
    }

    #[test]
    fn rejects_malformed_document_ids() {
        assert!(build(
            "10703410001",
            "01",
            "F001",
            dec!(0),
            dec!(0),
            date(2026, 12, 11),
            "6",
            "20000000001",
            "hash",
        )
        .is_err());
    }
}
