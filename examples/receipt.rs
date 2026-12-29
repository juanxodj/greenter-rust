use greenter::{
    Address, Client, Company, Greenter, Invoice, Item, SunatEnvironment, TaxAffectation,
};
use rust_decimal_macros::dec;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = fs::read(env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    }))?;
    let invoice = Invoice::builder(
        "B001-1",
        jiff::civil::date(2026, 12, 11),
        Company {
            ruc: "10703410001".into(),
            name: "TU EMPRESA S.A.".into(),
            commercial_name: None,
            telephone: None,
            email: None,
            address: Some(Address {
                ubigeo: Some("150101".into()),
                street: "AV. DEMO 123".into(),
                city: Some("LIMA".into()),
                urbanization: None,
                country_subdivision: Some("LIMA".into()),
                district: None,
                country: "PE".into(),
            }),
        },
        Client {
            document_type: "1".into(),
            document_number: "99999999".into(),
            name: "CLIENTE DEMO".into(),
            commercial_name: None,
            address: None,
        },
    )
    .boleta()
    .add_item(Item {
        description: "SERVICIO DE DEMOSTRACION".into(),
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
    .build()?;
    let see = Greenter::builder()
        .environment(SunatEnvironment::Beta)
        .pfx(&pfx, "10703410001")?
        .clave_sol(
            "10703410001",
            "MODDATOS",
            env::var("GREENTER_SOL_PASSWORD").unwrap_or_else(|_| "moddatos".into()),
        )
        .build()?;
    let runtime = tokio::runtime::Runtime::new()?;
    let result = runtime.block_on(see.send(&invoice))?;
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
