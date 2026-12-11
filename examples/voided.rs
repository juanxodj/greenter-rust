use chrono::NaiveDate;
use greenter::{Company, Greenter, SunatEnvironment, Voided, VoidedDetail};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = fs::read(env::var("GREENTER_PFX").unwrap_or_else(|_| {
        "/Users/juansanchez/Downloads/LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx".into()
    }))?;
    let document = Voided {
        xml_id: "20261211-1".into(),
        generation_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        communication_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        company: Company {
            ruc: "10703410001".into(),
            name: "TU EMPRESA S.A.".into(),
            commercial_name: None,
            telephone: None,
            email: None,
            address: None,
        },
        details: vec![VoidedDetail {
            document_type: "01".into(),
            serie: "F001".into(),
            correlativo: 1,
            reason: "Error de prueba".into(),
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
    let result = runtime.block_on(see.send_summary(&document))?;
    println!(
        "Voided success: {}, ticket: {:?}",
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
