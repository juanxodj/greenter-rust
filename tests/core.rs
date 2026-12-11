use chrono::NaiveDate;
use greenter::cdr::parse_cdr;
use greenter::{Client, Company, Document, Invoice, Item, Note, NoteKind};

#[test]
fn parses_accepted_cdr() {
    let cdr = parse_cdr(include_str!("fixtures/accepted_cdr.xml")).unwrap();
    assert!(cdr.is_accepted());
    assert_eq!(cdr.id.as_deref(), Some("F001-1"));
}

#[test]
fn generated_invoice_contains_reference_structure() {
    let (company, client) = parties();
    let invoice = Invoice::builder(
        "F001-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        company,
        client,
    )
    .add_item(item())
    .build()
    .unwrap();
    let generated = invoice.xml().unwrap();
    for node in [
        "<cbc:UBLVersionID>2.1</cbc:UBLVersionID>",
        "<cbc:CustomizationID>2.0</cbc:CustomizationID>",
        "<cbc:InvoiceTypeCode",
        "<cac:AccountingSupplierParty>",
        "<cac:AccountingCustomerParty>",
        "<cac:TaxTotal>",
        "<cac:LegalMonetaryTotal>",
        "<cac:InvoiceLine>",
    ] {
        assert!(generated.contains(node), "missing node {node}");
    }
    let fixture = include_str!("fixtures/invoice_structure.xml");
    assert!(fixture.contains("<cbc:UBLVersionID>2.1</cbc:UBLVersionID>"));
    assert!(fixture.contains("<cac:InvoiceLine/>"));
}

fn parties() -> (Company, Client) {
    (
        Company {
            ruc: "10703410001".into(),
            name: "EMISOR DEMO".into(),
            address: None,
        },
        Client {
            document_type: "6".into(),
            document_number: "20000000001".into(),
            name: "CLIENTE DEMO".into(),
            address: None,
        },
    )
}

fn item() -> Item {
    Item {
        description: "ITEM DEMO".into(),
        quantity: 1.0,
        unit_code: "NIU".into(),
        unit_price: 100.0,
        tax_percent: 18.0,
        tax_code: "10".into(),
    }
}

#[test]
fn generates_invoice_and_note_specific_ubl_lines() {
    let (company, client) = parties();
    let invoice = Invoice::builder(
        "F001-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        company.clone(),
        client.clone(),
    )
    .add_item(item())
    .build()
    .unwrap();
    let invoice_xml = invoice.xml().unwrap();
    assert!(invoice_xml.contains("<cac:InvoiceLine>"));
    assert!(invoice_xml.contains("<cbc:InvoicedQuantity"));
    assert_eq!(invoice.filename(), "10703410001-01-F001-1");

    let enriched = Invoice::builder(
        "F001-2",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .issue_time("10:30:00")
    .due_date(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap())
    .legend("1000", "LEYENDA DEMO & ESPECIAL")
    .observation("Observación <demo>")
    .add_item(item())
    .build()
    .unwrap();
    let enriched_xml = enriched.xml().unwrap();
    assert!(enriched_xml.contains("<cbc:IssueTime>10:30:00</cbc:IssueTime>"));
    assert!(enriched_xml.contains("<cbc:DueDate>2026-12-31</cbc:DueDate>"));
    assert!(enriched_xml.contains("LEYENDA DEMO &amp; ESPECIAL"));
    assert!(enriched_xml.contains("Observación &lt;demo&gt;"));

    let receipt = Invoice::builder(
        "B001-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .boleta()
    .add_item(item())
    .build()
    .unwrap();
    assert!(receipt.xml().unwrap().contains("<cbc:InvoiceTypeCode"));
    assert_eq!(receipt.filename(), "10703410001-03-B001-1");

    let note = Note::builder(
        "FC01-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        company,
        client,
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Anulacion de la operacion")
    .add_item(item())
    .build()
    .unwrap();
    let note_xml = note.xml().unwrap();
    assert!(note_xml.contains("<CreditNote "));
    assert!(note_xml.contains("<cac:CreditNoteLine>"));
    assert!(note_xml.contains("<cbc:CreditedQuantity"));
    assert_eq!(note.filename(), "10703410001-07-FC01-1");

    let debit = Note::builder(
        "FD01-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
        NoteKind::Debit,
        "F001-1",
    )
    .reason("Aumento de valor")
    .add_item(item())
    .build()
    .unwrap();
    let debit_xml = debit.xml().unwrap();
    assert!(debit_xml.contains("<DebitNote "));
    assert!(debit_xml.contains("<cac:DebitNoteLine>"));
    assert!(debit_xml.contains("<cbc:DebitedQuantity"));
    assert_eq!(debit.filename(), "10703410001-08-FD01-1");
}
