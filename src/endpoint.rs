#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SunatEnvironment {
    Beta,
    Homologation,
    Production,
}

impl SunatEnvironment {
    pub const fn bill_service(self) -> &'static str {
        match self {
            Self::Beta => "https://e-beta.sunat.gob.pe/ol-ti-itcpfegem-beta/billService",
            Self::Homologation => "https://www.sunat.gob.pe/ol-ti-itcpgem-sqa/billService",
            Self::Production => "https://e-factura.sunat.gob.pe/ol-ti-itcpfegem/billService",
        }
    }
    pub const fn cdr_service(self) -> &'static str {
        "https://e-factura.sunat.gob.pe/ol-it-wsconscpegem/billConsultService"
    }
}
