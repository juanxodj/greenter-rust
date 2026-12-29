use crate::{
    cdr,
    endpoint::SunatEnvironment,
    error::{GreenterError, Result},
    model::{CdrResponse, Perception, Retention, Reversion},
    sign::{self, Certificate},
    ubl::Document,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use quick_xml::escape::escape;
use quick_xml::{events::Event, Reader};
use reqwest::{header::CONTENT_TYPE, StatusCode};
use std::io::Write;
#[cfg(feature = "blocking")]
use std::sync::OnceLock;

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
#[derive(Debug, Clone)]
pub struct StatusCdrResult {
    pub success: bool,
    pub code: Option<String>,
    pub message: Option<String>,
    pub cdr: Option<CdrResponse>,
    pub cdr_zip: Option<String>,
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
    blocking_http: OnceLock<reqwest::blocking::Client>,
}

impl Greenter {
    #[cfg(feature = "blocking")]
    fn blocking_client(&self) -> Result<&reqwest::blocking::Client> {
        if self.blocking_http.get().is_none() {
            let client = reqwest::blocking::Client::builder().build()?;
            let _ = self.blocking_http.set(client);
        }
        Ok(self
            .blocking_http
            .get()
            .expect("blocking HTTP client was not initialized"))
    }

    pub fn builder() -> GreenterBuilder {
        GreenterBuilder {
            environment: SunatEnvironment::Homologation,
            certificate: None,
            username: None,
            password: None,
        }
    }
    pub fn signed_document<D: Document>(&self, document: &D) -> Result<sign::SignedDocument> {
        sign::sign_document(&document.xml()?, &self.certificate)
    }
    pub fn signed_xml<D: Document>(&self, document: &D) -> Result<String> {
        Ok(self.signed_document(document)?.xml)
    }
    pub async fn send<D: Document>(&self, document: &D) -> Result<BillResult> {
        self.send_to(document, self.environment.bill_service())
            .await
    }
    async fn send_to<D: Document>(&self, document: &D, endpoint: &str) -> Result<BillResult> {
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
            .post(endpoint)
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .body(envelope)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        interpret_bill_response(status, &body, read_soap_response(status, &body)?)
    }
    pub async fn send_retention(&self, document: &Retention) -> Result<BillResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_to(document, endpoint).await
    }
    pub async fn send_perception(&self, document: &Perception) -> Result<BillResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_to(document, endpoint).await
    }
    pub async fn send_summary<D: Document>(&self, document: &D) -> Result<TicketResult> {
        self.send_summary_to(document, self.environment.bill_service())
            .await
    }
    async fn send_summary_to<D: Document>(
        &self,
        document: &D,
        endpoint: &str,
    ) -> Result<TicketResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let response = self
            .http
            .post(endpoint)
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
        interpret_ticket_response(status, &body, read_soap_response(status, &body)?)
    }
    pub async fn send_reversion(&self, document: &Reversion) -> Result<TicketResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_summary_to(document, endpoint).await
    }
    pub async fn get_status(&self, ticket: &str) -> Result<StatusResult> {
        self.get_status_at(ticket, self.environment.bill_service())
            .await
    }
    pub async fn get_status_reversion(&self, ticket: &str) -> Result<StatusResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.get_status_at(ticket, endpoint).await
    }
    async fn get_status_at(&self, ticket: &str, endpoint: &str) -> Result<StatusResult> {
        let response = self
            .http
            .post(endpoint)
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "getStatus")
            .body(status_envelope(&self.username, &self.password, ticket))
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        interpret_status_response(status, &body, read_soap_response(status, &body)?)
    }
    pub async fn get_status_cdr(
        &self,
        ruc: &str,
        document_type: &str,
        series: &str,
        number: u32,
    ) -> Result<StatusCdrResult> {
        let endpoint = self.environment.consult_service().ok_or_else(|| {
            GreenterError::Validation("getStatusCdr is only available in production".into())
        })?;
        let response = self
            .http
            .post(endpoint)
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "urn:getStatusCdr")
            .body(consult_cdr_envelope(
                &self.username,
                &self.password,
                ruc,
                document_type,
                series,
                number,
            ))
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        interpret_status_cdr_response(status, &body, read_soap_response(status, &body)?)
    }
    #[cfg(feature = "blocking")]
    pub fn send_blocking<D: Document>(&self, document: &D) -> Result<BillResult> {
        self.send_to_blocking(document, self.environment.bill_service())
    }
    #[cfg(feature = "blocking")]
    fn send_to_blocking<D: Document>(&self, document: &D, endpoint: &str) -> Result<BillResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let http = self.blocking_client()?;
        let response = http
            .post(endpoint)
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
        interpret_bill_response(status, &body, read_soap_response(status, &body)?)
    }
    #[cfg(feature = "blocking")]
    pub fn send_retention_blocking(&self, document: &Retention) -> Result<BillResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_to_blocking(document, endpoint)
    }
    #[cfg(feature = "blocking")]
    pub fn send_perception_blocking(&self, document: &Perception) -> Result<BillResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_to_blocking(document, endpoint)
    }

    #[cfg(feature = "blocking")]
    pub fn send_summary_blocking<D: Document>(&self, document: &D) -> Result<TicketResult> {
        self.send_summary_to_blocking(document, self.environment.bill_service())
    }
    #[cfg(feature = "blocking")]
    fn send_summary_to_blocking<D: Document>(
        &self,
        document: &D,
        endpoint: &str,
    ) -> Result<TicketResult> {
        let xml = self.signed_xml(document)?;
        let filename = document.filename();
        let content = STANDARD.encode(zip_xml(&format!("{filename}.xml"), xml.as_bytes())?);
        let response = self
            .blocking_client()?
            .post(endpoint)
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
        interpret_ticket_response(status, &body, read_soap_response(status, &body)?)
    }
    #[cfg(feature = "blocking")]
    pub fn send_reversion_blocking(&self, document: &Reversion) -> Result<TicketResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.send_summary_to_blocking(document, endpoint)
    }

    #[cfg(feature = "blocking")]
    pub fn get_status_blocking(&self, ticket: &str) -> Result<StatusResult> {
        self.get_status_at_blocking(ticket, self.environment.bill_service())
    }
    #[cfg(feature = "blocking")]
    pub fn get_status_reversion_blocking(&self, ticket: &str) -> Result<StatusResult> {
        let endpoint = self.environment.other_cpe_service().ok_or_else(|| {
            GreenterError::Validation(
                "withholding/perception service is not available in this environment".into(),
            )
        })?;
        self.get_status_at_blocking(ticket, endpoint)
    }
    #[cfg(feature = "blocking")]
    fn get_status_at_blocking(&self, ticket: &str, endpoint: &str) -> Result<StatusResult> {
        let response = self
            .blocking_client()?
            .post(endpoint)
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "getStatus")
            .body(status_envelope(&self.username, &self.password, ticket))
            .send()?;
        let status = response.status();
        let body = response.text()?;
        interpret_status_response(status, &body, read_soap_response(status, &body)?)
    }
    #[cfg(feature = "blocking")]
    pub fn get_status_cdr_blocking(
        &self,
        ruc: &str,
        document_type: &str,
        series: &str,
        number: u32,
    ) -> Result<StatusCdrResult> {
        let endpoint = self.environment.consult_service().ok_or_else(|| {
            GreenterError::Validation("getStatusCdr is only available in production".into())
        })?;
        let response = self
            .blocking_client()?
            .post(endpoint)
            .header(CONTENT_TYPE, "text/xml; charset=utf-8")
            .header("SOAPAction", "urn:getStatusCdr")
            .body(consult_cdr_envelope(
                &self.username,
                &self.password,
                ruc,
                document_type,
                series,
                number,
            ))
            .send()?;
        let status = response.status();
        let body = response.text()?;
        interpret_status_cdr_response(status, &body, read_soap_response(status, &body)?)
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
            blocking_http: OnceLock::new(),
        })
    }
}

fn zip_xml(filename: &str, xml: &[u8]) -> Result<Vec<u8>> {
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

fn interpret_bill_response(
    status: StatusCode,
    body: &str,
    parsed: SoapResponse,
) -> Result<BillResult> {
    if !status.is_success() {
        let (code, message) = parsed
            .fault
            .unwrap_or_else(|| (status.to_string(), body.to_owned()));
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

fn interpret_ticket_response(
    status: StatusCode,
    body: &str,
    parsed: SoapResponse,
) -> Result<TicketResult> {
    if !status.is_success() {
        let (code, message) = parsed
            .fault
            .unwrap_or_else(|| (status.to_string(), body.to_owned()));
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

fn interpret_status_response(
    status: StatusCode,
    body: &str,
    parsed: SoapResponse,
) -> Result<StatusResult> {
    if !status.is_success() {
        let (code, message) = parsed
            .fault
            .unwrap_or_else(|| (status.to_string(), body.to_owned()));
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

fn interpret_status_cdr_response(
    status: StatusCode,
    body: &str,
    parsed: SoapResponse,
) -> Result<StatusCdrResult> {
    if !status.is_success() {
        let (code, message) = parsed
            .fault
            .unwrap_or_else(|| (status.to_string(), body.to_owned()));
        return Err(GreenterError::SoapFault { code, message });
    }
    let code = parsed.status_code;
    let message = parsed.status_message;
    let cdr_zip = parsed.application_response;
    let cdr = cdr_zip.as_deref().map(cdr::read_cdr_zip).transpose()?;
    let success = cdr
        .as_ref()
        .map(|value| value.is_accepted())
        .unwrap_or_else(|| code.as_deref() == Some("0"));
    Ok(StatusCdrResult {
        success,
        code,
        message,
        cdr,
        cdr_zip,
    })
}

/// SUNAT answers invalid credentials with an HTTP 401 without a SOAP envelope;
/// it is reported as `0102` from its own error catalog.
fn read_soap_response(status: StatusCode, body: &str) -> Result<SoapResponse> {
    let parsed = parse_soap_response(body);
    if status == StatusCode::UNAUTHORIZED
        && !matches!(&parsed, Ok(response) if response.fault.is_some())
    {
        return Err(GreenterError::SoapFault {
            code: "0102".into(),
            message: "Usuario o contraseña incorrectos (HTTP 401 Unauthorized)".into(),
        });
    }
    parsed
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
                    "content" if !value.is_empty() => application_response = Some(value),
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
fn consult_cdr_envelope(
    user: &str,
    password: &str,
    ruc: &str,
    document_type: &str,
    series: &str,
    number: u32,
) -> String {
    let user = escape(user);
    let password = escape(password);
    let ruc = escape(ruc);
    let document_type = escape(document_type);
    let series = escape(series);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:ser="http://service.sunat.gob.pe"><soapenv:Header><wsse:Security xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"><wsse:UsernameToken><wsse:Username>{user}</wsse:Username><wsse:Password>{password}</wsse:Password></wsse:UsernameToken></wsse:Security></soapenv:Header><soapenv:Body><ser:getStatusCdr><rucComprobante>{ruc}</rucComprobante><tipoComprobante>{document_type}</tipoComprobante><serieComprobante>{series}</serieComprobante><numeroComprobante>{number}</numeroComprobante></ser:getStatusCdr></soapenv:Body></soapenv:Envelope>"#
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

#[cfg(test)]
mod tests {
    use super::{
        consult_cdr_envelope, interpret_bill_response, interpret_status_cdr_response,
        interpret_status_response, interpret_ticket_response, parse_soap_response,
        read_soap_response, zip_xml,
    };
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use reqwest::StatusCode;

    #[test]
    fn http_200_fault_without_cdr_is_a_bill_error() {
        let body = r#"
            <soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
              <soap:Body>
                <soap:Fault>
                  <faultcode>soap:Client</faultcode>
                  <faultstring>Documento rechazado</faultstring>
                </soap:Fault>
              </soap:Body>
            </soap:Envelope>
        "#;
        let result =
            interpret_bill_response(StatusCode::OK, body, parse_soap_response(body).unwrap())
                .unwrap();
        assert!(!result.success);
        assert_eq!(
            result.error.as_ref().map(|error| error.code.as_str()),
            Some("soap:Client")
        );
        assert_eq!(
            result.error.as_ref().map(|error| error.message.as_str()),
            Some("Documento rechazado")
        );
    }

    #[test]
    fn http_401_without_envelope_is_reported_as_invalid_credentials() {
        for body in ["", "<html><body>Unauthorized</body>", "Unauthorized"] {
            let Err(crate::GreenterError::SoapFault { code, .. }) =
                read_soap_response(StatusCode::UNAUTHORIZED, body)
            else {
                panic!("expected a SOAP fault for {body:?}");
            };
            assert_eq!(code, "0102");
            assert!(crate::sunat_error_description(&code).is_some());
        }
        let fault = "<Fault><faultcode>Client.0111</faultcode><faultstring>x</faultstring></Fault>";
        let parsed = read_soap_response(StatusCode::UNAUTHORIZED, fault).unwrap();
        assert_eq!(parsed.fault.unwrap().0, "Client.0111");
    }

    #[test]
    fn parses_ticket_response() {
        let body = r#"
            <soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
              <soap:Body><sendSummaryResponse><ticket>TICKET-123</ticket></sendSummaryResponse></soap:Body>
            </soap:Envelope>
        "#;
        let result =
            interpret_ticket_response(StatusCode::OK, body, parse_soap_response(body).unwrap())
                .unwrap();
        assert!(result.success);
        assert_eq!(result.ticket.as_deref(), Some("TICKET-123"));
        assert!(result.error.is_none());
    }

    #[test]
    fn parses_status_codes_zero_98_and_99() {
        for (code, success) in [("0", true), ("98", false), ("99", false)] {
            let body = format!(
                "<soap:Envelope><soap:Body><getStatusResponse><statusCode>{code}</statusCode><statusMessage>Estado</statusMessage></getStatusResponse></soap:Body></soap:Envelope>"
            );
            let result = interpret_status_response(
                StatusCode::OK,
                &body,
                parse_soap_response(&body).unwrap(),
            )
            .unwrap();
            assert_eq!(result.success, success);
            assert_eq!(result.code.as_deref(), Some(code));
            assert_eq!(result.message.as_deref(), Some("Estado"));
        }
    }

    #[test]
    fn builds_get_status_cdr_envelope() {
        let envelope = consult_cdr_envelope(
            "10703410001MODDATOS",
            "moddatos",
            "10703410001",
            "01",
            "F001",
            42,
        );
        assert!(envelope.contains("<ser:getStatusCdr>"));
        assert!(envelope.contains("<rucComprobante>10703410001</rucComprobante>"));
        assert!(envelope.contains("<tipoComprobante>01</tipoComprobante>"));
        assert!(envelope.contains("<serieComprobante>F001</serieComprobante>"));
        assert!(envelope.contains("<numeroComprobante>42</numeroComprobante>"));
    }

    #[test]
    fn parses_status_cdr_without_content() {
        let body = r#"
            <soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
              <soap:Body><getStatusCdrResponse><statusCdr>
                <statusCode>0</statusCode>
                <statusMessage>Aceptado</statusMessage>
              </statusCdr></getStatusCdrResponse></soap:Body>
            </soap:Envelope>
        "#;
        let result =
            interpret_status_cdr_response(StatusCode::OK, body, parse_soap_response(body).unwrap())
                .unwrap();
        assert!(result.success);
        assert_eq!(result.code.as_deref(), Some("0"));
        assert_eq!(result.message.as_deref(), Some("Aceptado"));
        assert!(result.cdr.is_none());
        assert!(result.cdr_zip.is_none());
    }

    #[test]
    fn parses_status_cdr_content() {
        let cdr_xml = include_str!("../tests/fixtures/accepted_cdr.xml");
        let zipped = zip_xml("cdr.xml", cdr_xml.as_bytes()).unwrap();
        let content = STANDARD.encode(zipped);
        let body = format!(
            "<soap:Envelope><soap:Body><getStatusCdrResponse><statusCdr><content>{content}</content><statusCode>0004</statusCode><statusMessage>La constancia existe</statusMessage></statusCdr></getStatusCdrResponse></soap:Body></soap:Envelope>"
        );
        let result = interpret_status_cdr_response(
            StatusCode::OK,
            &body,
            parse_soap_response(&body).unwrap(),
        )
        .unwrap();
        assert!(result.success);
        assert_eq!(result.code.as_deref(), Some("0004"));
        assert!(result.cdr_zip.is_some());
        let cdr = result.cdr.expect("CDR should be parsed");
        assert_eq!(cdr.code.as_deref(), Some("0"));
    }

    #[test]
    fn status_cdr_rejected_is_not_success() {
        let rejected = r#"<?xml version="1.0" encoding="UTF-8"?>
<ApplicationResponse xmlns="urn:oasis:names:specification:ubl:schema:xsd:ApplicationResponse-2"><cac:DocumentResponse xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"><cac:Response><cbc:ReferenceID xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">F001-1</cbc:ReferenceID><cbc:ResponseCode xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">2326</cbc:ResponseCode><cbc:Description xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">RECHAZADO</cbc:Description></cac:Response></cac:DocumentResponse></ApplicationResponse>"#;
        let zipped = zip_xml("cdr.xml", rejected.as_bytes()).unwrap();
        let content = STANDARD.encode(zipped);
        let body = format!(
            "<soap:Envelope><soap:Body><getStatusCdrResponse><statusCdr><content>{content}</content><statusCode>0004</statusCode><statusMessage>La constancia existe</statusMessage></statusCdr></getStatusCdrResponse></soap:Body></soap:Envelope>"
        );
        let result = interpret_status_cdr_response(
            StatusCode::OK,
            &body,
            parse_soap_response(&body).unwrap(),
        )
        .unwrap();
        assert!(!result.success);
        assert_eq!(
            result.cdr.as_ref().and_then(|cdr| cdr.code.as_deref()),
            Some("2326")
        );
    }

    #[test]
    fn status_cdr_code_0004_without_content_is_not_success() {
        let body = r#"
            <soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
              <soap:Body><getStatusCdrResponse><statusCdr>
                <statusCode>0004</statusCode>
                <statusMessage>La constancia no existe</statusMessage>
              </statusCdr></getStatusCdrResponse></soap:Body>
            </soap:Envelope>
        "#;
        let result =
            interpret_status_cdr_response(StatusCode::OK, body, parse_soap_response(body).unwrap())
                .unwrap();
        assert!(!result.success);
        assert_eq!(result.code.as_deref(), Some("0004"));
    }

    #[test]
    fn parses_namespaced_soap_fault() {
        let body = r#"
            <env:Envelope xmlns:env="http://schemas.xmlsoap.org/soap/envelope/">
              <env:Body><env:Fault><env:faultcode>env:Server</env:faultcode>
                <env:faultstring>Servicio no disponible</env:faultstring>
              </env:Fault></env:Body>
            </env:Envelope>
        "#;
        let parsed = parse_soap_response(body).unwrap();
        let result = interpret_ticket_response(StatusCode::OK, body, parsed).unwrap();
        assert!(!result.success);
        assert_eq!(
            result.error.as_ref().map(|error| error.code.as_str()),
            Some("env:Server")
        );
    }
}
