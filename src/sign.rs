use crate::error::{GreenterError, Result};
use openssl::{
    pkcs12::Pkcs12,
    pkey::{PKey, Private},
    x509::X509,
};
use quick_xml::{
    events::{BytesEnd, Event},
    Reader, Writer,
};

pub enum Certificate {
    Pem { key: PKey<Private>, cert: X509 },
    Pfx { key: PKey<Private>, cert: X509 },
}
impl Certificate {
    pub fn from_pem(data: &[u8]) -> Result<Self> {
        let key =
            PKey::private_key_from_pem(data).map_err(|e| GreenterError::Crypto(e.to_string()))?;
        let cert = X509::from_pem(data).map_err(|e| GreenterError::Crypto(e.to_string()))?;
        Ok(Self::Pem { key, cert })
    }
    pub fn from_pfx(data: &[u8], password: &str) -> Result<Self> {
        let parsed = Pkcs12::from_der(data)
            .map_err(|e| GreenterError::Crypto(e.to_string()))?
            .parse2(password)
            .map_err(|e| GreenterError::Crypto(e.to_string()))?;
        Ok(Self::Pfx {
            key: parsed
                .pkey
                .ok_or_else(|| GreenterError::Crypto("PFX has no private key".into()))?,
            cert: parsed
                .cert
                .ok_or_else(|| GreenterError::Crypto("PFX has no certificate".into()))?,
        })
    }
    fn parts(&self) -> (&PKey<Private>, &X509) {
        match self {
            Self::Pem { key, cert } | Self::Pfx { key, cert } => (key, cert),
        }
    }
    fn pem(&self) -> Result<String> {
        let (key, cert) = self.parts();
        let cert = cert
            .to_pem()
            .map_err(|e| GreenterError::Crypto(e.to_string()))?;
        let key = key
            .private_key_to_pem_pkcs8()
            .map_err(|e| GreenterError::Crypto(e.to_string()))?;
        Ok(format!(
            "{}{}",
            String::from_utf8_lossy(&cert),
            String::from_utf8_lossy(&key)
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedDocument {
    pub xml: String,
    pub digest_value: String,
}

pub fn sign_document(xml: &str, certificate: &Certificate) -> Result<SignedDocument> {
    #[cfg(feature = "validate-xml")]
    crate::validation::validate_document(xml)?;
    let pem = certificate.pem()?;
    let mut signer = cpeforge_xmldsig::sunat::SignedXml::new();
    signer.set_certificate(&pem);
    let signed = signer
        .sign_xml(xml)
        .map_err(|e| GreenterError::Signature(e.to_string()))?;
    let xml = insert_signature_in_extension(&signed)?;
    let digest_value = extract_digest_value(&xml)?;
    Ok(SignedDocument { xml, digest_value })
}

pub fn sign_xml(xml: &str, certificate: &Certificate) -> Result<String> {
    Ok(sign_document(xml, certificate)?.xml)
}

fn extract_digest_value(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut in_digest = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) if tag.local_name().as_ref() == b"DigestValue" => {
                in_digest = true;
            }
            Ok(Event::Text(text)) if in_digest => {
                let value = String::from_utf8_lossy(text.as_ref()).trim().to_owned();
                if !value.is_empty() {
                    return Ok(value);
                }
            }
            Ok(Event::End(tag)) if tag.local_name().as_ref() == b"DigestValue" => {
                in_digest = false;
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
            _ => {}
        }
    }
    Err(GreenterError::Signature(
        "signed XML has no DigestValue".into(),
    ))
}

fn is_xml_signature(name: &[u8]) -> bool {
    name == b"ds:Signature"
}

fn insert_signature_in_extension(xml: &str) -> Result<String> {
    let signature_events = extract_signature_events(xml)?;
    if signature_events.is_empty() {
        return Err(GreenterError::Signature(
            "signature element was not generated".into(),
        ));
    }

    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Vec::new());
    let mut in_signature = 0usize;
    let mut extension_seen = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) if is_xml_signature(tag.name().as_ref()) => {
                in_signature = 1;
            }
            Ok(Event::Start(_tag)) if in_signature > 0 => {
                in_signature += 1;
            }
            Ok(Event::End(_)) if in_signature > 0 => {
                in_signature -= 1;
            }
            Ok(Event::Start(tag)) if tag.local_name().as_ref() == b"ExtensionContent" => {
                writer.write_event(Event::Start(tag.into_owned()))?;
                for event in &signature_events {
                    writer.write_event(event.clone())?;
                }
                extension_seen = true;
            }
            Ok(Event::Empty(tag)) if tag.local_name().as_ref() == b"ExtensionContent" => {
                let name = String::from_utf8_lossy(tag.name().as_ref()).into_owned();
                writer.write_event(Event::Start(tag.into_owned()))?;
                for event in &signature_events {
                    writer.write_event(event.clone())?;
                }
                writer.write_event(Event::End(BytesEnd::new(name)))?;
                extension_seen = true;
            }
            Ok(Event::Eof) => break,
            Ok(event) if in_signature == 0 => writer.write_event(event.into_owned())?,
            Ok(_) => {}
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
        }
    }
    if !extension_seen {
        return Err(GreenterError::Xml(
            "UBL extension content is missing".into(),
        ));
    }
    String::from_utf8(writer.into_inner()).map_err(|error| GreenterError::Xml(error.to_string()))
}

fn extract_signature_events(xml: &str) -> Result<Vec<Event<'static>>> {
    let mut reader = Reader::from_str(xml);
    let mut signature = Vec::new();
    let mut depth = 0usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) if depth == 0 && is_xml_signature(tag.name().as_ref()) => {
                depth = 1;
                signature.push(Event::Start(tag.into_owned()));
            }
            Ok(Event::Start(tag)) if depth > 0 => {
                depth += 1;
                signature.push(Event::Start(tag.into_owned()));
            }
            Ok(Event::End(tag)) if depth > 0 => {
                signature.push(Event::End(tag.into_owned()));
                depth -= 1;
            }
            Ok(Event::Eof) => break,
            Ok(event) if depth > 0 => signature.push(event.into_owned()),
            Ok(_) => {}
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
        }
    }
    Ok(signature)
}

#[cfg(test)]
mod tests {
    use super::{extract_digest_value, insert_signature_in_extension};

    #[test]
    fn extracts_digest_value_from_signature() {
        let xml = r#"<Invoice><ds:Signature xmlns:ds="urn:ds"><ds:SignedInfo><ds:Reference><ds:DigestValue>abc123==</ds:DigestValue></ds:Reference></ds:SignedInfo></ds:Signature></Invoice>"#;
        assert_eq!(extract_digest_value(xml).unwrap(), "abc123==");
        assert!(extract_digest_value("<Invoice/>").is_err());
    }

    #[test]
    fn moves_signature_into_extension_content() {
        let xml = r#"<Invoice xmlns:ext="urn:ext" xmlns:ds="urn:ds" xmlns:cac="urn:cac"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cac:Signature><cbc:ID>UBL</cbc:ID></cac:Signature><ds:Signature><ds:SignedInfo/></ds:Signature></Invoice>"#;
        let result = insert_signature_in_extension(xml).unwrap();

        assert_eq!(result.matches("<ds:Signature").count(), 1);
        assert_eq!(result.matches("<cac:Signature").count(), 1);
        assert!(result.contains("<ext:ExtensionContent><ds:Signature>"));
        assert!(result.contains("<cac:Signature><cbc:ID>UBL</cbc:ID></cac:Signature>"));
        assert!(!result.contains("</ext:ExtensionContent></Invoice><ds:Signature>"));
    }
}
