//! SUNAT catalogs and return-code descriptions.

use serde::{Deserialize, Serialize};

mod sunat_codes;

/// Returns the description of a SUNAT error or observation in the
/// `CódigosRetorno` table published on 25 November 2026.
///
/// SUNAT can append a longer diagnostic to the SOAP fault; callers should
/// preserve that diagnostic and use this catalog as the stable summary.
pub fn sunat_error_description(code: &str) -> Option<&'static str> {
    let code = code.trim().rsplit('.').next()?;
    let codes = sunat_codes::SUNAT_CODES;
    let index = codes.binary_search_by_key(&code, |&(key, _)| key).ok()?;
    Some(codes[index].1)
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
    /// `25`: documento de atribución.
    Attribution,
    /// `28`: etiqueta por el pago de la TUUA.
    AirportFeeLabel,
    /// `56`: comprobante de pago SEAE / DAE-SEAE.
    Seae,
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
            Self::Attribution => "25",
            Self::AirportFeeLabel => "28",
            Self::Seae => "56",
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
            "25" => Self::Attribution,
            "28" => Self::AirportFeeLabel,
            "56" => Self::Seae,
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
    /// `01`: intereses por mora.
    Interest,
    /// `02`: aumento en el valor.
    ValueIncrease,
    /// `03`: name of this code until 31/12/2026 ("Penalidades / otros conceptos").
    ///
    /// From 01/01/2027 code `03` only means "otros conceptos": use
    /// [`Self::UnaffectedPenalty`] (`13`) for penalties.
    Penalty,
    /// `03`: otros conceptos.
    Other,
    /// `11`: ajustes de operaciones de exportación.
    ExportAdjustment,
    /// `12`: ajustes afectos al IVAP.
    IvapAdjustment,
    /// `13`: penalidades, from 01/01/2027. Only unaffected operations (rule 3507).
    UnaffectedPenalty,
}

impl DebitNoteReason {
    /// Maps a SUNAT catalog 10 code to its typed reason.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "01" => Self::Interest,
            "02" => Self::ValueIncrease,
            // `10` was emitted by previous versions of this crate.
            "03" | "10" => Self::Other,
            "11" => Self::ExportAdjustment,
            "12" => Self::IvapAdjustment,
            "13" => Self::UnaffectedPenalty,
            _ => return None,
        })
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Interest => "01",
            Self::ValueIncrease => "02",
            Self::Penalty | Self::Other => "03",
            Self::ExportAdjustment => "11",
            Self::IvapAdjustment => "12",
            Self::UnaffectedPenalty => "13",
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
    fn looks_up_official_errors_and_observations() {
        let codes = super::sunat_codes::SUNAT_CODES;
        assert_eq!(codes.len(), 2077);
        assert!(codes.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(
            sunat_error_description("4000"),
            Some("El documento ya fue presentado anteriormente.")
        );
        assert_eq!(
            sunat_error_description("4299"),
            Some("La sumatoria del total valor de venta - operaciones gravadas de línea no corresponden al total")
        );
        assert!(sunat_error_description("0127").is_some());
        assert_eq!(
            sunat_error_description("2993"),
            Some("La tasa de lGV/IVAP no es valida")
        );
        assert_eq!(
            sunat_error_description("3462"),
            Some("La tasa del IGV debe ser la misma en todas las líneas o ítems del documento")
        );
        assert_eq!(sunat_error_description("9999"), None);
        assert_eq!(sunat_error_description("HTTP"), None);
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
        for code in ["01", "02", "03", "11", "12", "13"] {
            assert_eq!(DebitNoteReason::from_code(code).unwrap().code(), code);
        }
        for code in ["25", "28", "56"] {
            assert!(!matches!(DocumentType::from(code), DocumentType::Custom(_)));
            assert_eq!(DocumentType::from(code).code(), code);
        }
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
