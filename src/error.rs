use thiserror::Error;

pub type Result<T> = std::result::Result<T, GreenterError>;

#[derive(Debug, Error)]
pub enum GreenterError {
    #[error("invalid document: {0}")]
    Validation(String),
    #[error("XML error: {0}")]
    Xml(String),
    #[error("signature error: {0}")]
    Signature(String),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("cryptography error: {0}")]
    Crypto(String),
    #[error("CDR error: {0}")]
    Cdr(String),
    #[error("SUNAT SOAP fault {code}: {message}")]
    SoapFault { code: String, message: String },
}
