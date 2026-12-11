use chrono::NaiveDate;
use greenter::{Certificate, Client, Company, Document, Invoice, Item, TaxAffectation};
use rust_decimal_macros::dec;

fn invoice() -> Invoice {
    Invoice::builder(
        "F001-1",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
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
    .add_item(Item {
        description: "ITEM DEMO".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: dec!(18),
        tax_code: "10".into(),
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
    })
    .build()
    .unwrap()
}

#[test]
fn signature_requires_a_certificate() {
    let xml = invoice().xml().unwrap();
    assert!(xml.contains("<ext:ExtensionContent/>"));
}

#[test]
#[ignore = "requires GREENTER_TEST_PFX and GREENTER_TEST_PFX_PASSWORD"]
fn signs_invoice_and_places_signature_inside_ubl_extension() {
    let pfx = std::fs::read(std::env::var("GREENTER_TEST_PFX").unwrap()).unwrap();
    let password = std::env::var("GREENTER_TEST_PFX_PASSWORD").unwrap();
    let certificate = Certificate::from_pfx(&pfx, &password).unwrap();
    let signed = greenter::sign::sign_xml(&invoice().xml().unwrap(), &certificate).unwrap();
    assert!(signed.contains("<ext:ExtensionContent><ds:Signature"));
    assert!(signed.contains("<ds:SignatureValue>"));
    assert!(signed.contains("<ds:DigestValue>"));
}
