#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SunatEnvironment {
    Beta,
    Homologation,
    Production,
}

impl SunatEnvironment {
    /// Bill service for invoices, receipts, notes, daily summaries and voided
    /// documents.
    pub const fn bill_service(self) -> &'static str {
        match self {
            Self::Beta => "https://e-beta.sunat.gob.pe/ol-ti-itcpfegem-beta/billService",
            Self::Homologation => "https://www.sunat.gob.pe/ol-ti-itcpgem-sqa/billService",
            Self::Production => "https://e-factura.sunat.gob.pe/ol-ti-itcpfegem/billService",
        }
    }

    /// Bill service for withholding (`20`) and perception (`40`) documents.
    pub const fn other_cpe_service(self) -> Option<&'static str> {
        match self {
            Self::Beta => {
                Some("https://e-beta.sunat.gob.pe/ol-ti-itemision-otroscpe-gem-beta/billService")
            }
            Self::Production => {
                Some("https://e-factura.sunat.gob.pe/ol-ti-itemision-otroscpe-gem/billService")
            }
            Self::Homologation => None,
        }
    }

    /// CDR consultation service. SUNAT only exposes it in production and for
    /// invoices, receipts and their notes.
    pub const fn consult_service(self) -> Option<&'static str> {
        match self {
            Self::Production => {
                Some("https://e-factura.sunat.gob.pe/ol-it-wsconscpegem/billConsultService")
            }
            Self::Beta | Self::Homologation => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SunatEnvironment;

    #[test]
    fn exposes_one_endpoint_per_service() {
        assert!(SunatEnvironment::Beta
            .bill_service()
            .contains("itcpfegem-beta"));
        assert!(SunatEnvironment::Beta
            .other_cpe_service()
            .unwrap()
            .contains("otroscpe-gem-beta"));
        assert!(SunatEnvironment::Homologation.other_cpe_service().is_none());
        assert!(SunatEnvironment::Production
            .consult_service()
            .unwrap()
            .contains("billConsultService"));
        assert!(SunatEnvironment::Beta.consult_service().is_none());
    }
}
