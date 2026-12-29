//! Manual SUNAT BETA smoke test for global base adjustments and RC free amounts.
//! Run only with demo credentials in the environment.
use greenter::{
    AllowanceCharge, BillResult, Client, Company, Greenter, Invoice, Item, PrepaidPayment, Summary,
    SummaryDetail, SummaryFree, SunatEnvironment, TaxAffectation,
};
use jiff::{tz::TimeZone, Timestamp};
use rust_decimal_macros::dec;
use std::{env, fs, time::SystemTime};

fn item_for(affectation: TaxAffectation) -> Item {
    Item {
        description: "SERVICIO DE PRUEBA".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: if matches!(affectation, TaxAffectation::Taxed) {
            dec!(18)
        } else {
            dec!(0)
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

fn item() -> Item {
    item_for(TaxAffectation::Taxed)
}

fn print_bill(name: &str, result: &BillResult) {
    if let Some(cdr) = &result.cdr {
        println!("{name}: CDR {:?}: {:?}", cdr.code, cdr.description);
    }
    if let Some(error) = &result.error {
        println!("{name}: SOAP {}: {}", error.code, error.message);
    }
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

    if selected == "all" || selected == "descuento" {
        let invoice = Invoice::builder(
            format!("F001-{}", base),
            date,
            company.clone(),
            client.clone(),
        )
        .discount(AllowanceCharge {
            reason_code: "02".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .charge(AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .add_item(item())
        .build()?;
        let result = see.send(&invoice).await?;
        print_bill("descuento global 02", &result);
    }

    if selected == "all" || selected == "cargo" {
        let invoice = Invoice::builder(
            format!("F001-{}", base + 1),
            date,
            company.clone(),
            client.clone(),
        )
        .charge(AllowanceCharge {
            reason_code: "49".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .discount(AllowanceCharge {
            reason_code: "03".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .add_item(item())
        .build()?;
        let result = see.send(&invoice).await?;
        print_bill("cargo global 49", &result);
    }

    if selected == "all" || selected == "mixto" {
        let invoice = Invoice::builder(
            format!("F001-{}", base + 2),
            date,
            company.clone(),
            client.clone(),
        )
        .discount(AllowanceCharge {
            reason_code: "02".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .charge(AllowanceCharge {
            reason_code: "50".into(),
            amount: dec!(5),
            base_amount: dec!(100),
            factor: Some(dec!(0.05)),
        })
        .add_item(item())
        .add_item(item_for(TaxAffectation::Exonerated))
        .build()?;
        let result = see.send(&invoice).await?;
        print_bill("mixto gravado/exonerado", &result);
    }

    if selected == "all" || selected == "anticipo" {
        let advance = env::var("GREENTER_BETA_ADVANCE").unwrap_or_else(|_| "F001-47025624".into());
        let invoice = Invoice::builder(
            format!("F001-{}", base + 3),
            date,
            company.clone(),
            client.clone(),
        )
        .discount(AllowanceCharge {
            reason_code: "04".into(),
            amount: dec!(10),
            base_amount: dec!(100),
            factor: Some(dec!(0.10)),
        })
        .prepaid_payment(PrepaidPayment {
            document_id: advance,
            document_type: "02".into(),
            amount: dec!(11.80),
        })
        .add_item(item())
        .build()?;
        let result = see.send(&invoice).await?;
        print_bill("descuento anticipo 04", &result);
    }

    if selected == "all" || selected == "free_mixed" {
        let mut taxed_free = item_for(TaxAffectation::TaxedBonus);
        taxed_free.tax_percent = dec!(18);
        let mut unaffected_free = item_for(TaxAffectation::UnaffectedFree);
        unaffected_free.unit_price = dec!(50);
        let invoice = Invoice::builder(
            format!("F001-{}", base + 4),
            date,
            company.clone(),
            client.clone(),
        )
        .add_item(item())
        .add_item(taxed_free)
        .add_item(unaffected_free)
        .build()?;
        let result = see.send(&invoice).await?;
        print_bill("gratuitos mixtos 15/37", &result);
    }

    let free_cases = [
        (
            "free05",
            SummaryFree {
                combined: dec!(20),
                ..SummaryFree::default()
            },
        ),
        (
            "free06",
            SummaryFree {
                taxed: dec!(20),
                ..SummaryFree::default()
            },
        ),
        (
            "free07",
            SummaryFree {
                exonerated: dec!(20),
                ..SummaryFree::default()
            },
        ),
        (
            "free08",
            SummaryFree {
                unaffected: dec!(20),
                ..SummaryFree::default()
            },
        ),
        (
            "free09",
            SummaryFree {
                exported: dec!(20),
                ..SummaryFree::default()
            },
        ),
    ];
    for (index, (name, free)) in free_cases.into_iter().enumerate() {
        if selected != "all" && selected != name {
            continue;
        }
        if name == "free05" && date >= jiff::civil::date(2027, 1, 1) {
            println!("free05: omitido, SUNAT deshabilitó el código 05 el 01/01/2027");
            continue;
        }
        let summary = Summary {
            xml_id: format!(
                "{}-{:04}",
                date.strftime("%Y%m%d"),
                (base + index as u64) % 10_000
            ),
            generation_date: date,
            summary_date: date,
            currency: "PEN".into(),
            company: company.clone(),
            details: vec![SummaryDetail {
                document_type: "03".into(),
                id: format!("B001-{}", base + 20 + index as u64),
                customer_document_type: Some("1".into()),
                customer_document_number: Some("99999999".into()),
                customer_name: Some("CLIENTE DEMO".into()),
                status: "1".into(),
                total: dec!(118),
                taxable: dec!(100),
                igv: dec!(18),
                igv_percent: dec!(18),
                exonerated: dec!(0),
                unaffected: dec!(0),
                exported: dec!(0),
                free,
                isc: dec!(0),
                icbper: dec!(0),
                other_taxes: dec!(0),
                other_charges: dec!(0),
                reference: None,
            }],
        };
        let result = see.send_summary(&summary).await?;
        println!(
            "{name}: success {}, ticket {:?}",
            result.success, result.ticket
        );
        if let Some(error) = &result.error {
            println!("{name}: SOAP {}: {}", error.code, error.message);
        }
        if let Some(ticket) = result.ticket {
            let status = see.get_status(&ticket).await?;
            println!(
                "{name}: status success {}, code {:?}, message {:?}",
                status.success, status.code, status.message
            );
        }
    }

    Ok(())
}
