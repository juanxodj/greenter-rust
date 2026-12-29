//! Manual SUNAT BETA smoke test. Run only with demo credentials in the environment.
use greenter::{
    BillResult, Client, Company, Greenter, Invoice, Item, Note, NoteKind, SunatEnvironment,
    TaxAffectation,
};
use jiff::{tz::TimeZone, Timestamp};
use rust_decimal_macros::dec;
use std::{env, fs, time::SystemTime};

fn item(affectation: TaxAffectation) -> Item {
    Item {
        description: "SERVICIO DE PRUEBA".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: dec!(18),
        tax_affectation: affectation,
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

fn check(name: &str, result: BillResult) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(cdr) = &result.cdr {
        println!("{name}: CDR {:?}: {:?}", cdr.code, cdr.description);
    }
    if let Some(error) = &result.error {
        eprintln!("{name}: SOAP {}: {}", error.code, error.message);
    }
    if !result.success || result.cdr.as_ref().and_then(|cdr| cdr.code.as_deref()) != Some("0") {
        return Err(format!("{name}: SUNAT BETA did not accept the document").into());
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = fs::read(env::var("GREENTER_PFX")?)?;
    let ruc = env::var("GREENTER_SOL_RUC")?;
    let user = env::var("GREENTER_SOL_USER")?;
    let see = Greenter::builder()
        .environment(SunatEnvironment::Beta)
        .pfx(&pfx, &env::var("GREENTER_PFX_PASSWORD")?)?
        .clave_sol(&ruc, &user, env::var("GREENTER_SOL_PASSWORD")?)
        .build()?;
    let company = Company {
        ruc,
        name: "TU EMPRESA S.A.".into(),
        commercial_name: None,
        telephone: None,
        email: None,
        address: None,
    };
    let client = Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "CLIENTE DEMO".into(),
        commercial_name: None,
        address: None,
    };
    let date = Timestamp::now().to_zoned_datetime(TimeZone::UTC).date();
    let base = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs()
        % 80_000_000
        + 10_000_000;
    let selected = env::var("GREENTER_BETA_CASE").unwrap_or_else(|_| "all".into());

    for (offset, name, affectation) in [
        (0, "exonerada", TaxAffectation::Exonerated),
        (1, "inafecta", TaxAffectation::Unaffected),
        (2, "gratuita", TaxAffectation::TaxedPrize),
    ] {
        if selected != "all" && selected != name {
            continue;
        }
        let invoice = Invoice::builder(
            format!("F001-{}", base + offset),
            date,
            company.clone(),
            client.clone(),
        )
        .add_item(item(affectation))
        .build()?;
        check(name, see.send(&invoice).await?)?;
    }
    if selected != "all" && selected != "nota" {
        return Ok(());
    }
    // The referenced receipt must exist in the demo issuer's BETA account.
    let note = Note::builder(
        format!("BC01-{}", base + 3),
        date,
        company,
        client,
        NoteKind::Credit,
        env::var("GREENTER_BETA_RECEIPT")?,
    )
    .reference_type("03")
    .reason("ANULACION DE LA OPERACION")
    .add_item(item(TaxAffectation::Taxed))
    .build()?;
    check("nota sobre boleta", see.send(&note).await?)?;
    Ok(())
}
