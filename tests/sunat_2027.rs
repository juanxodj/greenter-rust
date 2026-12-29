//! Parity with Greenter 5.5.0: SUNAT validations in force since 2027-01-01.
use greenter::{
    dec, Address, CargoTransport, Client, CollaborationContract, Company, ContractKind,
    CreditNoteReason, Date, DebitNoteReason, Detraccion, Document, DocumentType, Invoice, Item,
    Note, NoteKind, OperationType, ProductAttribute, Summary, SummaryDetail, SummaryFree,
    TaxAffectation, TransportLeg, TransportPoint, TransportVehicle, Voided, VoidedDetail,
};

/// Name, file name without extension and XML of a document.
pub type Sample = (&'static str, String, String);

fn date() -> Date {
    jiff::civil::date(2027, 1, 2)
}

fn address() -> Address {
    Address {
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
        commercial_name: None,
        telephone: None,
        email: None,
        address: Some(address()),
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

fn item(affectation: TaxAffectation) -> Item {
    Item {
        description: "SERVICIO DEMO".into(),
        quantity: dec!(1),
        unit_code: "ZZ".into(),
        unit_price: dec!(1000),
        tax_percent: dec!(18),
        tax_affectation: affectation,
        product_code: None,
        gtin: None,
        sunat_code: Some("10101504".into()),
        attributes: vec![],
        charges: vec![],
        discounts: vec![],
        isc_amount: None,
        icbper_amount: None,
        other_tax_amount: None,
        cargo_transport: None,
    }
}

fn contract() -> CollaborationContract {
    CollaborationContract {
        kind: ContractKind::Sales,
        number: "CCE-001 & CÍA".into(),
        description: "CONSORCIO SIN CONTABILIDAD INDEPENDIENTE".into(),
        participation_percent: dec!(33.33),
    }
}

fn invoice(id: &str) -> greenter::model::InvoiceBuilder {
    Invoice::builder(id, date(), company(), client()).issue_time("10:30:00")
}

fn note(id: &str, kind: NoteKind, reference: &str) -> greenter::model::NoteBuilder {
    Note::builder(id, date(), company(), client(), kind, reference).issue_time("10:30:00")
}

fn cargo() -> CargoTransport {
    CargoTransport {
        origin: Some(TransportPoint {
            ubigeo: "150101".into(),
            address: Some("AV. ORIGEN 1".into()),
        }),
        destination: Some(TransportPoint {
            ubigeo: "040101".into(),
            address: Some("AV. DESTINO 2".into()),
        }),
        trip_detail: Some("LIMA - AREQUIPA".into()),
        reference_value: Some(dec!(1200)),
        effective_load_value: Some(dec!(1100)),
        nominal_load_value: Some(dec!(1300)),
        legs: vec![TransportLeg {
            id: "1".into(),
            origin_ubigeo: Some("150101".into()),
            destination_ubigeo: Some("040101".into()),
            description: Some("TRAMO UNICO".into()),
            effective_load_value: Some(dec!(1100)),
            nominal_load_value: Some(dec!(1300)),
            vehicles: vec![TransportVehicle {
                configuration: Some("T3S3".into()),
                payload: Some(dec!(30)),
                effective_load: Some(dec!(25.5)),
                reference_value_per_ton: Some(dec!(40)),
                empty_return: Some(false),
            }],
        }],
    }
}

fn detraction(code: &str) -> Detraccion {
    Detraccion {
        payment_code: "001".into(),
        bank_account: "0004-3342343243".into(),
        good_service_code: code.into(),
        percent: dec!(4),
        amount: dec!(47.20),
    }
}

fn summary_detail() -> SummaryDetail {
    SummaryDetail {
        document_type: "03".into(),
        id: "B001-1".into(),
        customer_document_type: Some("1".into()),
        customer_document_number: Some("12345678".into()),
        customer_name: Some("CLIENTE".into()),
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
            unaffected: dec!(5),
            igv: dec!(3.60),
            ..SummaryFree::default()
        },
        isc: dec!(0),
        icbper: dec!(0),
        other_taxes: dec!(0),
        other_charges: dec!(0),
        reference: None,
    }
}

fn summary(detail: SummaryDetail) -> Summary {
    Summary {
        xml_id: "20270102-1".into(),
        generation_date: date(),
        summary_date: date(),
        currency: "PEN".into(),
        company: company(),
        details: vec![detail],
    }
}

fn voided(details: &[(&str, &str)]) -> Voided {
    Voided {
        xml_id: "20270102-1".into(),
        generation_date: date(),
        communication_date: date(),
        company: company(),
        details: details
            .iter()
            .map(|(document_type, serie)| VoidedDetail {
                document_type: DocumentType::from(*document_type),
                serie: (*serie).into(),
                correlativo: 7,
                reason: "ERROR EN DATOS".into(),
            })
            .collect(),
    }
}

/// One valid document for every feature added in Greenter 5.4 and 5.5.
pub fn samples() -> Vec<Sample> {
    let mut samples = Vec::new();
    let mut add = |name, document: &dyn Document| {
        samples.push((name, document.filename(), document.xml().unwrap()));
    };

    add(
        "invoice_contract",
        &invoice("F001-1")
            .contract(contract())
            .participant(Client {
                document_type: "1".into(),
                document_number: "12345678".into(),
                name: "OTRO PARTICIPANTE".into(),
                ..client()
            })
            .add_item(item(TaxAffectation::Taxed))
            .build()
            .unwrap(),
    );
    add(
        "boleta_contract",
        &invoice("B001-1")
            .boleta()
            .contract(CollaborationContract {
                kind: ContractKind::Acquisitions,
                ..contract()
            })
            .add_item(item(TaxAffectation::Taxed))
            .build()
            .unwrap(),
    );
    let mut transport = item(TaxAffectation::Taxed);
    transport.cargo_transport = Some(cargo());
    add(
        "invoice_cargo_transport",
        &invoice("F001-2")
            .operation_type(OperationType::from("1004"))
            .detraccion(detraction("027"))
            .legend("2006", "OPERACION SUJETA A DETRACCION")
            .add_item(transport)
            .build()
            .unwrap(),
    );
    let mut rich = item(TaxAffectation::Taxed);
    rich.unit_code = "KGM".into();
    rich.gtin = Some("7501234567890".into());
    rich.icbper_amount = Some(dec!(0.50));
    rich.attributes = vec![ProductAttribute {
        name: "Periodo".into(),
        code: "7000".into(),
        value: Some("VALOR".into()),
        quantity: Some(dec!(3)),
        quantity_unit: Some("NIU".into()),
        start_date: Some(date()),
        start_time: Some("08:00:00".into()),
        end_date: Some(date()),
        duration_days: Some(1),
    }];
    add(
        "invoice_attributes_and_destination",
        &invoice("F001-3")
            .destination_address(address())
            .add_item(rich)
            .build()
            .unwrap(),
    );
    add(
        "invoice_export_country_only",
        &Invoice::builder(
            "F001-4",
            date(),
            company(),
            Client {
                document_type: "0".into(),
                document_number: "US123456".into(),
                ..client()
            },
        )
        .operation_type(OperationType::from("0201"))
        .delivery_address(Address {
            country: "US".into(),
            ..Address::default()
        })
        .add_item(item(TaxAffectation::Export))
        .build()
        .unwrap(),
    );
    add(
        "credit_note_contract",
        &note("FC01-1", NoteKind::Credit, "F001-1")
            .credit_reason(CreditNoteReason::Annulling, "ANULACION")
            .contract(contract())
            .add_item(item(TaxAffectation::Taxed))
            .build()
            .unwrap(),
    );
    add(
        "debit_note_penalty",
        &note("FD01-1", NoteKind::Debit, "F001-1")
            .debit_reason(DebitNoteReason::UnaffectedPenalty, "PENALIDAD")
            .contract(contract())
            .add_item(item(TaxAffectation::Unaffected))
            .build()
            .unwrap(),
    );
    for (name, id, kind, reference_type, reference) in [
        (
            "credit_note_tuua",
            "FC01-2",
            NoteKind::Credit,
            "28",
            "AB12-123456789",
        ),
        (
            "credit_note_seae",
            "FC01-3",
            NoteKind::Credit,
            "56",
            "C001-7",
        ),
        ("debit_note_seae", "FD01-2", NoteKind::Debit, "56", "C001-7"),
    ] {
        add(
            name,
            &note(id, kind, reference)
                .reference_type(reference_type)
                .reason("AJUSTE")
                .add_item(item(TaxAffectation::Taxed))
                .build()
                .unwrap(),
        );
    }
    add("summary_free", &summary(summary_detail()));
    add(
        "voided_new_types",
        &voided(&[
            ("01", "F001"),
            ("07", "FC01"),
            ("25", "F001"),
            ("28", "AB12"),
            ("56", "C001"),
        ]),
    );
    samples
}

fn sample(name: &str) -> String {
    samples()
        .into_iter()
        .find(|sample| sample.0 == name)
        .unwrap()
        .2
}

#[test]
fn round_trips_every_sample() {
    for (name, _, xml) in samples() {
        let parsed = match greenter::parse::document(&xml).unwrap() {
            greenter::ParsedDocument::Invoice(value) | greenter::ParsedDocument::Receipt(value) => {
                value.xml()
            }
            greenter::ParsedDocument::Note(value) => value.xml(),
            greenter::ParsedDocument::Summary(value) => value.xml(),
            greenter::ParsedDocument::Voided(value) => value.xml(),
            _ => panic!("unexpected document for {name}"),
        };
        assert_eq!(parsed.unwrap(), xml, "{name}");
    }
}

#[cfg(feature = "xsd")]
#[test]
fn validates_every_sample_against_official_schemas() {
    let (Ok(ubl), Ok(sunat)) = (
        std::env::var("GREENTER_UBL_XSD_DIR"),
        std::env::var("GREENTER_SUNAT_20_XSD_DIR"),
    ) else {
        eprintln!("skipping XSD validation: the schema directories are not set");
        return;
    };
    for (name, _, xml) in samples() {
        let xml = xml.replace(
            "<ext:ExtensionContent/>",
            "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
        );
        let schema = match name.split('_').next().unwrap() {
            "invoice" | "boleta" => format!("{ubl}/maindoc/UBL-Invoice-2.1.xsd"),
            "credit" => format!("{ubl}/maindoc/UBL-CreditNote-2.1.xsd"),
            "debit" => format!("{ubl}/maindoc/UBL-DebitNote-2.1.xsd"),
            "summary" => format!("{sunat}/maindoc/UBLPE-SummaryDocuments-1.0.xsd"),
            _ => format!("{sunat}/maindoc/UBLPE-VoidedDocuments-1.0.xsd"),
        };
        if let Err(error) = greenter::validation::validate_xsd(&xml, &schema) {
            panic!("{name}: {error}");
        }
    }
}

#[test]
fn emits_contract_and_participants() {
    let xml = sample("invoice_contract");
    assert!(xml.contains("<cac:ContractDocumentReference><cbc:ID>CCE-001 &amp; CÍA</cbc:ID><cbc:DocumentTypeCode>1</cbc:DocumentTypeCode>"));
    assert!(xml.contains("<cbc:PartecipationPercent>33.33</cbc:PartecipationPercent>"));
    assert!(xml.contains("<cac:ShareholderParty><cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"1\">12345678</cbc:ID>"));
}

#[test]
fn rejects_invalid_contracts() {
    let build = |contract| {
        invoice("F001-1")
            .contract(contract)
            .add_item(item(TaxAffectation::Taxed))
            .build()
    };
    for percent in [dec!(0), dec!(-1), dec!(100), dec!(33.333)] {
        assert!(build(CollaborationContract {
            participation_percent: percent,
            ..contract()
        })
        .is_err());
    }
    for percent in [dec!(0.01), dec!(99.99), dec!(50.000)] {
        assert!(build(CollaborationContract {
            participation_percent: percent,
            ..contract()
        })
        .is_ok());
    }
    for number in ["", "   ", "A\nB", &"X".repeat(51)] {
        assert!(build(CollaborationContract {
            number: number.into(),
            ..contract()
        })
        .is_err());
    }
    for description in ["", "A\tB", &"X".repeat(251)] {
        assert!(build(CollaborationContract {
            description: description.into(),
            ..contract()
        })
        .is_err());
    }
}

#[test]
fn validates_sunat_product_code_format() {
    let build = |code: Option<&str>| {
        invoice("F001-1")
            .add_item(Item {
                sunat_code: code.map(Into::into),
                ..item(TaxAffectation::Taxed)
            })
            .build()
    };
    assert!(build(None).is_ok());
    // SUNAT exempts the two generic codes from catalog 25.
    for code in ["10101504", "00000000", "99999999"] {
        assert!(build(Some(code)).is_ok(), "{code}");
    }
    for code in ["", "1010150", "101015040", "1010150A"] {
        assert!(build(Some(code)).is_err(), "{code}");
    }
}

#[test]
fn penalty_debit_notes_only_accept_unaffected_items() {
    let build = |reason, affectation| {
        note("FD01-1", NoteKind::Debit, "F001-1")
            .debit_reason(reason, "AJUSTE")
            .add_item(item(affectation))
            .build()
    };
    use DebitNoteReason::{IvapAdjustment, UnaffectedPenalty, ValueIncrease};
    assert!(build(UnaffectedPenalty, TaxAffectation::Unaffected).is_ok());
    assert!(build(UnaffectedPenalty, TaxAffectation::Taxed).is_err());
    assert!(build(UnaffectedPenalty, TaxAffectation::Exonerated).is_err());
    assert!(build(IvapAdjustment, TaxAffectation::Taxed).is_err());
    assert!(build(ValueIncrease, TaxAffectation::TaxedIvap).is_err());
}

#[test]
fn notes_reference_tuua_and_seae_documents() {
    let build = |id: &str, reference_type: &str, reference: &str| {
        note(id, NoteKind::Credit, reference)
            .reference_type(reference_type)
            .reason("AJUSTE")
            .add_item(item(TaxAffectation::Taxed))
            .build()
    };
    assert!(build("FC01-1", "56", "F001-1").is_err());
    assert!(build("FC01-1", "56", "C001-0").is_err());
    assert!(build("FC01-1", "28", "AB1-1").is_err());
    assert!(build("BC01-1", "56", "C001-1").is_err());
    assert!(build("FC01-1", "25", "F001-1").is_err());
}

#[test]
fn summary_requires_igv_rate_and_rejects_code_05() {
    let xml = sample("summary_free");
    assert!(xml.contains(
        "<cbc:Percent>18.00</cbc:Percent><cac:TaxScheme><cbc:ID>9996</cbc:ID><cbc:Name>GRA</cbc:Name>"
    ));

    let mut legacy = summary_detail();
    legacy.free = SummaryFree {
        combined: dec!(20),
        ..SummaryFree::default()
    };
    assert!(summary(legacy.clone()).xml().is_err());
    let mut before = summary(legacy);
    before.generation_date = jiff::civil::date(2026, 12, 31);
    before.summary_date = before.generation_date;
    assert!(before.xml().is_ok());

    let mut without_rate = summary_detail();
    without_rate.igv_percent = dec!(0);
    assert!(summary(without_rate).xml().is_err());

    for name in ["AB", "A\nBC"] {
        let mut invalid = summary_detail();
        invalid.customer_name = Some(name.into());
        assert!(summary(invalid).xml().is_err());
    }
}

#[test]
fn voided_validates_types_and_series() {
    for (document_type, serie) in [
        ("03", "B001"),
        ("20", "R001"),
        ("56", "F001"),
        ("28", "AB1"),
        ("25", "C001"),
        ("01", "B001"),
        ("01", ""),
    ] {
        assert!(
            voided(&[(document_type, serie)]).xml().is_err(),
            "{document_type} {serie}"
        );
    }
    for (document_type, serie) in [
        ("01", "0001"),
        ("01", "E001"),
        ("25", "0001"),
        ("30", "F001"),
    ] {
        assert_eq!(
            voided(&[(document_type, serie)]).xml().is_ok(),
            serie != "E001",
            "{document_type} {serie}"
        );
    }
    assert!(voided(&[]).xml().is_err());
}

#[test]
fn line_fixes_from_greenter_5_4() {
    let xml = sample("invoice_attributes_and_destination");
    assert!(xml.contains("<cbc:ID schemeID=\"GTIN-13\">7501234567890</cbc:ID>"));
    assert!(xml.contains("<cbc:BaseUnitMeasure unitCode=\"NIU\">"));
    assert!(xml.contains("<cbc:DurationMeasure unitCode=\"DAY\">1</cbc:DurationMeasure>"));
    assert!(xml.contains("<cac:PhysicalLocation><cac:Address><cbc:ID>150101</cbc:ID>"));

    let xml = sample("invoice_export_country_only");
    assert!(xml.contains("<cac:DeliveryLocation><cac:Address><cac:Country><cbc:IdentificationCode>US</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation>"));

    let usd = invoice("F001-9")
        .currency("USD".into())
        .operation_type(OperationType::from("1001"))
        .detraccion(detraction("022"))
        .add_item(item(TaxAffectation::Taxed))
        .build()
        .unwrap()
        .xml()
        .unwrap();
    assert!(usd.contains("<cbc:Amount currencyID=\"PEN\">47.20</cbc:Amount>"));
}
