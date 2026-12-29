use greenter::{Certificate, Client, Company, Document, Invoice, Item, TaxAffectation};
use rust_decimal_macros::dec;

fn invoice() -> Invoice {
    Invoice::builder(
        "F001-1",
        jiff::civil::date(2026, 12, 11),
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
    .add_item(Item {
        description: "ITEM DEMO".into(),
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
    let invoice = invoice();
    let signed = greenter::sign::sign_document(&invoice.xml().unwrap(), &certificate).unwrap();
    assert!(signed.xml.contains("<ext:ExtensionContent><ds:Signature"));
    assert!(signed.xml.contains("<ds:SignatureValue>"));
    assert!(signed.xml.contains("<ds:DigestValue>"));
    assert!(!signed.digest_value.is_empty());
    let qr = invoice.qr_string(&signed.digest_value).unwrap();
    assert!(qr.ends_with(&format!("|{}", signed.digest_value)));
}
