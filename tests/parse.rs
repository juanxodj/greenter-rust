use greenter::{
    dec, Client, Company, CreditNoteReason, DespatchReference, Detraccion, Document,
    DocumentReference, Invoice, Item, Note, NoteKind, ParsedDocument, PaymentInstallment,
    PaymentMeans, PaymentMethod, PrepaidPayment, Summary, SummaryDetail, SummaryFree,
    TaxAffectation, Voided, VoidedDetail,
};

fn company() -> Company {
    Company {
        ruc: "10703410001".into(),
        name: "EMISOR DEMO".into(),
        commercial_name: Some("EMISOR".into()),
        telephone: Some("999999999".into()),
        email: Some("emisor@example.com".into()),
        address: Some(greenter::Address {
            ubigeo: Some("150101".into()),
            street: "AV. DEMO 123".into(),
            city: Some("LIMA".into()),
            urbanization: None,
            country_subdivision: Some("LIMA".into()),
            district: None,
            country: "PE".into(),
        }),
    }
}

fn client() -> Client {
    Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "CLIENTE DEMO".into(),
        commercial_name: None,
        address: None,
    }
}

fn date() -> jiff::civil::Date {
    jiff::civil::date(2026, 12, 11)
}

fn item() -> Item {
    Item {
        description: "SERVICIO DEMO".into(),
        quantity: dec!(2),
        unit_code: "NIU".into(),
        unit_price: dec!(50),
        tax_percent: dec!(18),
        tax_affectation: TaxAffectation::Taxed,
        product_code: Some("SKU-1".into()),
        gtin: Some("7501234567890".into()),
        sunat_code: Some("10101504".into()),
        attributes: vec![greenter::ProductAttribute {
            name: "Color".into(),
            code: "CLR".into(),
            value: Some("Azul".into()),
            ..Default::default()
        }],
        charges: vec![greenter::AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(2),
            base_amount: dec!(100),
            factor: None,
        }],
        discounts: vec![greenter::AllowanceCharge {
            reason_code: "00".into(),
            amount: dec!(3),
            base_amount: dec!(100),
            factor: None,
        }],
        isc_amount: None,
        icbper_amount: Some(dec!(1)),
        other_tax_amount: Some(dec!(0.5)),
        cargo_transport: None,
    }
}

fn rich_invoice() -> Invoice {
    Invoice::builder("F001-1", date(), company(), client())
        .issue_time("10:30:00")
        .due_date(date())
        .legend("1000", "SON CIENTO DIECIOCHO CON 00/100 SOLES")
        .observation("Observación")
        .order_reference("OC-1")
        .despatch(DespatchReference {
            id: "T001-1".into(),
            document_type: "09".into(),
        })
        .reference(DocumentReference {
            id: "DOC-1".into(),
            document_type: "8011".into(),
        })
        .payment_means(PaymentMeans {
            code: PaymentMethod::Cash,
            authorization: Some("AUTH-1".into()),
        })
        .installment(PaymentInstallment {
            amount: dec!(108.32),
            due_date: Some(date().tomorrow().unwrap()),
            currency: None,
        })
        .prepaid_payment(PrepaidPayment {
            document_id: "F001-9".into(),
            document_type: "02".into(),
            amount: dec!(10),
        })
        .add_item(item())
        .build()
        .unwrap()
}

#[test]
fn round_trips_invoice_and_receipt() {
    let invoice = rich_invoice();
    let xml = invoice.xml().unwrap();
    let parsed = greenter::parse::invoice(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);

    let receipt = Invoice::builder("B001-1", date(), company(), client())
        .boleta()
        .add_item(item())
        .build()
        .unwrap();
    let xml = receipt.xml().unwrap();
    let parsed = greenter::parse::receipt(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn round_trips_credit_and_debit_notes() {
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
    let xml = credit.xml().unwrap();
    let parsed = greenter::parse::note(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);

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
    let xml = debit.xml().unwrap();
    let parsed = greenter::parse::note(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn round_trips_summary_and_voided() {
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
            customer_name: Some("CLIENTE DEMO".into()),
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
    let xml = summary.xml().unwrap();
    let parsed = greenter::parse::summary(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);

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
    let xml = voided.xml().unwrap();
    let parsed = greenter::parse::voided(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn detects_document_kind_and_reads_values() {
    let invoice = rich_invoice();
    match greenter::parse::document(&invoice.xml().unwrap()).unwrap() {
        ParsedDocument::Invoice(parsed) => {
            assert_eq!(parsed.id, "F001-1");
            assert_eq!(parsed.items.len(), 1);
            assert_eq!(parsed.items[0].tax_affectation, TaxAffectation::Taxed);
            assert_eq!(parsed.total().unwrap(), invoice.total().unwrap());
        }
        other => panic!("unexpected document {other:?}"),
    }
    assert!(matches!(
        greenter::parse::document(&invoice.xml().unwrap()).unwrap(),
        ParsedDocument::Invoice(_)
    ));
}

#[test]
fn parses_detraction_invoice() {
    let invoice = Invoice::builder("F001-2", date(), company(), client())
        .operation_type(greenter::OperationType::Custom("1001".into()))
        .detraccion(Detraccion {
            payment_code: "001".into(),
            bank_account: "0004-3342343243".into(),
            good_service_code: "037".into(),
            percent: dec!(4),
            amount: dec!(4.72),
        })
        .add_item(item())
        .build()
        .unwrap();
    let xml = invoice.xml().unwrap();
    let parsed = greenter::parse::invoice(&xml).unwrap();
    assert_eq!(
        parsed.detraccion.as_ref().unwrap().bank_account,
        "0004-3342343243"
    );
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn round_trips_invoice_with_perception_and_retention() {
    let perception = Invoice::builder("F001-5", date(), company(), client())
        .perception(greenter::InvoicePerception {
            regime_code: "01".into(),
            percent: dec!(2),
            base_amount: dec!(100),
            amount: dec!(2),
            total_amount: dec!(102),
        })
        .add_item(item())
        .build()
        .unwrap();
    let xml = perception.xml().unwrap();
    let parsed = greenter::parse::invoice(&xml).unwrap();
    assert_eq!(parsed.perception.as_ref().unwrap().regime_code, "01");
    assert_eq!(parsed.xml().unwrap(), xml);

    let retention = Invoice::builder("F001-6", date(), company(), client())
        .retention(greenter::InvoiceRetention {
            regime_code: "01".into(),
            percent: dec!(3),
            base_amount: dec!(100),
            amount: dec!(3),
        })
        .add_item(item())
        .build()
        .unwrap();
    let xml = retention.xml().unwrap();
    let parsed = greenter::parse::invoice(&xml).unwrap();
    assert_eq!(parsed.retention.as_ref().unwrap().regime_code, "01");
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn round_trips_summary_with_free_breakdown() {
    let summary = Summary {
        xml_id: "20261211-2".into(),
        generation_date: date(),
        summary_date: date(),
        currency: "PEN".into(),
        company: company(),
        details: vec![SummaryDetail {
            document_type: "03".into(),
            id: "B001-2".into(),
            customer_document_type: Some("1".into()),
            customer_document_number: Some("99999999".into()),
            customer_name: Some("CLIENTE DEMO".into()),
            status: "1".into(),
            total: dec!(118),
            taxable: dec!(100),
            igv: dec!(18),
            igv_percent: dec!(18),
            exonerated: dec!(0),
            unaffected: dec!(0),
            exported: dec!(0),
            free: SummaryFree {
                taxed: dec!(20),
                igv: dec!(3.6),
                ..SummaryFree::default()
            },
            isc: dec!(0),
            icbper: dec!(0),
            other_taxes: dec!(0),
            other_charges: dec!(0),
            reference: None,
        }],
    };
    let xml = summary.xml().unwrap();
    let parsed = greenter::parse::summary(&xml).unwrap();
    assert_eq!(parsed.details[0].free.taxed, dec!(20));
    assert_eq!(parsed.details[0].free.igv, dec!(3.6));
    assert_eq!(parsed.xml().unwrap(), xml);
}

#[test]
fn parses_signed_xml() {
    let xml = rich_invoice().xml().unwrap().replace(
        "<ext:ExtensionContent/>",
        "<ext:ExtensionContent><ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"><ds:SignedInfo/></ds:Signature></ext:ExtensionContent>",
    );
    assert!(greenter::parse::invoice(&xml).is_ok());
}

#[test]
fn rejects_invalid_documents() {
    assert!(greenter::parse::invoice("not xml").is_err());
    assert!(greenter::parse::invoice("<Invoice/>").is_err());
    assert!(greenter::parse::document("<Unknown/>").is_err());
    assert!(greenter::parse::receipt(&rich_invoice().xml().unwrap()).is_err());
}
