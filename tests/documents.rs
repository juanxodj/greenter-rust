use greenter::{
    Client, Company, Document, DocumentType, ExchangeRate, Payment, Perception, PerceptionDetail,
    Retention, RetentionDetail, Reversion, VoidedDetail,
};
use rust_decimal_macros::dec;

fn address() -> greenter::Address {
    greenter::Address {
        ubigeo: Some("150101".into()),
        street: "AV. DEMO 123".into(),
        urbanization: Some("URB. DEMO".into()),
        city: Some("LIMA".into()),
        country_subdivision: Some("LIMA".into()),
        district: Some("LIMA".into()),
        country: "PE".into(),
    }
}

fn company() -> Company {
    Company {
        ruc: "10703410001".into(),
        name: "EMISOR DEMO".into(),
        commercial_name: Some("EMISOR".into()),
        telephone: None,
        email: None,
        address: Some(address()),
    }
}

fn provider() -> Client {
    Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "PROVEEDOR DEMO".into(),
        commercial_name: Some("PROVEEDOR".into()),
        address: Some(address()),
    }
}

fn date() -> jiff::civil::Date {
    jiff::civil::date(2026, 12, 11)
}

fn retention() -> Retention {
    Retention {
        id: "R001-123".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
        company: company(),
        provider: provider(),
        regime: "01".into(),
        percent: dec!(3),
        retained_amount: dec!(6.30),
        paid_amount: dec!(203.70),
        observation: Some("NOTA EXTRA".into()),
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
            exchange_rate: Some(ExchangeRate {
                source_currency: "PEN".into(),
                target_currency: "PEN".into(),
                factor: dec!(1),
                date: date(),
            }),
        }],
    }
}

fn perception() -> Perception {
    Perception {
        id: "P001-1".into(),
        issue_date: date(),
        issue_time: Some("10:30:00".into()),
        company: company(),
        provider: provider(),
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
                number: None,
                currency: "PEN".into(),
                amount: dec!(200),
                date: date(),
            }],
            perception_date: Some(date()),
            perceived_amount: Some(dec!(4)),
            collectible_amount: Some(dec!(204)),
            exchange_rate: None,
        }],
    }
}

fn reversion() -> Reversion {
    Reversion {
        xml_id: "20261211-001".into(),
        generation_date: date(),
        communication_date: date(),
        company: company(),
        details: vec![VoidedDetail {
            document_type: DocumentType::Withholding,
            serie: "R001".into(),
            correlativo: 123,
            reason: "ERROR DE SISTEMA".into(),
        }],
    }
}

#[cfg(feature = "xsd")]
fn validate_with(xml: &str, schema: &str) {
    let xml = xml.replace(
        "<ext:ExtensionContent/>",
        "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
    );
    greenter::validation::validate_xsd(&xml, schema).unwrap();
}

#[cfg(feature = "xsd")]
#[test]
fn validates_retention_perception_and_reversion_against_sunat_schemas() {
    let Some(directory) = std::env::var("GREENTER_SUNAT_20_XSD_DIR").ok() else {
        eprintln!("skipping SUNAT 2.0 XSD validation: GREENTER_SUNAT_20_XSD_DIR is not set");
        return;
    };
    validate_with(
        &retention().xml().unwrap(),
        &format!("{directory}/maindoc/UBLPE-Retention-1.0.xsd"),
    );
    validate_with(
        &perception().xml().unwrap(),
        &format!("{directory}/maindoc/UBLPE-Perception-1.0.xsd"),
    );
    validate_with(
        &reversion().xml().unwrap(),
        &format!("{directory}/maindoc/UBLPE-VoidedDocuments-1.0.xsd"),
    );
}

#[test]
fn builds_retention_xml() {
    let retention = retention();
    assert_eq!(retention.filename(), "10703410001-20-R001-123");
    let xml = retention.xml().unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Retention"));
    assert!(xml.contains("<cbc:ID>R001-123</cbc:ID>"));
    assert!(xml.contains("<sac:SUNATRetentionSystemCode>01</sac:SUNATRetentionSystemCode>"));
    assert!(xml.contains("<sac:SUNATRetentionPercent>3.00</sac:SUNATRetentionPercent>"));
    assert!(
        xml.contains("<cbc:TotalInvoiceAmount currencyID=\"PEN\">6.30</cbc:TotalInvoiceAmount>")
    );
    assert!(xml.contains("<sac:SUNATTotalPaid currencyID=\"PEN\">203.70</sac:SUNATTotalPaid>"));
    assert!(xml
        .contains("<sac:SUNATRetentionDocumentReference><cbc:ID schemeID=\"01\">F001-1</cbc:ID>"));
    assert!(xml.contains("<cac:ExchangeRate>"));
}

#[test]
fn builds_perception_xml() {
    let perception = perception();
    assert_eq!(perception.filename(), "10703410001-40-P001-1");
    let xml = perception.xml().unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Perception"));
    assert!(xml.contains("<sac:SUNATPerceptionSystemCode>01</sac:SUNATPerceptionSystemCode>"));
    assert!(xml.contains("<sac:SUNATPerceptionPercent>2.00</sac:SUNATPerceptionPercent>"));
    assert!(xml.contains("<sac:SUNATTotalCashed currencyID=\"PEN\">204.00</sac:SUNATTotalCashed>"));
    assert!(xml
        .contains("<sac:SUNATNetTotalCashed currencyID=\"PEN\">204.00</sac:SUNATNetTotalCashed>"));
}

#[test]
fn builds_reversion_xml() {
    let reversion = reversion();
    assert_eq!(reversion.filename(), "10703410001-RR-20261211-001");
    let xml = reversion.xml().unwrap();
    assert!(xml.contains("<cbc:ID>RR-20261211-001</cbc:ID>"));
    assert!(xml.contains("<cbc:DocumentTypeCode>20</cbc:DocumentTypeCode>"));
}

#[test]
fn round_trips_retention_perception_and_reversion() {
    let xml = retention().xml().unwrap();
    let parsed = greenter::parse::retention(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
    assert!(matches!(
        greenter::parse::document(&xml).unwrap(),
        greenter::ParsedDocument::Retention(_)
    ));

    let xml = perception().xml().unwrap();
    let parsed = greenter::parse::perception(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
    assert!(matches!(
        greenter::parse::document(&xml).unwrap(),
        greenter::ParsedDocument::Perception(_)
    ));

    let xml = reversion().xml().unwrap();
    let parsed = greenter::parse::reversion(&xml).unwrap();
    assert_eq!(parsed.xml().unwrap(), xml);
    assert!(matches!(
        greenter::parse::document(&xml).unwrap(),
        greenter::ParsedDocument::Reversion(_)
    ));
}

#[test]
fn rejects_invalid_withholding_and_perception_documents() {
    let mut invalid = retention();
    invalid.id = "F001-1".into();
    assert!(invalid.xml().is_err());

    let mut repeated = retention();
    let payment = repeated.details[0].payments[0].clone();
    repeated.details[0].payments.push(payment);
    assert!(repeated.xml().is_err());

    let mut empty = perception();
    empty.details.clear();
    assert!(empty.xml().is_err());

    let mut invalid_reversion = reversion();
    invalid_reversion.details[0].document_type = DocumentType::Invoice;
    assert!(invalid_reversion.xml().is_err());
}
