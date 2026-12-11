use chrono::NaiveDate;
use greenter::{Company, DocumentReference, Greenter, Summary, SummaryDetail, SunatEnvironment};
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
    let detail = SummaryDetail {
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
        exonerated: dec!(0),
        unaffected: dec!(0),
        exported: dec!(0),
        free: dec!(0),
        free_taxed: dec!(0),
        free_exonerated: dec!(0),
        free_unaffected: dec!(0),
        free_exported: dec!(0),
        free_igv: dec!(0),
        isc: dec!(0),
        icbper: dec!(0),
        other_taxes: dec!(0),
        other_charges: dec!(0),
        reference: None,
    };
    let mut summary = Summary {
        xml_id: env::var("GREENTER_SUMMARY_ID").unwrap_or_else(|_| "20261211-2".into()),
        generation_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        summary_date: NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
        currency: "PEN".into(),
        company,
        details: vec![detail.clone()],
    };
    if env::var_os("GREENTER_SUMMARY_R2").is_some() {
        let mut mixed = detail.clone();
        mixed.id = "B001-901".into();
        mixed.total = dec!(58);
        mixed.taxable = dec!(0);
        mixed.igv = dec!(0);
        mixed.exonerated = dec!(40);
        mixed.unaffected = dec!(15);
        mixed.free_taxed = if env::var_os("GREENTER_SUMMARY_FREE").is_some() {
            dec!(20)
        } else {
            dec!(0)
        };
        mixed.icbper = dec!(1);
        mixed.other_charges = dec!(2);
        let mut note = detail;
        note.document_type = "07".into();
        note.id = "BC01-901".into();
        note.total = dec!(11.80);
        note.taxable = dec!(10);
        note.igv = dec!(1.80);
        note.reference = Some(DocumentReference {
            id: "B001-901".into(),
            document_type: "03".into(),
        });
        summary.details = vec![mixed, note];
    }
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
