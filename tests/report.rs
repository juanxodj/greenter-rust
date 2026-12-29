#![cfg(feature = "report")]

use greenter::{
    dec, Client, Company, Document, Invoice, Item, Note, NoteKind, PageFormat, ParsedDocument,
    Payment, Perception, PerceptionDetail, ReportOptions, Retention, RetentionDetail,
    SummaryDetail, SummaryFree, TaxAffectation,
};

fn company() -> Company {
    Company {
        ruc: "10703410001".into(),
        name: "EMISOR DEMO".into(),
        commercial_name: None,
        telephone: None,
        email: None,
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
        description: "Servicio de demostración".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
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

fn invoice() -> Invoice {
    Invoice::builder("F001-1", date(), company(), client())
        .issue_time("10:30:00")
        .add_item(item())
        .build()
        .unwrap()
}

#[test]
fn renders_invoice_with_qr_and_totals() {
    let options = ReportOptions::new().digest_value("abc123==");
    let html = greenter::report::render_invoice(&invoice(), &options).unwrap();
    assert!(html.contains("FACTURA ELECTRÓNICA"));
    assert!(html.contains("EMISOR DEMO"));
    assert!(html.contains("F001-1"));
    assert!(html.contains("CLIENTE DEMO"));
    assert!(html.contains("118.00"));
    assert!(html.contains("<svg"));
    assert!(html.contains("Representación impresa"));
}

#[test]
fn renders_without_qr_when_no_digest_is_provided() {
    let html = greenter::report::render_invoice(&invoice(), &ReportOptions::new()).unwrap();
    assert!(!html.contains("<svg"));
}

#[test]
fn renders_ticket_format_and_escapes_values() {
    let mut line = item();
    line.description = "<b>Producto</b>".into();
    let invoice = Invoice::builder("F001-2", date(), company(), client())
        .add_item(line)
        .build()
        .unwrap();
    let options = ReportOptions::new().format(PageFormat::Ticket80);
    let html = greenter::report::render_invoice(&invoice, &options).unwrap();
    assert!(html.contains("class=\"ticket\""));
    assert!(html.contains("&#60;b&#62;Producto&#60;/b&#62;"));
    assert!(!html.contains("<b>Producto</b>"));
}

#[test]
fn renders_notes_with_reference_and_reason() {
    let note = Note::builder(
        "FC01-1",
        date(),
        company(),
        client(),
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Corrección de descripción")
    .add_item(item())
    .build()
    .unwrap();
    let html = greenter::report::render_note(&note, &ReportOptions::new()).unwrap();
    assert!(html.contains("NOTA DE CRÉDITO ELECTRÓNICA"));
    assert!(html.contains("F001-1"));
    assert!(html.contains("Corrección de descripción"));
}

#[cfg(feature = "pdf")]
#[test]
fn renders_pdf_for_sale_and_withholding_documents() {
    let options = ReportOptions::new();
    let invoice = invoice();
    for pdf in [
        greenter::report::render_pdf_invoice(&invoice, &options).unwrap(),
        greenter::report::render_pdf_invoice(
            &invoice,
            &options.clone().format(PageFormat::Ticket80),
        )
        .unwrap(),
        greenter::report::render_pdf_document(&ParsedDocument::Invoice(invoice.clone()), &options)
            .unwrap(),
    ] {
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 500);
    }

    let note = Note::builder(
        "FC01-1",
        date(),
        company(),
        client(),
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Corrección")
    .add_item(item())
    .build()
    .unwrap();
    assert!(greenter::report::render_pdf_note(&note, &options)
        .unwrap()
        .starts_with(b"%PDF"));

    let retention = Retention {
        id: "R001-1".into(),
        issue_date: date(),
        issue_time: None,
        company: company(),
        provider: client(),
        regime: "01".into(),
        percent: dec!(3),
        retained_amount: dec!(3),
        paid_amount: dec!(115),
        observation: None,
        rounding: None,
        details: vec![RetentionDetail {
            document_type: "01".into(),
            document_id: "F001-1".into(),
            issue_date: date(),
            total_amount: dec!(118),
            currency: "PEN".into(),
            payments: vec![],
            retention_date: None,
            retained_amount: None,
            payable_amount: None,
            exchange_rate: None,
        }],
    };
    assert!(greenter::report::render_pdf_retention(&retention, &options)
        .unwrap()
        .starts_with(b"%PDF"));

    let perception = Perception {
        id: "P001-1".into(),
        issue_date: date(),
        issue_time: None,
        company: company(),
        provider: client(),
        regime: "01".into(),
        percent: dec!(2),
        perceived_amount: dec!(2),
        collected_amount: dec!(120),
        observation: None,
        rounding: None,
        exceptional_indicator: None,
        details: vec![PerceptionDetail {
            document_type: "01".into(),
            document_id: "F001-1".into(),
            issue_date: date(),
            total_amount: dec!(118),
            currency: "PEN".into(),
            collections: vec![],
            perception_date: None,
            perceived_amount: None,
            collectible_amount: None,
            exchange_rate: None,
        }],
    };
    assert!(
        greenter::report::render_pdf_perception(&perception, &options)
            .unwrap()
            .starts_with(b"%PDF")
    );
}

#[cfg(feature = "pdf")]
#[test]
fn renders_multi_page_pdf_with_qr() {
    let mut builder = Invoice::builder("F001-100", date(), company(), client());
    for _ in 0..120 {
        builder = builder.add_item(item());
    }
    let invoice = builder.build().unwrap();
    let options = ReportOptions::new().digest_value("demo-digest");
    let with_qr = greenter::report::render_pdf_invoice(&invoice, &options).unwrap();
    let without_qr = greenter::report::render_pdf_invoice(&invoice, &ReportOptions::new()).unwrap();
    assert!(with_qr.starts_with(b"%PDF"));
    assert!(pdf_page_count(&with_qr) > 1);
    assert!(with_qr.len() > without_qr.len());
}

#[cfg(feature = "pdf")]
fn pdf_page_count(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/Count ")
        .filter_map(|(index, _)| {
            text[index + "/Count ".len()..]
                .split(|character: char| !character.is_ascii_digit())
                .next()
                .and_then(|value| value.parse::<usize>().ok())
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn renders_retention_and_perception() {
    let retention = Retention {
        id: "R001-1".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
        company: company(),
        provider: client(),
        regime: "01".into(),
        percent: dec!(3),
        retained_amount: dec!(6.30),
        paid_amount: dec!(203.70),
        observation: None,
        rounding: None,
        details: vec![RetentionDetail {
            document_type: "01".into(),
            document_id: "F001-1".into(),
            issue_date: date(),
            total_amount: dec!(210),
            currency: "PEN".into(),
            payments: vec![Payment {
                number: Some(1),
                currency: "PEN".into(),
                amount: dec!(210),
                date: date(),
            }],
            retention_date: Some(date()),
            retained_amount: Some(dec!(6.30)),
            payable_amount: Some(dec!(203.70)),
            exchange_rate: None,
        }],
    };
    let html = greenter::report::render_retention(&retention, &ReportOptions::new()).unwrap();
    assert!(html.contains("COMPROBANTE DE RETENCIÓN"));
    assert!(html.contains("R001-1"));
    assert!(html.contains("203.70"));

    let perception = Perception {
        id: "P001-1".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
        company: company(),
        provider: client(),
        regime: "01".into(),
        percent: dec!(2),
        perceived_amount: dec!(4),
        collected_amount: dec!(204),
        observation: None,
        rounding: None,
        exceptional_indicator: None,
        details: vec![PerceptionDetail {
            document_type: "01".into(),
            document_id: "F001-1".into(),
            issue_date: date(),
            total_amount: dec!(200),
            currency: "PEN".into(),
            collections: vec![Payment {
                number: Some(1),
                currency: "PEN".into(),
                amount: dec!(200),
                date: date(),
            }],
            perception_date: Some(date()),
            perceived_amount: Some(dec!(4)),
            collectible_amount: Some(dec!(204)),
            exchange_rate: None,
        }],
    };
    let html = greenter::report::render_perception(&perception, &ReportOptions::new()).unwrap();
    assert!(html.contains("COMPROBANTE DE PERCEPCIÓN"));
    assert!(html.contains("P001-1"));
    assert!(html.contains("204.00"));
}

#[test]
fn renders_parsed_documents_and_rejects_unsupported_ones() {
    let parsed = ParsedDocument::Invoice(invoice());
    let html = greenter::report::render_document(&parsed, &ReportOptions::new()).unwrap();
    assert!(html.contains("F001-1"));

    let summary = ParsedDocument::Summary(greenter::parse::summary(&summary_xml()).unwrap());
    assert!(greenter::report::render_document(&summary, &ReportOptions::new()).is_err());
}

fn summary_xml() -> String {
    greenter::Summary {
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
    }
    .xml()
    .unwrap()
}
