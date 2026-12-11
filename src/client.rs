use crate::{
    cdr,
    endpoint::SunatEnvironment,
    error::{GreenterError, Result},
    model::{CdrResponse, Invoice, Note},
    sign::{self, Certificate},
    ubl::Document,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{write::DeflateEncoder, Compression};
use quick_xml::escape::escape;
use quick_xml::{events::Event, Reader};
use reqwest::header::CONTENT_TYPE;
use std::io::Write;

#[derive(Debug, Clone)]
pub struct BillResult {
    pub success: bool,
    pub cdr: Option<CdrResponse>,
    pub cdr_zip: Option<String>,
    pub error: Option<SunatError>,
}
#[derive(Debug, Clone)]
pub struct SunatError {
    pub code: String,
    pub message: String,
}

impl SunatError {
    pub fn summary(&self) -> Option<&'static str> {
        crate::catalog::sunat_error_description(&self.code)
    }
}
#[derive(Debug, Clone)]
pub struct TicketResult {
    pub success: bool,
    pub ticket: Option<String>,
    pub error: Option<SunatError>,
}
#[derive(Debug, Clone)]
pub struct StatusResult {
    pub success: bool,
    pub code: Option<String>,
    pub message: Option<String>,
    pub cdr: Option<CdrResponse>,
}

pub struct GreenterBuilder {
    environment: SunatEnvironment,
    certificate: Option<Certificate>,
    username: Option<String>,
    password: Option<String>,
}
pub struct Greenter {
    environment: SunatEnvironment,
    certificate: Certificate,
    username: String,
    password: String,
    http: reqwest::Client,
    #[cfg(feature = "blocking")]
    blocking_http: reqwest::blocking::Client,
}

impl Greenter {
    pub fn builder() -> GreenterBuilder {
        GreenterBuilder {
            environment: SunatEnvironment::Homologation,
            certificate: None,
            username: None,
            password: None,
        }
    }
    pub fn signed_xml<D: Document>(&self, document: &D) -> Result<String> {
        sign::sign_xml(&document.xml()?, &self.certificate)
    }
    pub async fn send<D: Document>(&self, document: &D) -> Result<BillResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let zipped = zip_xml(&format!("{filename}.xml"), xml.as_bytes())?;
        let content = STANDARD.encode(zipped);
        let envelope = soap_envelope(
            "sendBill",
            &self.username,
            &self.password,
            &format!("{filename}.zip"),
            &content,
        );
        let response = self
            .http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .body(envelope)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed
                .fault
                .unwrap_or_else(|| (status.to_string(), body.clone()));
            return Err(GreenterError::SoapFault { code, message });
        }
        if let Some(cdr_zip) = parsed.application_response {
            let cdr = cdr::read_cdr_zip(&cdr_zip)?;
            return Ok(BillResult {
                success: cdr.is_accepted(),
                cdr: Some(cdr),
                cdr_zip: Some(cdr_zip),
                error: None,
            });
        }
        if let Some((code, message)) = parsed.fault {
            return Ok(BillResult {
                success: false,
                cdr: None,
                cdr_zip: None,
                error: Some(SunatError { code, message }),
            });
        }
        Err(GreenterError::Cdr(
            "SUNAT response has no applicationResponse".into(),
        ))
    }
    pub async fn send_summary<D: Document>(&self, document: &D) -> Result<TicketResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let response = self
            .http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .body(soap_envelope(
                "sendSummary",
                &self.username,
                &self.password,
                &format!("{filename}.zip"),
                &content,
            ))
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed.fault.unwrap_or_else(|| (status.to_string(), body));
            return Err(GreenterError::SoapFault { code, message });
        }
        Ok(TicketResult {
            success: parsed.ticket.is_some(),
            ticket: parsed.ticket,
            error: parsed
                .fault
                .map(|(code, message)| SunatError { code, message }),
        })
    }
    pub async fn get_status(&self, ticket: &str) -> Result<StatusResult> {
        let response = self
            .http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "getStatus")
            .body(status_envelope(&self.username, &self.password, ticket))
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed.fault.unwrap_or_else(|| (status.to_string(), body));
            return Err(GreenterError::SoapFault { code, message });
        }
        let cdr = parsed
            .application_response
            .as_deref()
            .map(cdr::read_cdr_zip)
            .transpose()?;
        Ok(StatusResult {
            success: parsed.status_code.as_deref() == Some("0"),
            code: parsed.status_code,
            message: parsed.status_message,
            cdr,
        })
    }
    #[cfg(feature = "blocking")]
    pub fn send_blocking<D: Document>(&self, document: &D) -> Result<BillResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let response = self
            .blocking_http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .body(soap_envelope(
                "sendBill",
                &self.username,
                &self.password,
                &format!("{filename}.zip"),
                &content,
            ))
            .send()?;
        let status = response.status();
        let body = response.text()?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed
                .fault
                .unwrap_or_else(|| (status.to_string(), body.clone()));
            return Err(GreenterError::SoapFault { code, message });
        }
        let cdr_zip = parsed
            .application_response
            .ok_or_else(|| GreenterError::Cdr("missing applicationResponse".into()))?;
        let cdr = cdr::read_cdr_zip(&cdr_zip)?;
        Ok(BillResult {
            success: cdr.is_accepted(),
            cdr: Some(cdr),
            cdr_zip: Some(cdr_zip),
            error: None,
        })
    }

    #[cfg(feature = "blocking")]
    pub fn send_summary_blocking<D: Document>(&self, document: &D) -> Result<TicketResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let response = self
            .blocking_http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .body(soap_envelope(
                "sendSummary",
                &self.username,
                &self.password,
                &format!("{filename}.zip"),
                &content,
            ))
            .send()?;
        let status = response.status();
        let body = response.text()?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed
                .fault
                .unwrap_or_else(|| (status.to_string(), body.clone()));
            return Err(GreenterError::SoapFault { code, message });
        }
        Ok(TicketResult {
            success: parsed.ticket.is_some(),
            ticket: parsed.ticket,
            error: parsed
                .fault
                .map(|(code, message)| SunatError { code, message }),
        })
    }

    #[cfg(feature = "blocking")]
    pub fn get_status_blocking(&self, ticket: &str) -> Result<StatusResult> {
        let response = self
            .blocking_http
            .post(self.environment.bill_service())
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "getStatus")
            .body(status_envelope(&self.username, &self.password, ticket))
            .send()?;
        let status = response.status();
        let body = response.text()?;
        let parsed = parse_soap_response(&body)?;
        if !status.is_success() {
            let (code, message) = parsed
                .fault
                .unwrap_or_else(|| (status.to_string(), body.clone()));
            return Err(GreenterError::SoapFault { code, message });
        }
        let cdr = parsed
            .application_response
            .as_deref()
            .map(cdr::read_cdr_zip)
            .transpose()?;
        Ok(StatusResult {
            success: parsed.status_code.as_deref() == Some("0"),
            code: parsed.status_code,
            message: parsed.status_message,
            cdr,
        })
    }
}

impl GreenterBuilder {
    pub fn environment(mut self, environment: SunatEnvironment) -> Self {
        self.environment = environment;
        self
    }
    pub fn certificate(mut self, certificate: Certificate) -> Self {
        self.certificate = Some(certificate);
        self
    }
    pub fn pem(self, data: &[u8]) -> Result<Self> {
        Ok(self.certificate(Certificate::from_pem(data)?))
    }
    pub fn pfx(self, data: &[u8], password: &str) -> Result<Self> {
        Ok(self.certificate(Certificate::from_pfx(data, password)?))
    }
    pub fn credentials(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self.password = Some(password.into());
        self
    }
    pub fn clave_sol(self, ruc: &str, user: &str, password: impl Into<String>) -> Self {
        self.credentials(format!("{ruc}{user}"), password)
    }
    pub fn build(self) -> Result<Greenter> {
        Ok(Greenter {
            environment: self.environment,
            certificate: self
                .certificate
                .ok_or_else(|| GreenterError::Validation("certificate is required".into()))?,
            username: self
                .username
                .ok_or_else(|| GreenterError::Validation("credentials are required".into()))?,
            password: self
                .password
                .ok_or_else(|| GreenterError::Validation("credentials are required".into()))?,
            http: reqwest::Client::builder().build()?,
            #[cfg(feature = "blocking")]
            blocking_http: reqwest::blocking::Client::builder().build()?,
        })
    }
}

fn zip_xml(filename: &str, xml: &[u8]) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    {
        let mut encoder = DeflateEncoder::new(&mut output, Compression::default());
        encoder.write_all(xml)?;
        let _ = encoder.finish()?;
    }
    // ZIP's central directory is required by SUNAT. Use zip crate for the container.
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer.start_file(
            filename,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )?;
        writer.write_all(xml)?;
        writer.finish()?;
    }
    Ok(cursor.into_inner())
}
struct SoapResponse {
    application_response: Option<String>,
    ticket: Option<String>,
    status_code: Option<String>,
    status_message: Option<String>,
    fault: Option<(String, String)>,
}

fn parse_soap_response(body: &str) -> Result<SoapResponse> {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(true);
    let mut current = String::new();
    let mut application_response = None;
    let mut fault_code = None;
    let mut fault_message = None;
    let mut ticket = None;
    let mut status_code = None;
    let mut status_message = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                current = String::from_utf8_lossy(tag.local_name().as_ref()).into_owned();
            }
            Ok(Event::Text(text)) => {
                let value = String::from_utf8_lossy(text.as_ref()).into_owned();
                match current.as_str() {
                    "applicationResponse" => application_response = Some(value),
                    "ticket" => ticket = Some(value),
                    "statusCode" => status_code = Some(value),
                    "statusMessage" => status_message = Some(value),
                    "faultcode" => fault_code = Some(value),
                    "faultstring" => fault_message = Some(value),
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
            _ => {}
        }
    }
    Ok(SoapResponse {
        application_response,
        ticket,
        status_code,
        status_message,
        fault: fault_code.map(|code| (code, fault_message.unwrap_or_default())),
    })
}

fn status_envelope(user: &str, password: &str, ticket: &str) -> String {
    let user = escape(user);
    let password = escape(password);
    let ticket = escape(ticket);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:ser="http://service.sunat.gob.pe"><soapenv:Header><wsse:Security xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"><wsse:UsernameToken><wsse:Username>{user}</wsse:Username><wsse:Password>{password}</wsse:Password></wsse:UsernameToken></wsse:Security></soapenv:Header><soapenv:Body><ser:getStatus><ticket>{ticket}</ticket></ser:getStatus></soapenv:Body></soapenv:Envelope>"#
    )
}
fn soap_envelope(
    operation: &str,
    user: &str,
    password: &str,
    filename: &str,
    content: &str,
) -> String {
    let user = escape(user);
    let password = escape(password);
    let filename = escape(filename);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:ser="http://service.sunat.gob.pe"><soapenv:Header><wsse:Security xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"><wsse:UsernameToken><wsse:Username>{user}</wsse:Username><wsse:Password>{password}</wsse:Password></wsse:UsernameToken></wsse:Security></soapenv:Header><soapenv:Body><ser:{operation}><fileName>{filename}</fileName><contentFile>{content}</contentFile></ser:{operation}></soapenv:Body></soapenv:Envelope>"#
    )
}

#[allow(dead_code)]
fn _document_types(_: &Invoice, _: &Note) {}
