use chrono::NaiveDate;
use greenter::{
    Client, Company, CreditNoteReason, Document, Invoice, Item, Note, NoteKind, Summary,
    SummaryDetail, TaxAffectation, Voided, VoidedDetail,
};
use rust_decimal_macros::dec;

fn company() -> Company {
    Company {
        ruc: "10703410001".into(),
        name: "EMISOR SNAPSHOT".into(),
        commercial_name: None,
        telephone: None,
        email: None,
        address: None,
    }
}

fn client() -> Client {
    Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "CLIENTE SNAPSHOT".into(),
        address: None,
    }
}

fn item() -> Item {
    Item {
        description: "SERVICIO SNAPSHOT".into(),
        quantity: dec!(2),
        unit_code: "NIU".into(),
        unit_price: dec!(50),
        tax_percent: dec!(18),
        tax_code: "10".into(),
        tax_affectation: TaxAffectation::Taxed,
        product_code: Some("SKU-001".into()),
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

fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()
}

#[test]
fn snapshots_invoice_and_receipt() {
    let invoice = Invoice::builder("F001-1", date(), company(), client())
        .add_item(item())
        .build()
        .unwrap();
    insta::assert_snapshot!("invoice", invoice.xml().unwrap());

    let receipt = Invoice::builder("B001-1", date(), company(), client())
        .boleta()
        .add_item(item())
        .build()
        .unwrap();
    insta::assert_snapshot!("receipt", receipt.xml().unwrap());
}

#[test]
fn snapshots_credit_and_debit_notes() {
    let credit = Note::builder(
        "FC01-1",
        date(),
        company(),
        client(),
        NoteKind::Credit,
        "F001-1",
    )
    .credit_reason(CreditNoteReason::DescriptionCorrection, "Corrección")
    .add_item(item())
    .build()
    .unwrap();
    insta::assert_snapshot!("credit_note", credit.xml().unwrap());

    let debit = Note::builder(
        "FD01-1",
        date(),
        company(),
        client(),
        NoteKind::Debit,
        "F001-1",
    )
    .reason("Aumento de valor")
    .add_item(item())
    .build()
    .unwrap();
    insta::assert_snapshot!("debit_note", debit.xml().unwrap());
}

#[test]
fn snapshots_summary_and_voided() {
    let summary = Summary {
        xml_id: "20261211-1".into(),
        generation_date: date(),
        summary_date: date(),
        currency: "PEN".into(),
        company: company(),
        details: vec![SummaryDetail {
            document_type: "03".into(),
            id: "B001-1".into(),
            customer_document_type: Some("1".into()),
            customer_document_number: Some("99999999".into()),
            customer_name: Some("CLIENTE SNAPSHOT".into()),
            status: "1".into(),
            total: dec!(118),
            taxable: dec!(100),
            igv: dec!(18),
            igv_percent: dec!(18),
            exonerated: dec!(0),
            unaffected: dec!(0),
            exported: dec!(0),
            free: dec!(0),
            free_taxed: dec!(0),
            free_exonerated: dec!(0),
            free_unaffected: dec!(0),
            free_exported: dec!(0),
            free_igv: dec!(0),
            isc: dec!(0),
            icbper: dec!(0),
            other_taxes: dec!(0),
            other_charges: dec!(0),
            reference: None,
        }],
    };
    insta::assert_snapshot!("summary", summary.xml().unwrap());

    let voided = Voided {
        xml_id: "20261211-1".into(),
        generation_date: date(),
        communication_date: date(),
        company: company(),
        details: vec![VoidedDetail {
            document_type: "01".into(),
            serie: "F001".into(),
            correlativo: 1,
            reason: "Error de prueba".into(),
        }],
    };
    insta::assert_snapshot!("voided", voided.xml().unwrap());
}
