use crate::error::{GreenterError, Result};
use openssl::{
    pkcs12::Pkcs12,
    pkey::{PKey, Private},
    x509::X509,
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

pub fn sign_xml(xml: &str, certificate: &Certificate) -> Result<String> {
    #[cfg(feature = "validate-xml")]
    crate::validation::validate_document(xml)?;
    let pem = certificate.pem()?;
    let mut signer = cpeforge_xmldsig::sunat::SignedXml::new();
    signer.set_certificate(&pem);
    let signed = signer
        .sign_xml(xml)
        .map_err(|e| GreenterError::Signature(e.to_string()))?;
    let start = signed
        .find("<ds:Signature")
        .ok_or_else(|| GreenterError::Signature("signature element was not generated".into()))?;
    let end_marker = "</ds:Signature>";
    let end = signed[start..]
        .find(end_marker)
        .map(|offset| start + offset + end_marker.len())
        .ok_or_else(|| GreenterError::Signature("signature element is not closed".into()))?;
    let signature = &signed[start..end];
    let without_signature = format!("{}{}", &signed[..start], &signed[end..]);
    if let Some(position) = without_signature.find("<ext:ExtensionContent/>") {
        let extension = "<ext:ExtensionContent/>";
        return Ok(format!(
            "{}{}{}",
            &without_signature[..position],
            format!("<ext:ExtensionContent>{signature}</ext:ExtensionContent>"),
            &without_signature[position + extension.len()..]
        ));
    }
    let opening = "<ext:ExtensionContent>";
    let position = without_signature
        .find(opening)
        .ok_or_else(|| GreenterError::Xml("UBL extension content is missing".into()))?;
    Ok(format!(
        "{}{}{}",
        &without_signature[..position + opening.len()],
        signature,
        &without_signature[position + opening.len()..]
    ))
}
