//! SUNAT electronic invoicing primitives for Rust.
//!
//! # Ejemplo
//!
//! ```no_run
//! use greenter::{
//!     dec, Address, Client, Company, Date, Greenter, Invoice, Item, SunatEnvironment,
//!     TaxAffectation,
//! };
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let pfx = std::fs::read("certificado.pfx")?;
//!
//!     let documento = Invoice::builder(
//!         "F001-1",
//!         Date::constant(2026, 1, 15),
//!         Company {
//!             ruc: "20000000001".into(),
//!             name: "EMPRESA DEMO S.A.C.".into(),
//!             commercial_name: None,
//!             telephone: None,
//!             email: None,
//!             address: Some(Address {
//!                 ubigeo: Some("150101".into()),
//!                 street: "AV. DEMO 123".into(),
//!                 city: Some("LIMA".into()),
//!                 urbanization: None,
//!                 country_subdivision: Some("LIMA".into()),
//!                 district: None,
//!                 country: "PE".into(),
//!             }),
//!         },
//!         Client {
//!             document_type: "6".into(),
//!             document_number: "20000000001".into(),
//!             name: "CLIENTE DEMO".into(),
//!             commercial_name: None,
//!             address: None,
//!         },
//!     )
//!     .add_item(Item {
//!         description: "Servicio de demostración".into(),
//!         quantity: dec!(1),
//!         unit_code: "NIU".into(),
//!         unit_price: dec!(100),
//!         tax_percent: dec!(18),
//!         tax_affectation: TaxAffectation::Taxed,
//!         product_code: None,
//!         gtin: None,
//!         sunat_code: None,
//!         attributes: vec![],
//!         charges: vec![],
//!         discounts: vec![],
//!         isc_amount: None,
//!         icbper_amount: None,
//!         other_tax_amount: None,
//!         cargo_transport: None,
//!     })
//!     .build()?;
//!
//!     let sunat = Greenter::builder()
//!         .environment(SunatEnvironment::Beta)
//!         .pfx(&pfx, "contraseña-del-pfx")?
//!         .clave_sol("20000000001", "MODDATOS", "moddatos")
//!         .build()?;
//!
//!     let resultado = sunat.send(&documento).await?;
//!     println!("Aceptado: {}", resultado.success);
//!     Ok(())
//! }
//! ```

pub mod catalog;
pub mod cdr;
pub mod client;
pub mod despatch;
pub mod endpoint;
pub mod error;
pub mod letters;
pub mod model;
pub mod parse;
pub mod qr;
#[cfg(feature = "report")]
pub mod report;
pub mod sign;
pub mod ubl;
pub mod validation;

pub use catalog::{
    sunat_error_description, AllowanceChargeReason, CreditNoteReason, Currency, DebitNoteReason,
    DocumentIdType, DocumentType, OperationType, PaymentMethod, TaxAffectation,
};
pub use client::{
    BillResult, Greenter, GreenterBuilder, StatusCdrResult, StatusResult, TicketResult,
};
pub use despatch::{
    Carrier, DespatchItem, DespatchPoint, Driver, Establishment, RelatedDocument, SenderDespatch,
    Shipment, TransferReason, Transport, Trip, Vehicle, WeightUnit,
};
pub use endpoint::SunatEnvironment;
pub use error::{GreenterError, Result};
pub use jiff::civil::Date;
pub use model::*;
pub use parse::ParsedDocument;
#[cfg(feature = "report")]
pub use report::{PageFormat, ReportOptions};
pub use rust_decimal::Decimal;
pub use rust_decimal_macros::dec;
pub use sign::{Certificate, SignedDocument};
pub use ubl::Document;
