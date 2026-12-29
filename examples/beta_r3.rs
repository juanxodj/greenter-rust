//! Manual SUNAT BETA smoke test for export, contingency, ICBPER, detraction
//! and credit payment. Run only with demo credentials in the environment.
use greenter::{
    BillResult, Client, Company, Currency, Detraccion, Greenter, Invoice, Item, OperationType,
    PaymentInstallment, SunatEnvironment, TaxAffectation,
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
        tax_percent: if matches!(
            affectation,
            TaxAffectation::Export | TaxAffectation::Exonerated | TaxAffectation::Unaffected
        ) {
            dec!(0)
        } else {
            dec!(18)
        },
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
    let pfx = fs::read(env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    }))?;
    let ruc = env::var("GREENTER_SOL_RUC").unwrap_or_else(|_| "10703410001".into());
    let user = env::var("GREENTER_SOL_USER").unwrap_or_else(|_| "10703410001MODDATOS".into());
    let password = env::var("GREENTER_SOL_PASSWORD").unwrap_or_else(|_| "moddatos".into());
    let pfx_password = env::var("GREENTER_PFX_PASSWORD").unwrap_or_else(|_| ruc.clone());
    let see = Greenter::builder()
        .environment(SunatEnvironment::Beta)
        .pfx(&pfx, &pfx_password)?
        .clave_sol(&ruc, &user, &password)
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

    if selected == "all" || selected == "exportacion" {
        let invoice = Invoice::builder(
            format!("F001-{}", base),
            date,
            company.clone(),
            Client {
                document_type: "0".into(),
                document_number: "-".into(),
                name: "CLIENTE EXTRANJERO".into(),
                commercial_name: None,
                address: None,
            },
        )
        .currency(Currency::Usd)
        .operation_type(OperationType::Export)
        .add_item(item(TaxAffectation::Export))
        .build()?;
        check("exportacion", see.send(&invoice).await?)?;
    }

    if selected == "all" || selected == "contingencia" {
        let invoice = Invoice::builder(
            format!("0001-{}", base + 1),
            date,
            company.clone(),
            client.clone(),
        )
        .add_item(item(TaxAffectation::Taxed))
        .build()?;
        check("contingencia", see.send(&invoice).await?)?;
    }

    if selected == "all" || selected == "icbper" {
        let mut line = item(TaxAffectation::Taxed);
        line.icbper_amount = Some(dec!(0.50));
        let invoice = Invoice::builder(
            format!("F001-{}", base + 2),
            date,
            company.clone(),
            client.clone(),
        )
        .add_item(line)
        .build()?;
        check("icbper", see.send(&invoice).await?)?;
    }

    if selected == "all" || selected == "detraccion" {
        let invoice = Invoice::builder(
            format!("F001-{}", base + 3),
            date,
            company.clone(),
            client.clone(),
        )
        .operation_type(OperationType::Custom("1001".into()))
        .detraccion(Detraccion {
            payment_code: "001".into(),
            bank_account: "0004-3342343243".into(),
            good_service_code: "037".into(),
            percent: dec!(4),
            amount: dec!(4.72),
        })
        .legend("2006", "Operación sujeta a detracción")
        .add_item(item(TaxAffectation::Taxed))
        .build()?;
        check("detraccion", see.send(&invoice).await?)?;
    }

    if selected == "all" || selected == "credito" {
        let invoice = Invoice::builder(
            format!("F001-{}", base + 4),
            date,
            company.clone(),
            client.clone(),
        )
        .installment(PaymentInstallment {
            amount: dec!(118),
            due_date: Some(date.tomorrow()?),
            currency: None,
        })
        .add_item(item(TaxAffectation::Taxed))
        .build()?;
        check("credito", see.send(&invoice).await?)?;
    }

    Ok(())
}
