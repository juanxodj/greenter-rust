//! SUNAT electronic invoicing primitives for Rust.

pub mod catalog;
pub mod cdr;
pub mod client;
pub mod endpoint;
pub mod error;
pub mod model;
pub mod sign;
pub mod ubl;
pub mod validation;

pub use catalog::{
    sunat_error_description, AllowanceChargeReason, CreditNoteReason, Currency, DebitNoteReason,
    DocumentIdType, DocumentType, OperationType, PaymentMethod, TaxAffectation,
};
pub use client::{BillResult, Greenter, GreenterBuilder, StatusResult, TicketResult};
pub use endpoint::SunatEnvironment;
pub use error::{GreenterError, Result};
pub use model::*;
pub use rust_decimal::Decimal;
pub use sign::Certificate;
pub use ubl::Document;
