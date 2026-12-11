use chrono::NaiveDate;
use greenter::{
    Client, Company, DespatchReference, Document, Greenter, Invoice, Item, SunatEnvironment,
    TaxAffectation,
};
use rust_decimal_macros::dec;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = fs::read(env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    }))?;
    let document = Invoice::builder(
        "F001-2",
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        Company {
            ruc: "10703410001".into(),
            name: "TU EMPRESA S.A.".into(),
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
    .despatch(DespatchReference {
        id: "T001-99".into(),
        document_type: "09".into(),
    })
    .add_item(Item {
        description: "SERVICIO DE DEMOSTRACION".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: dec!(18),
        tax_code: "10".into(),
        tax_affectation: TaxAffectation::Taxed,
        product_code: Some("SERV-001".into()),
        gtin: None,
        sunat_code: None,
        attributes: vec![],
        charges: vec![],
        discounts: vec![],
        isc_amount: None,
        icbper_amount: None,
        other_tax_amount: None,
    })
    .build()?;
    fs::write("/tmp/greenter-advanced.xml", document.xml()?)?;
    let sunat = Greenter::builder()
        .environment(SunatEnvironment::Beta)
        .pfx(&pfx, "10703410001")?
        .clave_sol(
            "10703410001",
            "MODDATOS",
            env::var("GREENTER_SOL_PASSWORD").unwrap_or_else(|_| "moddatos".into()),
        )
        .build()?;
    let runtime = tokio::runtime::Runtime::new()?;
    let result = runtime.block_on(sunat.send(&document))?;
    println!("SUNAT success: {}", result.success);
    if let Some(cdr) = result.cdr {
        println!(
            "CDR {}: {}",
            cdr.code.unwrap_or_default(),
            cdr.description.unwrap_or_default()
        );
    }
    if let Some(error) = result.error {
        println!("SUNAT error {}: {}", error.code, error.message);
    }
    Ok(())
}
