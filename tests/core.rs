use greenter::cdr::parse_cdr;
use greenter::{
    Agent, AllowanceCharge, Client, Company, CreditNoteReason, DebitNoteReason, DespatchReference,
    Detraccion, Document, DocumentReference, Invoice, InvoicePerception, InvoiceRetention, Item,
    Note, NoteKind, PaymentInstallment, PaymentMeans, PrepaidPayment, Summary, SummaryDetail,
    SummaryFree, TaxAffectation, Voided, VoidedDetail,
};
use rust_decimal_macros::dec;

#[test]
fn parses_accepted_cdr() {
    let cdr = parse_cdr(include_str!("fixtures/accepted_cdr.xml")).unwrap();
    assert!(cdr.is_accepted());
    assert_eq!(cdr.id.as_deref(), Some("F001-1"));
}

#[test]
fn generated_invoice_contains_reference_structure() {
    let (company, client) = parties();
    let invoice = Invoice::builder("F001-1", jiff::civil::date(2026, 12, 11), company, client)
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

#[test]
fn preserves_fractional_quantities_in_invoice_and_note_lines() {
    let mut detail = item();
    detail.quantity = dec!(1.125);
    detail.charges.clear();
    detail.discounts.clear();
    let date = jiff::civil::date(2026, 12, 11);
    let invoice = Invoice::builder("F001-12", date, parties().0, parties().1)
        .add_item(detail.clone())
        .build()
        .unwrap();
    let note = Note::builder(
        "FC01-12",
        date,
        parties().0,
        parties().1,
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Corrección")
    .add_item(detail)
    .build()
    .unwrap();
    assert!(invoice
        .xml()
        .unwrap()
        .contains("<cbc:InvoicedQuantity unitCode=\"NIU\">1.125</cbc:InvoicedQuantity>"));
    assert!(note
        .xml()
        .unwrap()
        .contains("<cbc:CreditedQuantity unitCode=\"NIU\">1.125</cbc:CreditedQuantity>"));
    let precise = Invoice::builder("F001-13", date, parties().0, parties().1)
        .add_item(Item {
            quantity: dec!(1.1234567890),
            charges: vec![],
            discounts: vec![],
            ..item()
        })
        .build()
        .unwrap();
    assert!(precise
        .xml()
        .unwrap()
        .contains("<cbc:InvoicedQuantity unitCode=\"NIU\">1.1234567890</cbc:InvoicedQuantity>"));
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
            commercial_name: None,
            address: None,
        },
    )
}

fn item() -> Item {
    Item {
        description: "ITEM DEMO".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: dec!(18),
        tax_affectation: TaxAffectation::Taxed,
        product_code: None,
        gtin: Some("7501234567890".into()),
        sunat_code: Some("10101504".into()),
        attributes: vec![greenter::ProductAttribute {
            name: "Color".into(),
            code: "CLR".into(),
            value: Some("Azul".into()),
            ..Default::default()
        }],
        charges: vec![AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(2),
            base_amount: dec!(100),
            factor: Some(dec!(0.02)),
        }],
        discounts: vec![AllowanceCharge {
            reason_code: "00".into(),
            amount: dec!(3),
            base_amount: dec!(100),
            factor: Some(dec!(0.03)),
        }],
        isc_amount: None,
        icbper_amount: None,
        other_tax_amount: None,
        cargo_transport: None,
    }
}

#[test]
fn builds_qr_payload_from_invoice_and_note() {
    let mut line = item();
    line.charges.clear();
    line.discounts.clear();
    let date = jiff::civil::date(2026, 12, 11);
    let invoice = Invoice::builder("F001-1", date, parties().0, parties().1)
        .add_item(line.clone())
        .build()
        .unwrap();
    assert_eq!(
        invoice.qr_string("abc==").unwrap(),
        "10703410001|01|F001|1|18.00|118.00|2026-12-11|6|20000000001|abc=="
    );
    assert_eq!(invoice.total().unwrap(), dec!(118));
    let legend = invoice.legend_1000().unwrap();
    assert_eq!(legend.code, "1000");
    assert_eq!(legend.value, "SON CIENTO DIECIOCHO CON 00/100 SOLES");

    let note = Note::builder(
        "FC01-1",
        date,
        parties().0,
        parties().1,
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Corrección")
    .add_item(line)
    .build()
    .unwrap();
    assert!(note
        .qr_string("hash")
        .unwrap()
        .starts_with("10703410001|07|FC01|1|18.00|118.00|2026-12-11|6|20000000001|hash"));
}

#[test]
fn generates_invoice_and_note_specific_ubl_lines() {
    let (company, client) = parties();
    let invoice = Invoice::builder(
        "F001-1",
        jiff::civil::date(2026, 12, 11),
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
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .issue_time("10:30:00")
    .due_date(jiff::civil::date(2026, 12, 31))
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
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .discount(AllowanceCharge {
        reason_code: "00".into(),
        amount: dec!(10),
        base_amount: dec!(100),
        factor: Some(dec!(0.10)),
    })
    .charge(AllowanceCharge {
        reason_code: "50".into(),
        amount: dec!(5),
        base_amount: dec!(100),
        factor: Some(dec!(0.05)),
    })
    .installment(PaymentInstallment {
        amount: dec!(91.82),
        due_date: Some(jiff::civil::date(2027, 1, 15)),
        currency: None,
    })
    .prepaid_payment(PrepaidPayment {
        document_id: "ANT-1".into(),
        document_type: "02".into(),
        amount: dec!(20),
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
    assert!(commercial_xml.contains("<cbc:ID>ANT-1</cbc:ID><cbc:DocumentTypeCode>02</cbc:DocumentTypeCode><cbc:DocumentStatusCode>1</cbc:DocumentStatusCode><cac:IssuerParty><cac:PartyIdentification><cbc:ID schemeID=\"6\">10703410001</cbc:ID>"));
    assert!(commercial_xml.contains("<cbc:PaymentMeansID>Cuota001</cbc:PaymentMeansID>"));
    assert!(commercial_xml.contains("<cac:PrepaidPayment>"));
    assert!(commercial_xml.contains("<cbc:ID>OC-123</cbc:ID>"));
    assert!(commercial_xml.contains("<cbc:AllowanceTotalAmount"));

    let advanced = Invoice::builder(
        "F001-4",
        jiff::civil::date(2026, 12, 11),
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
        percent: dec!(12),
        amount: dec!(12),
    })
    .perception(InvoicePerception {
        regime_code: "01".into(),
        percent: dec!(2),
        base_amount: dec!(100),
        amount: dec!(2),
        total_amount: dec!(120),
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
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .retention(InvoiceRetention {
        regime_code: "01".into(),
        percent: dec!(3),
        base_amount: dec!(100),
        amount: dec!(3),
    })
    .add_item(item())
    .build()
    .unwrap();
    let retained_xml = retained.xml().unwrap();
    assert!(retained_xml.contains("<cbc:ID>Retencion</cbc:ID>"));

    let mut taxed_item = item();
    taxed_item.isc_amount = Some(dec!(4));
    taxed_item.icbper_amount = Some(dec!(1));
    taxed_item.other_tax_amount = Some(dec!(0.5));
    let other_taxes = Invoice::builder(
        "F001-7",
        jiff::civil::date(2026, 12, 11),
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
        jiff::civil::date(2026, 12, 11),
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
        urbanization: None,
        country_subdivision: None,
        district: None,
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
        jiff::civil::date(2026, 12, 11),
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
        jiff::civil::date(2026, 12, 11),
        company,
        client,
        NoteKind::Credit,
        "F001-1",
    )
    .credit_reason(
        CreditNoteReason::AnnullingForTaxIdError,
        "Anulacion por error en el RUC",
    )
    .add_item(item())
    .build()
    .unwrap();
    let note_xml = note.xml().unwrap();
    assert!(note_xml.contains("<CreditNote "));
    assert!(note_xml.contains("<cac:CreditNoteLine>"));
    assert!(note_xml.contains("<cbc:CreditedQuantity"));
    assert!(note_xml.contains("<cbc:ResponseCode>02</cbc:ResponseCode>"));
    assert!(note_xml.ends_with("</CreditNote>"));
    assert_eq!(note.filename(), "10703410001-07-FC01-1");

    let debit = Note::builder(
        "FD01-1",
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
        NoteKind::Debit,
        "F001-1",
    )
    .debit_reason(DebitNoteReason::ValueIncrease, "Aumento de valor")
    .add_item(item())
    .build()
    .unwrap();
    let debit_xml = debit.xml().unwrap();
    assert!(debit_xml.contains("<DebitNote "));
    assert!(debit_xml.contains("<cac:DebitNoteLine>"));
    assert!(debit_xml.contains("<cbc:DebitedQuantity"));
    assert!(debit_xml.contains("<cbc:ResponseCode>02</cbc:ResponseCode>"));
    assert!(debit_xml.ends_with("</DebitNote>"));
    assert_eq!(debit.filename(), "10703410001-08-FD01-1");
}

#[test]
fn rounds_each_line_before_summing_totals() {
    let (company, client) = parties();
    let first = Item {
        quantity: dec!(3),
        unit_price: dec!(0.333),
        charges: vec![],
        discounts: vec![],
        ..item()
    };
    let second = Item {
        quantity: dec!(3),
        unit_price: dec!(0.333),
        charges: vec![],
        discounts: vec![],
        ..item()
    };
    let invoice = Invoice::builder("F001-8", jiff::civil::date(2026, 12, 11), company, client)
        .add_item(first)
        .add_item(second)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(
        xml.contains("<cbc:LineExtensionAmount currencyID=\"PEN\">2.00</cbc:LineExtensionAmount>")
    );
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">2.36</cbc:TaxInclusiveAmount>")
    );
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">2.36</cbc:PayableAmount>"));
}

#[test]
fn rounds_half_cent_away_from_zero_in_monetary_totals() {
    let invoice = Invoice::builder(
        "F001-9",
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .add_item(Item {
        unit_price: dec!(0.125),
        tax_percent: dec!(0),
        tax_affectation: TaxAffectation::Exonerated,
        charges: vec![],
        discounts: vec![],
        ..item()
    })
    .build()
    .unwrap();
    let xml = invoice.xml().unwrap();
    assert!(
        xml.contains("<cbc:LineExtensionAmount currencyID=\"PEN\">0.13</cbc:LineExtensionAmount>")
    );
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">0.13</cbc:PayableAmount>"));
}

#[test]
fn payable_and_contado_include_adjustments_and_other_taxes() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    taxed.isc_amount = Some(dec!(4));
    taxed.icbper_amount = Some(dec!(1));
    taxed.other_tax_amount = Some(dec!(0.5));
    let invoice = Invoice::builder("F001-9", jiff::civil::date(2026, 12, 11), company, client)
        .charge(AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .discount(AllowanceCharge {
            reason_code: "00".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .prepaid_payment(PrepaidPayment {
            document_id: "ANT-1".into(),
            document_type: "02".into(),
            amount: dec!(20),
        })
        .add_item(taxed)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxAmount currencyID=\"PEN\">23.50</cbc:TaxAmount>"));
    assert!(xml.contains("<cbc:PaymentMeansID>Contado</cbc:PaymentMeansID><cbc:Amount currencyID=\"PEN\">98.50</cbc:Amount>"));
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">98.50</cbc:PayableAmount>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">23.50</cbc:TaxAmount>"));
}

#[test]
fn global_discount_affecting_base_recalculates_igv_and_totals() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    let invoice = Invoice::builder("F001-11", jiff::civil::date(2026, 12, 11), company, client)
        .discount(AllowanceCharge {
            reason_code: "02".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .charge(AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .prepaid_payment(PrepaidPayment {
            document_id: "ANT-2".into(),
            document_type: "02".into(),
            amount: dec!(20),
        })
        .add_item(taxed)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">90.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
    assert!(
        xml.contains("<cbc:LineExtensionAmount currencyID=\"PEN\">90.00</cbc:LineExtensionAmount>")
    );
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">106.20</cbc:TaxInclusiveAmount>")
    );
    assert!(xml.contains("<cbc:ChargeTotalAmount currencyID=\"PEN\">5.00</cbc:ChargeTotalAmount>"));
    assert!(xml.contains("<cbc:PrepaidAmount currencyID=\"PEN\">20.00</cbc:PrepaidAmount>"));
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">91.20</cbc:PayableAmount>"));
    assert!(xml.contains("<cbc:PaymentMeansID>Contado</cbc:PaymentMeansID><cbc:Amount currencyID=\"PEN\">91.20</cbc:Amount>"));
    assert!(!xml.contains("<cbc:AllowanceTotalAmount"));

    #[cfg(feature = "xsd")]
    if let Ok(directory) = std::env::var("GREENTER_UBL_XSD_DIR") {
        let xml = xml.replace(
            "<ext:ExtensionContent/>",
            "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
        );
        greenter::validation::validate_xsd(
            &xml,
            &format!("{directory}/maindoc/UBL-Invoice-2.1.xsd"),
        )
        .unwrap();
    } else {
        eprintln!("skipping UBL 2.1 XSD validation: GREENTER_UBL_XSD_DIR is not set");
    }
}

#[test]
fn global_charge_affecting_base_recalculates_igv_and_totals() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    let invoice = Invoice::builder("F001-12", jiff::civil::date(2026, 12, 11), company, client)
        .charge(AllowanceCharge {
            reason_code: "49".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .discount(AllowanceCharge {
            reason_code: "03".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .add_item(taxed)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">110.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">19.80</cbc:TaxAmount>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">19.80</cbc:TaxAmount>"));
    assert!(xml
        .contains("<cbc:LineExtensionAmount currencyID=\"PEN\">110.00</cbc:LineExtensionAmount>"));
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">129.80</cbc:TaxInclusiveAmount>")
    );
    assert!(xml
        .contains("<cbc:AllowanceTotalAmount currencyID=\"PEN\">5.00</cbc:AllowanceTotalAmount>"));
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">124.80</cbc:PayableAmount>"));
    assert!(!xml.contains("<cbc:ChargeTotalAmount"));
}

#[test]
fn rejects_global_discount_larger_than_taxed_base() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    let invoice = Invoice::builder("F001-13", jiff::civil::date(2026, 12, 11), company, client)
        .discount(AllowanceCharge {
            reason_code: "02".into(),
            amount: dec!(150),
            base_amount: dec!(100),
            factor: None,
        })
        .add_item(taxed)
        .build()
        .unwrap();

    assert!(invoice.xml().is_err());
}

#[test]
fn global_base_discount_only_adjusts_taxed_operations() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    let mut exonerated = taxed.clone();
    exonerated.tax_affectation = TaxAffectation::Exonerated;
    exonerated.tax_percent = dec!(0);

    let invoice = Invoice::builder("F001-14", jiff::civil::date(2026, 12, 11), company, client)
        .discount(AllowanceCharge {
            reason_code: "02".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .add_item(taxed)
        .add_item(exonerated)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">90.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">0.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>E</cbc:ID>"));
    assert!(xml
        .contains("<cbc:LineExtensionAmount currencyID=\"PEN\">190.00</cbc:LineExtensionAmount>"));
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">206.20</cbc:TaxInclusiveAmount>")
    );
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">206.20</cbc:PayableAmount>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
}

#[test]
fn global_base_charge_only_adjusts_taxed_operations() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();
    let mut unaffected = taxed.clone();
    unaffected.tax_affectation = TaxAffectation::Unaffected;
    unaffected.tax_percent = dec!(0);

    let invoice = Invoice::builder("F001-15", jiff::civil::date(2026, 12, 11), company, client)
        .charge(AllowanceCharge {
            reason_code: "49".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .add_item(taxed)
        .add_item(unaffected)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">110.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">19.80</cbc:TaxAmount>"));
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">0.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>O</cbc:ID>"));
    assert!(xml
        .contains("<cbc:LineExtensionAmount currencyID=\"PEN\">210.00</cbc:LineExtensionAmount>"));
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">229.80</cbc:TaxInclusiveAmount>")
    );
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">229.80</cbc:PayableAmount>"));
}

#[test]
fn global_advance_discount_reduces_base_and_prepaid_amount() {
    let (company, client) = parties();
    let mut taxed = item();
    taxed.charges.clear();
    taxed.discounts.clear();

    let invoice = Invoice::builder("F001-16", jiff::civil::date(2026, 12, 11), company, client)
        .discount(AllowanceCharge {
            reason_code: "04".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .prepaid_payment(PrepaidPayment {
            document_id: "F001-16".into(),
            document_type: "02".into(),
            amount: dec!(11.80),
        })
        .add_item(taxed)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:TaxableAmount currencyID=\"PEN\">90.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
    assert!(xml
        .contains("<cbc:LineExtensionAmount currencyID=\"PEN\">100.00</cbc:LineExtensionAmount>"));
    assert!(
        xml.contains("<cbc:TaxInclusiveAmount currencyID=\"PEN\">118.00</cbc:TaxInclusiveAmount>")
    );
    assert!(xml.contains("<cbc:PrepaidAmount currencyID=\"PEN\">11.80</cbc:PrepaidAmount>"));
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">106.20</cbc:PayableAmount>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">16.20</cbc:TaxAmount>"));
    assert!(!xml.contains("<cbc:AllowanceTotalAmount"));
}

#[test]
fn emits_tax_affectation_per_line_and_global_subtotals() {
    let (company, client) = parties();
    let mut base = item();
    base.charges.clear();
    base.discounts.clear();
    let mut exonerated = base.clone();
    exonerated.tax_affectation = TaxAffectation::Exonerated;
    let mut unaffected = base.clone();
    unaffected.tax_affectation = TaxAffectation::Unaffected;
    let mut exported = base.clone();
    exported.tax_affectation = TaxAffectation::Export;
    let mut free = base.clone();
    free.tax_affectation = TaxAffectation::ExoneratedFree;

    let invoice = Invoice::builder("F001-10", jiff::civil::date(2026, 12, 11), company, client)
        .add_item(base)
        .add_item(exonerated)
        .add_item(unaffected)
        .add_item(exported)
        .add_item(free)
        .build()
        .unwrap();

    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:ID>E</cbc:ID><cbc:Percent>0.00</cbc:Percent><cbc:TaxExemptionReasonCode>20</cbc:TaxExemptionReasonCode>"));
    assert!(xml.contains("<cbc:ID>O</cbc:ID><cbc:Percent>0.00</cbc:Percent><cbc:TaxExemptionReasonCode>30</cbc:TaxExemptionReasonCode>"));
    assert!(xml.contains("<cbc:ID>G</cbc:ID><cbc:Percent>0.00</cbc:Percent><cbc:TaxExemptionReasonCode>40</cbc:TaxExemptionReasonCode>"));
    assert!(xml.contains("<cbc:ID>Z</cbc:ID><cbc:Percent>0.00</cbc:Percent><cbc:TaxExemptionReasonCode>21</cbc:TaxExemptionReasonCode>"));
    assert!(xml.contains("<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"PEN\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">18.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cac:TaxScheme>"));
    assert!(xml.contains("<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"PEN\">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">0.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>E</cbc:ID><cac:TaxScheme>"));
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">18.00</cbc:TaxAmount>"));
    for scheme in [
        "<cbc:ID>9997</cbc:ID><cbc:Name>EXO</cbc:Name><cbc:TaxTypeCode>VAT</cbc:TaxTypeCode>",
        "<cbc:ID>9998</cbc:ID><cbc:Name>INA</cbc:Name><cbc:TaxTypeCode>FRE</cbc:TaxTypeCode>",
        "<cbc:ID>9995</cbc:ID><cbc:Name>EXP</cbc:Name><cbc:TaxTypeCode>FRE</cbc:TaxTypeCode>",
        "<cbc:ID>9996</cbc:ID><cbc:Name>GRA</cbc:Name><cbc:TaxTypeCode>FRE</cbc:TaxTypeCode>",
    ] {
        assert!(
            xml.matches(scheme).count() >= 2,
            "missing line and global {scheme}"
        );
    }
}

#[test]
fn free_lines_do_not_increase_payable_amount() {
    let mut free_taxed = item();
    free_taxed.tax_affectation = TaxAffectation::TaxedPrize;
    free_taxed.charges.clear();
    free_taxed.discounts.clear();
    let mut free_unaffected = free_taxed.clone();
    free_unaffected.tax_affectation = TaxAffectation::UnaffectedFree;
    let invoice = Invoice::builder(
        "F001-11",
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .add_item(free_taxed)
    .add_item(free_unaffected)
    .build()
    .unwrap();
    let xml = invoice.xml().unwrap();
    assert!(xml.contains("<cbc:PayableAmount currencyID=\"PEN\">0.00</cbc:PayableAmount>"));
    assert!(
        xml.contains("<cbc:LineExtensionAmount currencyID=\"PEN\">0.00</cbc:LineExtensionAmount>")
    );
    assert!(xml.contains("<cbc:PriceTypeCode>02</cbc:PriceTypeCode>"));
    assert!(xml.contains(
        "<cbc:PriceAmount currencyID=\"PEN\">100.00</cbc:PriceAmount><cbc:PriceTypeCode>02</cbc:PriceTypeCode>"
    ));
    assert!(xml.contains(
        "<cbc:TaxAmount currencyID=\"PEN\">18.00</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"PEN\">100.00"
    ));
    assert!(xml.contains(
        "<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">0.00</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"PEN\">200.00</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"PEN\">18.00</cbc:TaxAmount>"
    ));
    assert_eq!(
        xml.matches("<cbc:ID>9996</cbc:ID>").count(),
        5,
        "each free line reports 9996 twice and the header only once"
    );
    assert!(xml.contains(
        "<cac:Price><cbc:PriceAmount currencyID=\"PEN\">0.00</cbc:PriceAmount></cac:Price>"
    ));
}

#[test]
fn accepts_alphanumeric_series_for_notes_on_receipts() {
    let date = jiff::civil::date(2026, 12, 11);
    for id in ["B001-1", "BC01-2"] {
        Note::builder(
            id,
            date,
            parties().0,
            parties().1,
            NoteKind::Credit,
            "B001-1",
        )
        .reference_type("03")
        .reason("Corrección")
        .add_item(item())
        .build()
        .unwrap();
    }
    assert!(Note::builder(
        "FC01-1",
        date,
        parties().0,
        parties().1,
        NoteKind::Credit,
        "B001-1"
    )
    .reference_type("03")
    .reason("Corrección")
    .add_item(item())
    .build()
    .is_err());
    Invoice::builder("FA01-1", date, parties().0, parties().1)
        .add_item(item())
        .build()
        .unwrap();
}

#[test]
fn ubl_references_and_advance_payments_follow_schema_order() {
    let invoice = Invoice::builder(
        "F001-12",
        jiff::civil::date(2026, 12, 11),
        parties().0,
        parties().1,
    )
    .order_reference("OC-1")
    .despatch(DespatchReference {
        id: "T001-1".into(),
        document_type: "09".into(),
    })
    .reference(DocumentReference {
        id: "DOC-1".into(),
        document_type: "8011".into(),
    })
    .prepaid_payment(PrepaidPayment {
        document_id: "ANT-1".into(),
        document_type: "02".into(),
        amount: dec!(10),
    })
    .add_item(item())
    .build()
    .unwrap();
    let xml = invoice.xml().unwrap();
    let positions = [
        "<cac:OrderReference>",
        "<cac:DespatchDocumentReference>",
        "<cac:AdditionalDocumentReference>",
        "<cac:AccountingSupplierParty>",
        "<cac:PaymentTerms>",
        "<cac:PrepaidPayment>",
        "<cac:TaxTotal>",
    ];
    for pair in positions.windows(2) {
        assert!(
            xml.find(pair[0]).unwrap() < xml.find(pair[1]).unwrap(),
            "{} before {}",
            pair[0],
            pair[1]
        );
    }
}

#[cfg(feature = "xsd")]
#[test]
fn validates_advanced_documents_against_external_ubl_schemas() {
    let Ok(directory) = std::env::var("GREENTER_UBL_XSD_DIR") else {
        eprintln!("skipping advanced UBL XSD validation: GREENTER_UBL_XSD_DIR is not set");
        return;
    };
    let date = jiff::civil::date(2026, 12, 11);
    let invoice = Invoice::builder("F001-20", date, parties().0, parties().1)
        .order_reference("OC-1")
        .despatch(DespatchReference {
            id: "T001-1".into(),
            document_type: "09".into(),
        })
        .reference(DocumentReference {
            id: "DOC-1".into(),
            document_type: "8011".into(),
        })
        .prepaid_payment(PrepaidPayment {
            document_id: "ANT-1".into(),
            document_type: "02".into(),
            amount: dec!(10),
        })
        .delivery_address(greenter::Address {
            ubigeo: Some("150101".into()),
            street: "AV. DEMO 1".into(),
            city: None,
            urbanization: None,
            country_subdivision: None,
            district: None,
            country: "PE".into(),
        })
        .incoterm("FOB")
        .sales_agent(Agent {
            document_type: "6".into(),
            document_number: "20000000001".into(),
        })
        .add_item(item())
        .build()
        .unwrap();
    let note = Note::builder(
        "BC01-2",
        date,
        parties().0,
        parties().1,
        NoteKind::Credit,
        "B001-1",
    )
    .reference_type("03")
    .reason("Corrección")
    .reference(DocumentReference {
        id: "DOC-1".into(),
        document_type: "8011".into(),
    })
    .add_item(item())
    .build()
    .unwrap();
    let debit = Note::builder(
        "FD01-3",
        date,
        parties().0,
        parties().1,
        NoteKind::Debit,
        "F001-1",
    )
    .reason("Aumento")
    .add_item(item())
    .build()
    .unwrap();
    let mut free = item();
    free.charges.clear();
    free.discounts.clear();
    free.tax_affectation = TaxAffectation::TaxedPrize;
    let free_invoice = Invoice::builder("F001-21", date, parties().0, parties().1)
        .add_item(free)
        .build()
        .unwrap();
    let exonerated_invoice = Invoice::builder("F001-22", date, parties().0, parties().1)
        .add_item(Item {
            tax_affectation: TaxAffectation::Exonerated,
            ..item()
        })
        .build()
        .unwrap();
    let unaffected_invoice = Invoice::builder("F001-23", date, parties().0, parties().1)
        .add_item(Item {
            tax_affectation: TaxAffectation::Unaffected,
            ..item()
        })
        .build()
        .unwrap();
    let fractional_invoice = Invoice::builder("F001-24", date, parties().0, parties().1)
        .add_item(Item {
            quantity: dec!(1.125),
            ..item()
        })
        .build()
        .unwrap();
    for (name, xml) in [
        ("Invoice", invoice.xml().unwrap()),
        ("Invoice", free_invoice.xml().unwrap()),
        ("Invoice", exonerated_invoice.xml().unwrap()),
        ("Invoice", unaffected_invoice.xml().unwrap()),
        ("Invoice", fractional_invoice.xml().unwrap()),
        ("CreditNote", note.xml().unwrap()),
        ("DebitNote", debit.xml().unwrap()),
    ] {
        // Unsigned documents contain an empty ExtensionContent; use an inert child
        // to satisfy UBL's required extension payload without a test certificate.
        let xml = xml.replace(
            "<ext:ExtensionContent/>",
            "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
        );
        let schema = format!("{directory}/maindoc/UBL-{name}-2.1.xsd");
        greenter::validation::validate_xsd(&xml, &schema).unwrap();
    }
}

#[test]
fn generates_summary_and_voided_documents() {
    let company = parties().0;
    let summary = Summary {
        xml_id: "20261211-1".into(),
        generation_date: jiff::civil::date(2026, 12, 11),
        summary_date: jiff::civil::date(2026, 12, 11),
        currency: "PEN".into(),
        company: company.clone(),
        details: vec![SummaryDetail {
            document_type: "03".into(),
            id: "B001-1".into(),
            customer_document_type: Some("1".into()),
            customer_document_number: Some("99999999".into()),
            customer_name: Some("CLIENTE".into()),
            status: "1".into(),
            total: dec!(118),
            taxable: dec!(100),
            igv: dec!(18),
            igv_percent: dec!(18),
            exonerated: dec!(0),
            unaffected: dec!(0),
            exported: dec!(0),
            free: SummaryFree::default(),
            isc: dec!(0),
            icbper: dec!(0),
            other_taxes: dec!(0),
            other_charges: dec!(0),
            reference: None,
        }],
    };
    let summary_xml = summary.xml().unwrap();
    assert!(summary_xml.starts_with("<?xml version=\"1.0\""));
    assert!(summary_xml.contains("<SummaryDocuments "));
    assert!(summary_xml.contains("<sac:SummaryDocumentsLine>"));
    assert!(summary_xml.contains("<cbc:DocumentTypeCode>03</cbc:DocumentTypeCode>"));
    assert_eq!(summary.filename(), "10703410001-RC-20261211-1");

    let voided = Voided {
        xml_id: "20261211-1".into(),
        generation_date: jiff::civil::date(2026, 12, 11),
        communication_date: jiff::civil::date(2026, 12, 11),
        company,
        details: vec![VoidedDetail {
            document_type: "01".into(),
            serie: "F001".into(),
            correlativo: 1,
            reason: "Error de prueba".into(),
        }],
    };
    let voided_xml = voided.xml().unwrap();
    assert!(voided_xml.contains("<VoidedDocuments "));
    assert!(voided_xml.contains("<sac:VoidedDocumentsLine>"));
    assert!(voided_xml.contains("<sac:DocumentSerialID>F001</sac:DocumentSerialID>"));
    assert_eq!(voided.filename(), "10703410001-RA-20261211-1");
}

#[test]
fn summary_emits_all_payments_taxes_and_note_reference() {
    let detail = SummaryDetail {
        document_type: "07".into(),
        id: "BC01-2".into(),
        customer_document_type: Some("1".into()),
        customer_document_number: Some("99999999".into()),
        customer_name: None,
        status: "1".into(),
        total: dec!(143.50),
        taxable: dec!(100),
        igv: dec!(18),
        igv_percent: dec!(18),
        exonerated: dec!(10),
        unaffected: dec!(5),
        exported: dec!(2),
        free: SummaryFree {
            taxed: dec!(20),
            ..SummaryFree::default()
        },
        isc: dec!(3),
        icbper: dec!(1),
        other_taxes: dec!(0.50),
        other_charges: dec!(4),
        reference: Some(DocumentReference {
            id: "B001-1".into(),
            document_type: "03".into(),
        }),
    };
    let summary = Summary {
        xml_id: "20261211-3".into(),
        generation_date: jiff::civil::date(2026, 12, 12),
        summary_date: jiff::civil::date(2026, 12, 11),
        currency: "PEN".into(),
        company: parties().0,
        details: vec![detail.clone()],
    };
    let xml = summary.xml().unwrap();
    assert!(xml.contains("<cbc:ReferenceDate>2026-12-11</cbc:ReferenceDate><cbc:IssueDate>2026-12-12</cbc:IssueDate>"));
    let reference = xml.find("<cac:BillingReference>").unwrap();
    assert!(reference < xml.find("<cac:Status>").unwrap());
    assert!(xml.contains("<cbc:ID>B001-1</cbc:ID><cbc:DocumentTypeCode>03</cbc:DocumentTypeCode>"));
    for (code, amount) in [
        ("01", "100.00"),
        ("02", "10.00"),
        ("03", "5.00"),
        ("04", "2.00"),
        ("06", "20.00"),
    ] {
        assert!(xml.contains(&format!("<cbc:PaidAmount currencyID=\"PEN\">{amount}</cbc:PaidAmount><cbc:InstructionID>{code}</cbc:InstructionID>")));
    }
    assert!(!xml.contains("<cbc:InstructionID>05</cbc:InstructionID>"));
    for code in ["1000", "2000", "7152", "9999", "9996"] {
        assert!(xml.contains(&format!("<cbc:ID>{code}</cbc:ID>")));
    }
    assert!(xml.contains("<cac:TaxTotal><cbc:TaxAmount currencyID=\"PEN\">3.60</cbc:TaxAmount>"));
    assert!(xml.find("<cac:AllowanceCharge>").unwrap() < xml.find("<cac:TaxTotal>").unwrap());

    let mut legacy = detail.clone();
    legacy.free = SummaryFree {
        combined: dec!(20),
        ..SummaryFree::default()
    };
    assert!(Summary {
        details: vec![legacy.clone()],
        ..summary.clone()
    }
    .xml()
    .unwrap()
    .contains("<cbc:InstructionID>05</cbc:InstructionID>"));

    legacy.free.taxed = dec!(1);
    assert!(Summary {
        details: vec![legacy],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail.clone();
    invalid.reference = None;
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail.clone();
    invalid.reference = Some(DocumentReference {
        id: "F001-1".into(),
        document_type: "01".into(),
    });
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail.clone();
    invalid.status = "9".into();
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail.clone();
    invalid.id = "F001-1".into();
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail.clone();
    invalid.total = dec!(1);
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    let mut invalid = detail;
    invalid.free = SummaryFree {
        igv: dec!(1),
        ..SummaryFree::default()
    };
    assert!(Summary {
        details: vec![invalid],
        ..summary.clone()
    }
    .xml()
    .is_err());

    #[cfg(feature = "xsd")]
    if let Ok(directory) = std::env::var("GREENTER_SUNAT_20_XSD_DIR") {
        let xml = xml.replace(
            "<ext:ExtensionContent/>",
            "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
        );
        greenter::validation::validate_xsd(
            &xml,
            &format!("{directory}/maindoc/UBLPE-SummaryDocuments-1.0.xsd"),
        )
        .unwrap();
    } else {
        eprintln!("skipping SUNAT 2.0 XSD validation: GREENTER_SUNAT_20_XSD_DIR is not set");
    }
}
