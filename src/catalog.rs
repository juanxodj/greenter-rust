//! Common SUNAT error-code descriptions.

use serde::{Deserialize, Serialize};

/// Returns a human-readable description for a known SUNAT code.
///
/// SUNAT can append a longer diagnostic to the SOAP fault; callers should
/// preserve that diagnostic and use this catalog as the stable summary.
pub fn sunat_error_description(code: &str) -> Option<&'static str> {
    let code = code.rsplit('.').next().unwrap_or(code);
    Some(match code {
        "0100" => "El sistema no puede responder su solicitud",
        "0101" => "El encabezado de seguridad es incorrecto",
        "0102" => "Usuario o contraseña incorrectos",
        "0103" => "El usuario ingresado no existe",
        "0104" => "La clave ingresada es incorrecta",
        "0105" => "El usuario no está activo",
        "0106" => "El usuario no es válido",
        "0109" => "El servicio de autenticación no está disponible",
        "0110" => "No se pudo obtener la información del tipo de usuario",
        "0111" => "El usuario no tiene perfil para enviar comprobantes electrónicos",
        "0112" => "El usuario debe ser secundario",
        "0113" => "El usuario no está afiliado a Factura Electrónica",
        "0151" => "El nombre del archivo ZIP es incorrecto",
        "0152" => "No se puede enviar un resumen por este método",
        "0153" => "No se puede enviar un archivo por lotes por este método",
        "0154" => "El RUC del archivo no corresponde al usuario emisor",
        "0155" => "El archivo ZIP está vacío",
        "0156" => "El archivo ZIP está corrupto",
        "0157" => "El archivo ZIP no contiene comprobantes",
        "0158" => "El archivo ZIP contiene demasiados comprobantes",
        "0159" => "El nombre del archivo XML es incorrecto",
        "0160" => "El archivo XML está vacío",
        "0161" => "El nombre del XML no coincide con el nombre del ZIP",
        "0300" => "No se encontró la raíz del documento XML",
        "0301" => "El elemento raíz del XML no está definido",
        "0302" => "El código del tipo de comprobante no está registrado",
        "0303" => "No existe el directorio de esquemas",
        "0304" => "No existe el archivo de esquema",
        "0305" => "El sistema no puede procesar el archivo XML",
        "0306" => "No se puede leer o parsear el archivo XML",
        "0307" => "No se pudo recuperar la constancia",
        "0400" => "No tiene permiso para enviar casos de pruebas",
        "0401" => "El caso de prueba no existe",
        "0402" => "La numeración o nombre del documento ya fue enviado",
        "0403" => "El documento afectado por la nota no existe",
        "0404" => "El documento afectado por la nota está rechazado",
        "1001" => "La serie-correlativo no cumple el formato del comprobante",
        "1002" => "El XML no contiene información en el tag ID",
        "1008" => "El comprobante no existe",
        "2220" => "El ID del documento no coincide con el nombre del archivo",
        "2221" => "El RUC no coincide con el RUC del nombre del archivo",
        "2222" => "El contribuyente no está autorizado a emitir comprobantes electrónicos",
        "2223" => "El archivo ya fue presentado anteriormente",
        "2308" => "El tipo de documento de la baja es inválido",
        "2367" => "El precio unitario no cumple el formato establecido",
        "2368" => "El impuesto de la línea no cumple el formato establecido",
        "2369" => "El valor de venta unitario no cumple el formato establecido",
        "2370" => "El valor de venta de la línea no cumple el formato establecido",
        "2371" => "Falta el código de afectación al IGV",
        "2372" => "El impuesto de la línea no coincide con su subtotal",
        "2992" => "Falta la tasa del tributo de la línea",
        "4000" => "Error en la autenticación de SUNAT",
        "4032" => "El certificado digital no es válido",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentType {
    Invoice,
    Receipt,
    CreditNote,
    DebitNote,
    PurchaseSettlement,
    Withholding,
    Perception,
    Custom(String),
}

impl DocumentType {
    pub fn code(&self) -> &str {
        match self {
            Self::Invoice => "01",
            Self::Receipt => "03",
            Self::CreditNote => "07",
            Self::DebitNote => "08",
            Self::PurchaseSettlement => "04",
            Self::Withholding => "20",
            Self::Perception => "40",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for DocumentType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "01" => Self::Invoice,
            "03" => Self::Receipt,
            "07" => Self::CreditNote,
            "08" => Self::DebitNote,
            "04" => Self::PurchaseSettlement,
            "20" => Self::Withholding,
            "40" => Self::Perception,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for DocumentType {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentIdType {
    Other,
    NationalId,
    ForeignResidentId,
    TaxId,
    Passport,
    Custom(String),
}

impl DocumentIdType {
    pub fn code(&self) -> &str {
        match self {
            Self::Other => "0",
            Self::NationalId => "1",
            Self::ForeignResidentId => "4",
            Self::TaxId => "6",
            Self::Passport => "7",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for DocumentIdType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "0" => Self::Other,
            "1" => Self::NationalId,
            "4" => Self::ForeignResidentId,
            "6" => Self::TaxId,
            "7" => Self::Passport,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for DocumentIdType {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationType {
    DomesticSale,
    Export,
    NonTaxable,
    ExportOfServices,
    FreeTransfer,
    Custom(String),
}

impl OperationType {
    pub fn code(&self) -> &str {
        match self {
            Self::DomesticSale => "0101",
            Self::Export => "0200",
            Self::NonTaxable => "1001",
            Self::ExportOfServices => "0201",
            Self::FreeTransfer => "1002",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for OperationType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "0101" => Self::DomesticSale,
            "0200" => Self::Export,
            "1001" => Self::NonTaxable,
            "0201" => Self::ExportOfServices,
            "1002" => Self::FreeTransfer,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for OperationType {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxAffectation {
    Taxed,
    TaxedPrize,
    TaxedDonation,
    TaxedWithdrawal,
    TaxedAdvertising,
    TaxedBonus,
    TaxedEmployeeDelivery,
    TaxedIvap,
    Exonerated,
    ExoneratedFree,
    Unaffected,
    UnaffectedBonus,
    UnaffectedWithdrawal,
    UnaffectedMedicalSamples,
    UnaffectedCollectiveAgreement,
    UnaffectedPrize,
    UnaffectedAdvertising,
    UnaffectedFree,
    Export,
    /// Free-of-charge operation (catalog 07 code 21).
    #[deprecated(
        since = "0.2.1",
        note = "use `TaxAffectation::ExoneratedFree`; `Free` will be removed in 0.3.0"
    )]
    Free,
}

impl TaxAffectation {
    /// Maps a SUNAT catalog 07 code to its typed affectation.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "10" => Self::Taxed,
            "11" => Self::TaxedPrize,
            "12" => Self::TaxedDonation,
            "13" => Self::TaxedWithdrawal,
            "14" => Self::TaxedAdvertising,
            "15" => Self::TaxedBonus,
            "16" => Self::TaxedEmployeeDelivery,
            "17" => Self::TaxedIvap,
            "20" => Self::Exonerated,
            "21" => Self::ExoneratedFree,
            "30" => Self::Unaffected,
            "31" => Self::UnaffectedBonus,
            "32" => Self::UnaffectedWithdrawal,
            "33" => Self::UnaffectedMedicalSamples,
            "34" => Self::UnaffectedCollectiveAgreement,
            "35" => Self::UnaffectedPrize,
            "36" => Self::UnaffectedAdvertising,
            "37" => Self::UnaffectedFree,
            "40" => Self::Export,
            _ => return None,
        })
    }

    #[allow(deprecated)]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Taxed => "10",
            Self::TaxedPrize => "11",
            Self::TaxedDonation => "12",
            Self::TaxedWithdrawal => "13",
            Self::TaxedAdvertising => "14",
            Self::TaxedBonus => "15",
            Self::TaxedEmployeeDelivery => "16",
            Self::TaxedIvap => "17",
            Self::Exonerated => "20",
            Self::ExoneratedFree => "21",
            Self::Unaffected => "30",
            Self::UnaffectedBonus => "31",
            Self::UnaffectedWithdrawal => "32",
            Self::UnaffectedMedicalSamples => "33",
            Self::UnaffectedCollectiveAgreement => "34",
            Self::UnaffectedPrize => "35",
            Self::UnaffectedAdvertising => "36",
            Self::UnaffectedFree => "37",
            Self::Export => "40",
            Self::Free => "21",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Currency {
    Pen,
    Usd,
    Eur,
    Boliviano,
    BrazilianReal,
    CanadianDollar,
    ChileanPeso,
    ChineseYuan,
    ColombianPeso,
    PoundSterling,
    MexicanPeso,
    SwissFranc,
    JapaneseYen,
    Custom(String),
}

impl Currency {
    pub fn code(&self) -> &str {
        match self {
            Self::Pen => "PEN",
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Boliviano => "BOB",
            Self::BrazilianReal => "BRL",
            Self::CanadianDollar => "CAD",
            Self::ChileanPeso => "CLP",
            Self::ChineseYuan => "CNY",
            Self::ColombianPeso => "COP",
            Self::PoundSterling => "GBP",
            Self::MexicanPeso => "MXN",
            Self::SwissFranc => "CHF",
            Self::JapaneseYen => "JPY",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for Currency {
    fn from(value: String) -> Self {
        match value.as_str() {
            "PEN" => Self::Pen,
            "USD" => Self::Usd,
            "EUR" => Self::Eur,
            "BOB" => Self::Boliviano,
            "BRL" => Self::BrazilianReal,
            "CAD" => Self::CanadianDollar,
            "CLP" => Self::ChileanPeso,
            "CNY" => Self::ChineseYuan,
            "COP" => Self::ColombianPeso,
            "GBP" => Self::PoundSterling,
            "MXN" => Self::MexicanPeso,
            "CHF" => Self::SwissFranc,
            "JPY" => Self::JapaneseYen,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for Currency {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentMethod {
    AccountDeposit,
    Cash,
    Draft,
    BankTransfer,
    DebitCard,
    CreditCard,
    Check,
    ElectronicPayment,
    Other,
    Custom(String),
}

impl PaymentMethod {
    pub fn code(&self) -> &str {
        match self {
            Self::AccountDeposit => "001",
            Self::Cash => "008",
            Self::Draft => "002",
            Self::BankTransfer => "003",
            Self::DebitCard => "005",
            Self::CreditCard => "006",
            Self::Check => "007",
            Self::ElectronicPayment => "009",
            Self::Other => "010",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for PaymentMethod {
    fn from(value: String) -> Self {
        match value.as_str() {
            "001" => Self::AccountDeposit,
            "008" => Self::Cash,
            "002" => Self::Draft,
            "003" => Self::BankTransfer,
            "005" => Self::DebitCard,
            "006" => Self::CreditCard,
            "007" => Self::Check,
            "009" => Self::ElectronicPayment,
            "010" => Self::Other,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for PaymentMethod {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreditNoteReason {
    Annulling,
    /// Compatibility alias for the former global price-adjustment variant.
    PriceAdjustment,
    /// Compatibility alias for the former item-discount variant.
    Discount,
    /// Compatibility alias for the former return-of-goods variant.
    ReturnOfGoods,
    AnnullingForTaxIdError,
    DescriptionCorrection,
    GlobalDiscount,
    ItemDiscount,
    TotalReturn,
    ItemReturn,
    Bonus,
    ValueReduction,
    Other,
    ExportAdjustment,
    ExoneratedAmountAdjustment,
    UnaffectedAmountAdjustment,
}

impl CreditNoteReason {
    /// Maps a SUNAT catalog 09 code to its typed reason.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "01" => Self::Annulling,
            "02" => Self::AnnullingForTaxIdError,
            "03" => Self::DescriptionCorrection,
            "04" => Self::PriceAdjustment,
            "05" => Self::Discount,
            "06" => Self::TotalReturn,
            "07" => Self::ReturnOfGoods,
            "08" => Self::Bonus,
            "09" => Self::ValueReduction,
            "10" => Self::Other,
            "11" => Self::ExportAdjustment,
            "12" => Self::ExoneratedAmountAdjustment,
            "13" => Self::UnaffectedAmountAdjustment,
            _ => return None,
        })
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Annulling => "01",
            Self::PriceAdjustment => "04",
            Self::Discount => "05",
            Self::ReturnOfGoods => "07",
            Self::AnnullingForTaxIdError => "02",
            Self::DescriptionCorrection => "03",
            Self::GlobalDiscount => "04",
            Self::ItemDiscount => "05",
            Self::TotalReturn => "06",
            Self::ItemReturn => "07",
            Self::Bonus => "08",
            Self::ValueReduction => "09",
            Self::Other => "10",
            Self::ExportAdjustment => "11",
            Self::ExoneratedAmountAdjustment => "12",
            Self::UnaffectedAmountAdjustment => "13",
        }
    }
}

/// SUNAT catalog 53 reason code for an allowance or charge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum AllowanceChargeReason {
    /// `01`: item-level discount.
    ItemDiscount,
    /// `02`: global discount that affects the taxable base.
    GlobalDiscountBase,
    /// `03`: global discount that does not affect the taxable base.
    GlobalDiscount,
    /// `04`: global advance discount that affects the taxable base.
    GlobalDiscountAdvance,
    /// `48`: item-level charge that does not affect the taxable base.
    LineCharge,
    /// `49`: global charge that affects the taxable base.
    BaseCharge,
    /// `50`: global charge that does not affect the taxable base.
    OtherCharge,
    Custom(String),
}

impl AllowanceChargeReason {
    pub fn code(&self) -> &str {
        match self {
            Self::ItemDiscount => "01",
            Self::GlobalDiscountBase => "02",
            Self::GlobalDiscount => "03",
            Self::GlobalDiscountAdvance => "04",
            Self::LineCharge => "48",
            Self::BaseCharge => "49",
            Self::OtherCharge => "50",
            Self::Custom(code) => code,
        }
    }
}

impl From<String> for AllowanceChargeReason {
    fn from(value: String) -> Self {
        match value.as_str() {
            "01" => Self::ItemDiscount,
            "02" => Self::GlobalDiscountBase,
            "03" => Self::GlobalDiscount,
            "04" => Self::GlobalDiscountAdvance,
            "48" => Self::LineCharge,
            "49" => Self::BaseCharge,
            "50" => Self::OtherCharge,
            _ => Self::Custom(value),
        }
    }
}

impl From<&str> for AllowanceChargeReason {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

impl From<AllowanceChargeReason> for String {
    fn from(value: AllowanceChargeReason) -> Self {
        value.code().to_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebitNoteReason {
    Interest,
    ValueIncrease,
    Penalty,
    Other,
}

impl DebitNoteReason {
    /// Maps a SUNAT catalog 10 code to its typed reason.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "01" => Self::Interest,
            "02" => Self::ValueIncrease,
            "03" => Self::Penalty,
            "10" => Self::Other,
            _ => return None,
        })
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Interest => "01",
            Self::ValueIncrease => "02",
            Self::Penalty => "03",
            Self::Other => "10",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        sunat_error_description, AllowanceChargeReason, CreditNoteReason, Currency,
        DebitNoteReason, DocumentIdType, DocumentType, OperationType, PaymentMethod,
        TaxAffectation,
    };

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
        assert_eq!(DocumentIdType::TaxId.code(), "6");
        assert_eq!(OperationType::Export.code(), "0200");
        assert_eq!(TaxAffectation::Taxed.code(), "10");
        assert_eq!(TaxAffectation::UnaffectedAdvertising.code(), "36");
        assert_eq!(Currency::Usd.code(), "USD");
        assert_eq!(PaymentMethod::BankTransfer.code(), "003");
        assert_eq!(PaymentMethod::Cash.code(), "008");
        assert_eq!(CreditNoteReason::ItemReturn.code(), "07");
        assert_eq!(DebitNoteReason::Penalty.code(), "03");
        assert_eq!(AllowanceChargeReason::GlobalDiscountBase.code(), "02");
        assert_eq!(AllowanceChargeReason::BaseCharge.code(), "49");
        assert_eq!(
            AllowanceChargeReason::from("99").code(),
            "99",
            "unknown codes stay available as Custom"
        );
        assert!(sunat_error_description("1001").is_some());
        assert!(sunat_error_description("2372").is_some());
    }
}
