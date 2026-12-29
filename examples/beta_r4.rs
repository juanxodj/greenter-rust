//! Manual SUNAT BETA smoke test for withholding, perception and reversion.
//! Run only with demo credentials in the environment.
use greenter::{
    BillResult, Client, Company, DocumentType, Greenter, Payment, Perception, PerceptionDetail,
    Retention, RetentionDetail, Reversion, SunatEnvironment, VoidedDetail,
};
use jiff::{tz::TimeZone, Timestamp};
use rust_decimal_macros::dec;
use std::{env, fs, time::SystemTime};

fn check(name: &str, result: &BillResult) -> Result<(), Box<dyn std::error::Error>> {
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

fn split_id(id: &str) -> (String, u64) {
    let (series, number) = id.split_once('-').unwrap();
    (series.to_owned(), number.parse().unwrap())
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
    let provider = Client {
        document_type: "6".into(),
        document_number: "20000000001".into(),
        name: "PROVEEDOR DEMO".into(),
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

    if selected == "all" || selected == "retencion" {
        let retention = Retention {
            id: format!("R001-{base}"),
            issue_date: date,
            issue_time: Some("10:30:00".into()),
            company: company.clone(),
            provider: provider.clone(),
            regime: "01".into(),
            percent: dec!(3),
            retained_amount: dec!(6.30),
            paid_amount: dec!(203.70),
            observation: None,
            rounding: None,
            details: vec![RetentionDetail {
                document_type: "01".into(),
                document_id: "F001-1".into(),
                issue_date: date,
                total_amount: dec!(210),
                currency: "PEN".into(),
                payments: vec![Payment {
                    number: Some(1),
                    currency: "PEN".into(),
                    amount: dec!(210),
                    date,
                }],
                retention_date: Some(date),
                retained_amount: Some(dec!(6.30)),
                payable_amount: Some(dec!(203.70)),
                exchange_rate: None,
            }],
        };
        let result = see.send_retention(&retention).await?;
        check("retencion", &result)?;
    }

    if selected == "all" || selected == "percepcion" {
        let perception = Perception {
            id: format!("P001-{base}"),
            issue_date: date,
            issue_time: Some("10:30:00".into()),
            company: company.clone(),
            provider: provider.clone(),
            regime: "01".into(),
            percent: dec!(2),
            perceived_amount: dec!(4),
            collected_amount: dec!(204),
            observation: None,
            rounding: None,
            exceptional_indicator: None,
            details: vec![PerceptionDetail {
                document_type: "01".into(),
                document_id: "F001-1".into(),
                issue_date: date,
                total_amount: dec!(200),
                currency: "PEN".into(),
                collections: vec![Payment {
                    number: Some(1),
                    currency: "PEN".into(),
                    amount: dec!(200),
                    date,
                }],
                perception_date: Some(date),
                perceived_amount: Some(dec!(4)),
                collectible_amount: Some(dec!(204)),
                exchange_rate: None,
            }],
        };
        let result = see.send_perception(&perception).await?;
        check("percepcion", &result)?;
    }

    if selected == "all" || selected == "reversion" {
        let (retention_series, retention_number) = split_id(&format!("R001-{base}"));
        let (perception_series, perception_number) = split_id(&format!("P001-{base}"));
        for (index, (name, document_type, serie, correlativo)) in [
            (
                "reversion retencion",
                DocumentType::Withholding,
                retention_series,
                retention_number,
            ),
            (
                "reversion percepcion",
                DocumentType::Perception,
                perception_series,
                perception_number,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let reversion = Reversion {
                xml_id: format!(
                    "{}-{:04}",
                    date.strftime("%Y%m%d"),
                    (base as usize + index) % 10_000
                ),
                generation_date: date,
                communication_date: date,
                company: company.clone(),
                details: vec![VoidedDetail {
                    document_type,
                    serie,
                    correlativo,
                    reason: "ERROR DE SISTEMA".into(),
                }],
            };
            let result = see.send_reversion(&reversion).await?;
            println!(
                "{name}: success {}, ticket {:?}",
                result.success, result.ticket
            );
            if let Some(error) = &result.error {
                eprintln!("{name}: SOAP {}: {}", error.code, error.message);
            }
            if let Some(ticket) = result.ticket {
                let status = see.get_status_reversion(&ticket).await?;
                println!(
                    "{name}: status success {}, code {:?}, message {:?}",
                    status.success, status.code, status.message
                );
                if !status.success {
                    return Err(format!("{name}: SUNAT BETA did not accept the reversion").into());
                }
            }
        }
    }

    Ok(())
}
