use greenter::{
    dec, Carrier, Client, Company, Date, DespatchItem, DespatchPoint, Document, Driver,
    RelatedDocument, SenderDespatch, Shipment, TransferReason, Transport, Trip, Vehicle,
    WeightUnit,
};

const SENDER: &str = "20161515648";
const OTHER: &str = "20000000001";

/// Name and valid guide.
pub type Sample = (&'static str, SenderDespatch);

fn today() -> Date {
    jiff::civil::date(2026, 12, 29)
}

fn person(document_type: &str, number: &str, name: &str) -> Client {
    Client {
        document_type: document_type.into(),
        document_number: number.into(),
        name: name.into(),
        commercial_name: None,
        address: None,
    }
}

fn sender() -> Company {
    Company {
        ruc: SENDER.into(),
        name: "GREENTER S.A.C.".into(),
        commercial_name: None,
        telephone: None,
        email: None,
        address: None,
    }
}

fn driver(number: &str, license: &str) -> Driver {
    Driver {
        document_type: "1".into(),
        document_number: number.into(),
        first_name: "JUAN".into(),
        last_name: "PEREZ DEMO".into(),
        license: license.into(),
    }
}

fn trip(date: Date) -> Trip {
    Trip::new(
        date,
        Vehicle::new("ABC123").circulation_card("15M21028161"),
        driver("44004477", "Q44004477"),
    )
    .secondary_vehicle(Vehicle::new("XYZ987"))
    .secondary_driver(driver("44004478", "Q44004478"))
}

fn public(date: Date, trip: Option<Trip>) -> Transport {
    Transport::Public {
        handover_date: date,
        carrier: Carrier::new("20000000109", "TRANSPORTES DEMO S.A.C").mtc_registration("0001"),
        trip,
    }
}

fn shipment(reason: TransferReason, transport: Transport) -> Shipment {
    Shipment::new(
        reason,
        dec!(12.5),
        WeightUnit::Kilogram,
        transport,
        DespatchPoint::new("150101", "AV. LIMA 123"),
    )
    .destination(DespatchPoint::new("150203", "AV. ITALIA 456"))
}

fn item() -> DespatchItem {
    DespatchItem::new("PRODUCTO DEMO & CÍA", dec!(2), "NIU").code("P001")
}

fn guide(
    id: &str,
    date: Date,
    recipient: Client,
    shipment: Shipment,
) -> greenter::despatch::SenderDespatchBuilder {
    SenderDespatch::builder(id, date, "10:30:00", sender(), recipient, shipment)
}

fn itself() -> Client {
    person("6", SENDER, "GREENTER S.A.C.")
}

fn customer() -> Client {
    person("6", OTHER, "EMPRESA DEMO S.A.C.")
}

fn related(document_type: &str, id: &str, issuer: Option<&str>) -> RelatedDocument {
    RelatedDocument {
        document_type: document_type.into(),
        id: id.into(),
        issuer_ruc: issuer.map(Into::into),
    }
}

pub fn samples(date: Date) -> Vec<Sample> {
    use TransferReason as Reason;
    let private = || Transport::Private(trip(date));
    vec![
        (
            "sale_private",
            guide(
                "T001-1",
                date,
                customer(),
                shipment(Reason::Sale, private()).packages(3),
            )
            .observation("ENTREGAR EN ALMACEN")
            .related_document(related("01", "F001-111", Some(SENDER)))
            .add_item(item().sunat_code("50161509").gtin("7501234567890"))
            .add_item(DespatchItem::new("OTRO PRODUCTO", dec!(1.125), "KGM"))
            .build()
            .unwrap(),
        ),
        (
            "sale_public",
            guide(
                "T001-2",
                date,
                person("1", "44004479", "CLIENTE PERSONA"),
                shipment(Reason::Sale, public(date, None)).scheduled_transshipment(),
            )
            .add_item(item())
            .build()
            .unwrap(),
        ),
        (
            "sale_public_with_trip",
            guide(
                "T001-3",
                date,
                customer(),
                shipment(Reason::Sale, public(date, Some(trip(date)))),
            )
            .add_item(item())
            .build()
            .unwrap(),
        ),
        (
            "sale_light_vehicle",
            guide(
                "T001-4",
                date,
                customer(),
                shipment(
                    Reason::Sale,
                    Transport::PrivateLight {
                        start_date: date,
                        plate: None,
                    },
                )
                .returns_empty_containers(),
            )
            .add_item(item())
            .build()
            .unwrap(),
        ),
        (
            "sale_public_light_vehicle",
            guide(
                "T001-5",
                date,
                customer(),
                shipment(
                    Reason::Sale,
                    Transport::PublicLight {
                        handover_date: date,
                        carrier: None,
                        plate: Some("ABC123".into()),
                    },
                )
                .returns_empty_vehicle(),
            )
            .add_item(item())
            .build()
            .unwrap(),
        ),
        (
            "purchase",
            guide(
                "T001-6",
                date,
                itself(),
                shipment(Reason::Purchase, private()),
            )
            .supplier(customer())
            .related_document(related("01", "F001-222", Some(OTHER)))
            .add_item(item())
            .build()
            .unwrap(),
        ),
        ("between_establishments", {
            let mut shipment = shipment(Reason::BetweenEstablishments, private());
            shipment.origin = DespatchPoint::new("150101", "AV. LIMA 123")
                .establishment(SENDER, "0000")
                .coordinates(dec!(-12.046374), dec!(-77.042793));
            shipment.destination =
                Some(DespatchPoint::new("150203", "AV. ITALIA 456").establishment(SENDER, "0001"));
            guide("T001-7", date, itself(), shipment)
                .add_item(item())
                .build()
                .unwrap()
        }),
        (
            "sale_to_third_party",
            guide(
                "T001-8",
                date,
                customer(),
                shipment(Reason::SaleToThirdParty, private()),
            )
            .buyer(person("6", "20000000003", "COMPRADOR S.A.C."))
            .add_item(item())
            .build()
            .unwrap(),
        ),
        (
            "other_normalized_goods",
            guide(
                "T001-9",
                date,
                customer(),
                shipment(Reason::Other, private()).reason_description("EXHIBICION EN FERIA"),
            )
            .related_document(related("80", "123456", None))
            .add_item(
                item()
                    .sunat_code("50161509")
                    .tariff_code("1701999000")
                    .normalized(),
            )
            .build()
            .unwrap(),
        ),
        ("itinerant_issuer", {
            let mut shipment = shipment(Reason::ItinerantIssuer, private());
            shipment.destination = None;
            guide("T001-10", date, itself(), shipment)
                .add_item(item())
                .build()
                .unwrap()
        }),
    ]
}

fn sample(name: &str) -> SenderDespatch {
    samples(today())
        .into_iter()
        .find(|sample| sample.0 == name)
        .unwrap()
        .1
}

/// Applies a change to a valid guide and checks that it is rejected.
#[track_caller]
fn rejects(name: &str, message: &str, change: impl FnOnce(&mut SenderDespatch)) {
    let mut guide = sample(name);
    change(&mut guide);
    let error = guide.xml().unwrap_err().to_string();
    assert!(error.contains(message), "{error}");
}

#[test]
fn round_trips_every_sample() {
    for (name, guide) in samples(today()) {
        let xml = guide.xml().unwrap();
        let parsed = greenter::parse::sender_despatch(&xml).unwrap();
        assert_eq!(parsed.xml().unwrap(), xml, "{name}");
        assert_eq!(parsed.filename(), guide.filename());
    }
    assert_eq!(sample("sale_private").filename(), "20161515648-09-T001-1");
}

#[cfg(feature = "xsd")]
#[test]
fn validates_every_sample_against_the_ubl_schema() {
    let Ok(directory) = std::env::var("GREENTER_UBL_XSD_DIR") else {
        eprintln!("skipping UBL XSD validation: GREENTER_UBL_XSD_DIR is not set");
        return;
    };
    for (name, guide) in samples(today()) {
        let xml = guide.xml().unwrap().replace(
            "<ext:ExtensionContent/>",
            "<ext:ExtensionContent><test:Placeholder xmlns:test=\"urn:greenter:test\"/></ext:ExtensionContent>",
        );
        let schema = format!("{directory}/maindoc/UBL-DespatchAdvice-2.1.xsd");
        if let Err(error) = greenter::validation::validate_xsd(&xml, &schema) {
            panic!("{name}: {error}");
        }
    }
}

#[test]
fn snapshots_private_sale() {
    insta::assert_snapshot!("sender_despatch", sample("sale_private").xml().unwrap());
}

#[test]
fn transport_mode_decides_the_reported_data() {
    let private = sample("sale_private").xml().unwrap();
    assert!(private.contains(">02</cbc:TransportModeCode>"));
    assert!(private.contains("<cbc:JobTitle>Secundario</cbc:JobTitle>"));
    assert!(!private.contains("CarrierParty"));

    let public = sample("sale_public").xml().unwrap();
    assert!(public.contains(">01</cbc:TransportModeCode>"));
    assert!(public.contains("<cbc:CompanyID>0001</cbc:CompanyID>"));
    assert!(!public.contains("DriverPerson") && !public.contains("TransportEquipment"));

    let with_trip = sample("sale_public_with_trip").xml().unwrap();
    assert!(with_trip.contains("SUNAT_Envio_IndicadorVehiculoConductoresTransp"));

    let light = sample("sale_light_vehicle").xml().unwrap();
    assert!(light.contains("SUNAT_Envio_IndicadorTrasladoVehiculoM1L"));
    assert!(!light.contains("DriverPerson"));
}

#[test]
fn rejects_invalid_headers() {
    for id in [
        "F001-1",
        "T001-0",
        "T01-1",
        "T001-123456789",
        "T001",
        "t001-1",
    ] {
        rejects("sale_private", "guide ID", |guide| guide.id = id.into());
    }
    for time in ["10:30", "25:00:00", ""] {
        rejects("sale_private", "issue time", |guide| {
            guide.issue_time = time.into()
        });
    }
    rejects("sale_private", "gross weight", |guide| {
        guide.shipment.gross_weight = dec!(0)
    });
    rejects("sale_private", "gross weight", |guide| {
        guide.shipment.gross_weight = dec!(1.2345)
    });
    rejects("other_normalized_goods", "description", |guide| {
        guide.shipment.reason_description = None
    });
    for reason in ["08", "09", "19"] {
        rejects("sale_private", "not supported yet", |guide| {
            guide.shipment.reason = TransferReason::from_code(reason).unwrap()
        });
    }
}

#[test]
fn rejects_parties_that_do_not_match_the_reason() {
    rejects("sale_private", "must differ from the sender", |guide| {
        guide.recipient = itself()
    });
    rejects("purchase", "requires the sender as recipient", |guide| {
        guide.recipient = customer()
    });
    rejects("purchase", "issuer of a related sales document", |guide| {
        guide.supplier = Some(person("6", "20000000003", "OTRO"))
    });
    rejects("sale_private", "supplier", |guide| {
        guide.supplier = Some(customer())
    });
    rejects("sale_private", "buyer", |guide| {
        guide.buyer = Some(customer())
    });
    rejects("sale_to_third_party", "buyer must differ", |guide| {
        guide.buyer = Some(customer())
    });
    rejects("sale_public", "recipient has an invalid", |guide| {
        guide.recipient.document_number = "123".into()
    });
}

#[test]
fn rejects_invalid_transport() {
    fn private(guide: &mut SenderDespatch) -> &mut Trip {
        match &mut guide.shipment.transport {
            Transport::Private(trip) => trip,
            _ => unreachable!(),
        }
    }
    for plate in ["ABC-123", "ABC12", "000000", "abc123"] {
        rejects("sale_private", "plate", |guide| {
            private(guide).vehicle.plate = plate.into()
        });
    }
    rejects("sale_private", "license", |guide| {
        private(guide).driver.license = "Q123".into()
    });
    rejects("sale_private", "driver has an invalid", |guide| {
        private(guide).driver.document_type = "6".into()
    });
    rejects("sale_private", "cannot start before", |guide| {
        private(guide).start_date = today().yesterday().unwrap()
    });
    rejects("sale_private", "up to two", |guide| {
        private(guide).secondary_vehicles = vec![Vehicle::new("ABC123"); 3]
    });
    rejects("sale_public", "carrier must differ", |guide| {
        guide.shipment.transport = Transport::Public {
            handover_date: today(),
            carrier: Carrier::new(SENDER, "GREENTER S.A.C."),
            trip: None,
        }
    });
    rejects("sale_public_with_trip", "transshipment", |guide| {
        guide.shipment.scheduled_transshipment = true
    });
}

#[test]
fn rejects_invalid_points() {
    rejects("sale_private", "ubigeo", |guide| {
        guide.shipment.origin.ubigeo = "1501".into()
    });
    rejects("sale_private", "destination is required", |guide| {
        guide.shipment.destination = None
    });
    rejects("between_establishments", "establishment codes", |guide| {
        guide.shipment.origin.establishment = None
    });
    rejects("purchase", "origin cannot be", |guide| {
        guide.shipment.origin =
            DespatchPoint::new("150101", "AV. LIMA 123").establishment(SENDER, "0000")
    });
    rejects("sale_private", "destination cannot be", |guide| {
        guide.shipment.destination =
            Some(DespatchPoint::new("150101", "AV. LIMA 123").establishment(SENDER, "0000"))
    });
}

#[test]
fn rejects_invalid_related_documents_and_items() {
    for (code, id, issuer, message) in [
        ("01", "B001-1", Some(SENDER), "invalid format"),
        ("01", "F001-0", Some(SENDER), "invalid format"),
        ("01", "F001-1", None, "RUC of the issuer"),
        ("01", "F001-1", Some(OTHER), "must be issued by"),
        ("12", "SINGUION", Some(SENDER), "invalid format"),
        ("50", "118-2026-10-1", None, "not supported"),
        ("31", "V001-1", None, "not supported"),
        ("80", "123", None, "require an item with tariff code"),
    ] {
        rejects("sale_private", message, |guide| {
            guide.related_documents = vec![related(code, id, issuer)]
        });
    }
    rejects("sale_private", "repeated", |guide| {
        let document = guide.related_documents[0].clone();
        guide.related_documents.push(document)
    });
    rejects("sale_private", "between 1 and 9999", |guide| {
        guide.items.clear()
    });
    rejects("sale_private", "quantity", |guide| {
        guide.items[0].quantity = dec!(0)
    });
    rejects("sale_private", "normalized goods", |guide| {
        guide.items[0].normalized = true
    });
}

#[test]
fn parser_refuses_data_it_cannot_represent() {
    let xml = sample("sale_private").xml().unwrap();
    let port = xml.replace(
        "</cac:Shipment>",
        "<cac:FirstArrivalPortLocation><cbc:ID>CLL</cbc:ID></cac:FirstArrivalPortLocation></cac:Shipment>",
    );
    assert!(greenter::parse::sender_despatch(&port).is_err());
    assert!(greenter::parse::sender_despatch(&xml.replace(
        ">09</cbc:DespatchAdviceTypeCode>",
        ">31</cbc:DespatchAdviceTypeCode>"
    ))
    .is_err());
}
