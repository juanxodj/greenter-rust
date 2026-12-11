use chrono::NaiveDate;
use greenter::{Company, Greenter, Summary, SummaryDetail, SunatEnvironment};
use rust_decimal_macros::dec;
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = fs::read(env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    }))?;
    let company = Company {
        ruc: "10703410001".into(),
        name: "TU EMPRESA S.A.".into(),
        commercial_name: None,
        telephone: None,
        email: None,
        address: None,
    };
    let summary = Summary {
        xml_id: "20261211-2".into(),
        generation_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        summary_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        currency: "PEN".into(),
        company,
        details: vec![SummaryDetail {
            document_type: "03".into(),
            id: "B001-1".into(),
            customer_document_type: Some("1".into()),
            customer_document_number: Some("99999999".into()),
            customer_name: Some("CLIENTE DEMO".into()),
            status: "1".into(),
            total: dec!(118),
            taxable: dec!(100),
            igv: dec!(18),
            igv_percent: dec!(18),
        }],
    };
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
    let result = runtime.block_on(see.send_summary(&summary))?;
    println!(
        "Summary success: {}, ticket: {:?}",
        result.success, result.ticket
    );
    if let Some(ticket) = result.ticket {
        let status = runtime.block_on(see.get_status(&ticket))?;
        println!(
            "Status success: {}, code: {:?}, message: {:?}",
            status.success, status.code, status.message
        );
    }
    if let Some(error) = result.error {
        println!("SUNAT error {}: {}", error.code, error.message);
    }
    Ok(())
}
