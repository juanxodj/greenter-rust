use greenter::{Address, Client, Company, Greenter, Item, SunatEnvironment, TaxAffectation};
use rust_decimal_macros::dec;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx_path = env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    });
    let pfx_password = env::var("GREENTER_PFX_PASSWORD").unwrap_or_else(|_| "10703410001".into());
    let pfx = fs::read(pfx_path)?;

    let company = Company {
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
    };
    let client = Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "CLIENTE DEMO".into(),
        commercial_name: None,
        address: None,
    };
    let invoice =
        greenter::Invoice::builder("F001-1", jiff::civil::date(2026, 12, 11), company, client)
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
        .pfx(&pfx, &pfx_password)?
        .clave_sol(
            "10703410001",
            "MODDATOS",
            env::var("GREENTER_SOL_PASSWORD").unwrap_or_else(|_| "moddatos".into()),
        )
        .build()?;

    let signed = see.signed_xml(&invoice)?;
    let mut verifier = cpeforge_xmldsig::sunat::SignedXml::new();
    if !verifier.verify_xml(&signed)? {
        return Err("la firma XML no pudo verificarse localmente".into());
    }
    fs::create_dir_all("out")?;
    fs::write("out/10703410001-01-F001-1-signed.xml", &signed)?;
    println!("XML firmado escrito en out/10703410001-01-F001-1-signed.xml");

    if env::args().any(|arg| arg == "--send") {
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
    } else {
        println!("Modo local. Usa --send para llamar al endpoint BETA.");
    }
    Ok(())
}
