use chrono::NaiveDate;
use greenter::cdr::parse_cdr;
use greenter::{
    Agent, AllowanceCharge, Client, Company, DespatchReference, Detraccion, Document,
    DocumentReference, Invoice, Item, Note, NoteKind, PaymentInstallment, PaymentMeans, Perception,
    PrepaidPayment, Retention,
};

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
            commercial_name: None,
            telephone: None,
            email: None,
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
        product_code: None,
        gtin: Some("7501234567890".into()),
        sunat_code: Some("10101504".into()),
        attributes: vec![greenter::ProductAttribute {
            name: "Color".into(),
            code: "CLR".into(),
            value: Some("Azul".into()),
        }],
        charges: vec![AllowanceCharge {
            reason_code: "50".into(),
            amount: 2.0,
            base_amount: 100.0,
            factor: Some(0.02),
        }],
        discounts: vec![AllowanceCharge {
            reason_code: "00".into(),
            amount: 3.0,
            base_amount: 100.0,
            factor: Some(0.03),
        }],
        isc_amount: None,
        icbper_amount: None,
        other_tax_amount: None,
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
    assert!(invoice_xml.contains("<cac:StandardItemIdentification>"));
    assert!(invoice_xml.contains("<cac:AdditionalItemProperty>"));
    assert!(invoice_xml.contains("<cbc:ChargeIndicator>false</cbc:ChargeIndicator>"));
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

    let commercial = Invoice::builder(
        "F001-3",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .discount(AllowanceCharge {
        reason_code: "00".into(),
        amount: 10.0,
        base_amount: 100.0,
        factor: Some(0.10),
    })
    .charge(AllowanceCharge {
        reason_code: "50".into(),
        amount: 5.0,
        base_amount: 100.0,
        factor: Some(0.05),
    })
    .installment(PaymentInstallment {
        amount: 113.0,
        due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()),
        currency: None,
    })
    .prepaid_payment(PrepaidPayment {
        document_id: "ANT-1".into(),
        document_type: "02".into(),
        amount: 20.0,
    })
    .reference(DocumentReference {
        id: "OC-123".into(),
        document_type: "8011".into(),
    })
    .add_item(item())
    .build()
    .unwrap();
    let commercial_xml = commercial.xml().unwrap();
    assert!(commercial_xml.contains("<cbc:ChargeIndicator>false</cbc:ChargeIndicator>"));
    assert!(commercial_xml.contains("<cbc:ChargeIndicator>true</cbc:ChargeIndicator>"));
    assert!(commercial_xml.contains("<cbc:PaymentMeansID>Cuota001</cbc:PaymentMeansID>"));
    assert!(commercial_xml.contains("<cac:PrepaidPayment>"));
    assert!(commercial_xml.contains("<cbc:ID>OC-123</cbc:ID>"));
    assert!(commercial_xml.contains("<cbc:AllowanceTotalAmount"));

    let advanced = Invoice::builder(
        "F001-4",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .order_reference("OC-456")
    .despatch(DespatchReference {
        id: "T001-99".into(),
        document_type: "09".into(),
    })
    .payment_means(PaymentMeans {
        code: "001".into(),
        authorization: Some("OP-77".into()),
    })
    .detraccion(Detraccion {
        payment_code: "001".into(),
        bank_account: "0001234567".into(),
        good_service_code: "037".into(),
        percent: 12.0,
        amount: 12.0,
    })
    .perception(Perception {
        regime_code: "01".into(),
        percent: 2.0,
        base_amount: 100.0,
        amount: 2.0,
        total_amount: 120.0,
    })
    .add_item(item())
    .build()
    .unwrap();
    let advanced_xml = advanced.xml().unwrap();
    assert!(advanced_xml.contains("<cac:OrderReference>"));
    assert!(advanced_xml.contains("<cac:DespatchDocumentReference>"));
    assert!(advanced_xml.contains("<cbc:PaymentMeansCode>001</cbc:PaymentMeansCode>"));
    assert!(advanced_xml.contains("<cbc:ID>Detraccion</cbc:ID>"));
    assert!(advanced_xml.contains("<cbc:ID>Percepcion</cbc:ID>"));

    let retained = Invoice::builder(
        "F001-5",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .retention(Retention {
        regime_code: "01".into(),
        percent: 3.0,
        base_amount: 100.0,
        amount: 3.0,
    })
    .add_item(item())
    .build()
    .unwrap();
    let retained_xml = retained.xml().unwrap();
    assert!(retained_xml.contains("<cbc:ID>Retencion</cbc:ID>"));

    let mut taxed_item = item();
    taxed_item.isc_amount = Some(4.0);
    taxed_item.icbper_amount = Some(1.0);
    taxed_item.other_tax_amount = Some(0.5);
    let other_taxes = Invoice::builder(
        "F001-7",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        parties().0,
        parties().1,
    )
    .add_item(taxed_item)
    .build()
    .unwrap();
    let other_taxes_xml = other_taxes.xml().unwrap();
    assert!(other_taxes_xml.contains("<cbc:ID>2000</cbc:ID>"));
    assert!(other_taxes_xml.contains("<cbc:ID>7152</cbc:ID>"));
    assert!(other_taxes_xml.contains("<cbc:ID>9999</cbc:ID>"));

    let extended = Invoice::builder(
        "F001-6",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        Company {
            ruc: "10703410001".into(),
            name: "EMISOR DEMO".into(),
            commercial_name: Some("MARCA DEMO".into()),
            telephone: Some("999999999".into()),
            email: Some("demo@example.com".into()),
            address: None,
        },
        parties().1,
    )
    .delivery_address(greenter::Address {
        ubigeo: Some("150101".into()),
        street: "AV. DESTINO 123".into(),
        city: None,
        country_subdivision: None,
        country: "PE".into(),
    })
    .incoterm("FOB")
    .sales_agent(Agent {
        document_type: "1".into(),
        document_number: "12345678".into(),
    })
    .add_item(item())
    .build()
    .unwrap();
    let extended_xml = extended.xml().unwrap();
    assert!(extended_xml.contains("MARCA DEMO"));
    assert!(extended_xml.contains("<cbc:Telephone>999999999</cbc:Telephone>"));
    assert!(extended_xml.contains("<cac:Delivery>"));
    assert!(extended_xml.contains("<cac:DeliveryTerms>"));
    assert!(extended_xml.contains("<cac:AgentParty>"));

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
