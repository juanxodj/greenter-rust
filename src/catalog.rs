//! Common SUNAT error-code descriptions.

/// Returns a human-readable description for a known SUNAT code.
///
/// SUNAT can append a longer diagnostic to the SOAP fault; callers should
/// preserve that diagnostic and use this catalog as the stable summary.
pub fn sunat_error_description(code: &str) -> Option<&'static str> {
    let code = code.rsplit('.').next().unwrap_or(code);
    Some(match code {
        "0151" => "El nombre del archivo ZIP es incorrecto",
        "0306" => "No se puede leer o parsear el archivo XML",
        "1008" => "El comprobante no existe",
        "0101" => "El usuario o la clave SOL son inválidos",
        "2220" => "El ID del documento no coincide con el nombre del archivo",
        "2308" => "El tipo de documento de la baja es inválido",
        "2371" => "El comprobante fue rechazado por SUNAT",
        "2992" => "Falta la tasa del tributo de la línea",
        "4000" => "Error en la autenticación de SUNAT",
        "4032" => "El certificado digital no es válido",
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentType {
    Invoice,
    Receipt,
    CreditNote,
    DebitNote,
}

impl DocumentType {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invoice => "01",
            Self::Receipt => "03",
            Self::CreditNote => "07",
            Self::DebitNote => "08",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationType {
    DomesticSale,
    Export,
    NonTaxable,
}

impl OperationType {
    pub const fn code(self) -> &'static str {
        match self {
            Self::DomesticSale => "0101",
            Self::Export => "0200",
            Self::NonTaxable => "1001",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxAffectation {
    Taxed,
    Exonerated,
    Unaffected,
}

impl TaxAffectation {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Taxed => "10",
            Self::Exonerated => "20",
            Self::Unaffected => "30",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{sunat_error_description, DocumentType, OperationType, TaxAffectation};

    #[test]
    fn accepts_fault_prefixed_codes() {
        assert_eq!(
            sunat_error_description("soap-env:Client.0151"),
            Some("El nombre del archivo ZIP es incorrecto")
        );
    }

    #[test]
    fn exposes_common_catalog_codes() {
        assert_eq!(DocumentType::Receipt.code(), "03");
        assert_eq!(OperationType::Export.code(), "0200");
        assert_eq!(TaxAffectation::Taxed.code(), "10");
    }
}
