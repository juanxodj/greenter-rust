//! Writes sample HTML (and PDF with the `pdf` feature) reports to `out/reports`.
//!
//! Run with:
//! `cargo run --features report --example report`
//! `cargo run --features pdf --example report`
use greenter::{
    dec, Client, Company, Invoice, Item, Note, NoteKind, PageFormat, Payment, Perception,
    PerceptionDetail, ReportOptions, Retention, RetentionDetail, TaxAffectation,
};
use std::{fs, path::Path};

fn company() -> Company {
    Company {
        ruc: "10703410001".into(),
        name: "EMPRESA DEMO S.A.C.".into(),
        commercial_name: Some("EMPRESA DEMO".into()),
        telephone: Some("999 999 999".into()),
        email: Some("ventas@example.com".into()),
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
        name: "CLIENTE DEMO S.A.C.".into(),
        commercial_name: None,
        address: None,
    }
}

fn date() -> jiff::civil::Date {
    jiff::civil::date(2026, 12, 11)
}

fn item(description: &str, price: rust_decimal::Decimal) -> Item {
    Item {
        description: description.into(),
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

fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    fs::write(dir.join(name), bytes)?;
    println!("{}", dir.join(name).display());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new("out/reports");
    fs::create_dir_all(dir)?;
    let options = ReportOptions::new().digest_value("ZGVtby1kaWdlc3QtdmFsdWU=");
    let ticket = options.clone().format(PageFormat::Ticket80);

    let invoice = Invoice::builder("F001-1", date(), company(), client())
        .issue_time("10:30:00")
        .due_date(jiff::civil::date(2027, 1, 10))
        .legend("1000", "SON CIENTO DIECIOCHO CON 00/100 SOLES")
        .add_item(item("Servicio de consultoría", dec!(100)))
        .build()?;
    write(
        dir,
        "factura.html",
        greenter::report::render_invoice(&invoice, &options)?.as_bytes(),
    )?;
    write(
        dir,
        "factura-ticket.html",
        greenter::report::render_invoice(&invoice, &ticket)?.as_bytes(),
    )?;

    let note = Note::builder(
        "FC01-1",
        date(),
        company(),
        client(),
        NoteKind::Credit,
        "F001-1",
    )
    .reason("Corrección de la descripción")
    .add_item(item("Servicio de consultoría", dec!(100)))
    .build()?;
    write(
        dir,
        "nota.html",
        greenter::report::render_note(&note, &options)?.as_bytes(),
    )?;

    let retention = Retention {
        id: "R001-1".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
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
            payments: vec![Payment {
                number: Some(1),
                currency: "PEN".into(),
                amount: dec!(118),
                date: date(),
            }],
            retention_date: Some(date()),
            retained_amount: Some(dec!(3)),
            payable_amount: Some(dec!(115)),
            exchange_rate: None,
        }],
    };
    write(
        dir,
        "retencion.html",
        greenter::report::render_retention(&retention, &options)?.as_bytes(),
    )?;

    let perception = Perception {
        id: "P001-1".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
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
            collections: vec![Payment {
                number: Some(1),
                currency: "PEN".into(),
                amount: dec!(118),
                date: date(),
            }],
            perception_date: Some(date()),
            perceived_amount: Some(dec!(2)),
            collectible_amount: Some(dec!(120)),
            exchange_rate: None,
        }],
    };
    write(
        dir,
        "percepcion.html",
        greenter::report::render_perception(&perception, &options)?.as_bytes(),
    )?;

    #[cfg(feature = "pdf")]
    {
        write(
            dir,
            "factura.pdf",
            &greenter::report::render_pdf_invoice(&invoice, &options)?,
        )?;
        write(
            dir,
            "factura-ticket.pdf",
            &greenter::report::render_pdf_invoice(&invoice, &ticket)?,
        )?;
        write(
            dir,
            "nota.pdf",
            &greenter::report::render_pdf_note(&note, &options)?,
        )?;
        write(
            dir,
            "retencion.pdf",
            &greenter::report::render_pdf_retention(&retention, &options)?,
        )?;
        write(
            dir,
            "percepcion.pdf",
            &greenter::report::render_pdf_perception(&perception, &options)?,
        )?;
    }

    Ok(())
}
