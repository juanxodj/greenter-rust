use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::catalog::{
    AllowanceChargeReason, CreditNoteReason, Currency, DebitNoteReason, DocumentIdType,
    DocumentType, OperationType, PaymentMethod, TaxAffectation,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    pub ruc: String,
    pub name: String,
    pub commercial_name: Option<String>,
    pub telephone: Option<String>,
    pub email: Option<String>,
    pub address: Option<Address>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Address {
    pub ubigeo: Option<String>,
    pub street: String,
    /// Urbanización (`CitySubdivisionName`).
    #[serde(default)]
    pub urbanization: Option<String>,
    /// Provincia (`CityName`).
    pub city: Option<String>,
    /// Departamento (`CountrySubentity`).
    pub country_subdivision: Option<String>,
    /// Distrito (`District`).
    #[serde(default)]
    pub district: Option<String>,
    pub country: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub document_type: DocumentIdType,
    pub document_number: String,
    pub name: String,
    /// Trade name, emitted for the receiver of retentions and perceptions.
    #[serde(default)]
    pub commercial_name: Option<String>,
    pub address: Option<Address>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub document_type: DocumentIdType,
    pub document_number: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub description: String,
    pub quantity: Decimal,
    pub unit_code: String,
    pub unit_price: Decimal,
    pub tax_percent: Decimal,
    pub tax_affectation: TaxAffectation,
    pub product_code: Option<String>,
    pub gtin: Option<String>,
    /// SUNAT product code (catalog 25): exactly eight digits (rule 3496).
    pub sunat_code: Option<String>,
    pub attributes: Vec<ProductAttribute>,
    pub charges: Vec<AllowanceCharge>,
    pub discounts: Vec<AllowanceCharge>,
    pub isc_amount: Option<Decimal>,
    pub icbper_amount: Option<Decimal>,
    pub other_tax_amount: Option<Decimal>,
    /// Cargo transport subject to detraction (operation type `1004`).
    #[serde(default)]
    pub cargo_transport: Option<CargoTransport>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductAttribute {
    pub name: String,
    pub code: String,
    pub value: Option<String>,
    #[serde(default)]
    pub quantity: Option<Decimal>,
    #[serde(default)]
    pub quantity_unit: Option<String>,
    #[serde(default)]
    pub start_date: Option<Date>,
    /// Time in `HH:MM:SS` format.
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_date: Option<Date>,
    #[serde(default)]
    pub duration_days: Option<u32>,
}

/// Cargo transport service of an invoice line. All amounts are in PEN.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CargoTransport {
    pub origin: Option<TransportPoint>,
    pub destination: Option<TransportPoint>,
    pub trip_detail: Option<String>,
    /// Reference value of the transport service (`01`).
    pub reference_value: Option<Decimal>,
    /// Reference value over the effective load (`02`).
    pub effective_load_value: Option<Decimal>,
    /// Reference value over the nominal payload (`03`).
    pub nominal_load_value: Option<Decimal>,
    #[serde(default)]
    pub legs: Vec<TransportLeg>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransportPoint {
    pub ubigeo: String,
    pub address: Option<String>,
}

/// Leg of a cargo transport trip.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransportLeg {
    pub id: String,
    pub origin_ubigeo: Option<String>,
    pub destination_ubigeo: Option<String>,
    pub description: Option<String>,
    pub effective_load_value: Option<Decimal>,
    pub nominal_load_value: Option<Decimal>,
    #[serde(default)]
    pub vehicles: Vec<TransportVehicle>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransportVehicle {
    /// MTC vehicle configuration (D.S. 058-2003-MTC).
    pub configuration: Option<String>,
    /// Payload in metric tons.
    pub payload: Option<Decimal>,
    /// Effective load in metric tons.
    pub effective_load: Option<Decimal>,
    pub reference_value_per_ton: Option<Decimal>,
    /// Whether the empty-return factor applies.
    pub empty_return: Option<bool>,
}

/// Role of the issuer in a business collaboration contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractKind {
    /// `1`: the issuer sells as part of the contract.
    Sales,
    /// `2`: the issuer sells to a participant of the contract.
    Acquisitions,
}

impl ContractKind {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "1" => Some(Self::Sales),
            "2" => Some(Self::Acquisitions),
            _ => None,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Sales => "1",
            Self::Acquisitions => "2",
        }
    }
}

/// Business collaboration contract without independent accounting
/// (rules 3497 to 3502).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollaborationContract {
    pub kind: ContractKind,
    /// Number or name of the contract, 1 to 50 characters.
    pub number: String,
    /// Description, 1 to 250 characters.
    pub description: String,
    /// Greater than 0 and lower than 100, with up to two decimals.
    pub participation_percent: Decimal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum NoteKind {
    Credit,
    Debit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum NoteReason {
    Credit(CreditNoteReason),
    Debit(DebitNoteReason),
}

impl NoteReason {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Credit(reason) => reason.code(),
            Self::Debit(reason) => reason.code(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Legend {
    pub code: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllowanceCharge {
    pub reason_code: AllowanceChargeReason,
    pub amount: Decimal,
    pub base_amount: Decimal,
    pub factor: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentInstallment {
    pub amount: Decimal,
    pub due_date: Option<Date>,
    pub currency: Option<Currency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepaidPayment {
    pub document_id: String,
    pub document_type: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentReference {
    pub id: String,
    pub document_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DespatchReference {
    pub id: String,
    pub document_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentMeans {
    pub code: PaymentMethod,
    pub authorization: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detraccion {
    pub payment_code: String,
    pub bank_account: String,
    pub good_service_code: String,
    pub percent: Decimal,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoicePerception {
    pub regime_code: String,
    pub percent: Decimal,
    pub base_amount: Decimal,
    pub amount: Decimal,
    pub total_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceRetention {
    pub regime_code: String,
    pub percent: Decimal,
    pub base_amount: Decimal,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub document_type: DocumentType,
    pub issue_date: Date,
    pub currency: Currency,
    pub company: Company,
    pub client: Client,
    pub items: Vec<Item>,
    pub operation_type: OperationType,
    pub issue_time: Option<String>,
    pub due_date: Option<Date>,
    pub legends: Vec<Legend>,
    pub observation: Option<String>,
    pub charges: Vec<AllowanceCharge>,
    pub discounts: Vec<AllowanceCharge>,
    pub installments: Vec<PaymentInstallment>,
    pub prepaid_payments: Vec<PrepaidPayment>,
    pub references: Vec<DocumentReference>,
    pub order_reference: Option<String>,
    pub despatches: Vec<DespatchReference>,
    pub payment_means: Option<PaymentMeans>,
    pub detraccion: Option<Detraccion>,
    pub perception: Option<InvoicePerception>,
    pub retention: Option<InvoiceRetention>,
    pub delivery_address: Option<Address>,
    pub incoterm: Option<String>,
    pub sales_agent: Option<Agent>,
    #[serde(default)]
    pub contract: Option<CollaborationContract>,
    /// Other participants associated with the transaction.
    #[serde(default)]
    pub participants: Vec<Client>,
    /// Customer address at the place of destination (Zofratacna sales).
    #[serde(default)]
    pub destination_address: Option<Address>,
}

impl Invoice {
    pub fn builder(
        id: impl Into<String>,
        issue_date: Date,
        company: Company,
        client: Client,
    ) -> InvoiceBuilder {
        InvoiceBuilder {
            invoice: Self {
                id: id.into(),
                document_type: DocumentType::Invoice,
                issue_date,
                currency: Currency::Pen,
                company,
                client,
                items: vec![],
                operation_type: OperationType::DomesticSale,
                issue_time: None,
                due_date: None,
                legends: vec![],
                observation: None,
                charges: vec![],
                discounts: vec![],
                installments: vec![],
                prepaid_payments: vec![],
                references: vec![],
                order_reference: None,
                despatches: vec![],
                payment_means: None,
                detraccion: None,
                perception: None,
                retention: None,
                delivery_address: None,
                incoterm: None,
                sales_agent: None,
                contract: None,
                participants: vec![],
                destination_address: None,
            },
        }
    }
}

pub struct InvoiceBuilder {
    invoice: Invoice,
}
impl InvoiceBuilder {
    pub fn currency(mut self, value: Currency) -> Self {
        self.invoice.currency = value;
        self
    }
    pub fn document_type(mut self, value: DocumentType) -> Self {
        self.invoice.document_type = value;
        self
    }
    pub fn boleta(mut self) -> Self {
        self.invoice.document_type = "03".into();
        self
    }
    pub fn add_item(mut self, item: Item) -> Self {
        self.invoice.items.push(item);
        self
    }
    pub fn operation_type(mut self, value: OperationType) -> Self {
        self.invoice.operation_type = value;
        self
    }
    pub fn issue_time(mut self, value: impl Into<String>) -> Self {
        self.invoice.issue_time = Some(value.into());
        self
    }
    pub fn due_date(mut self, value: Date) -> Self {
        self.invoice.due_date = Some(value);
        self
    }
    pub fn legend(mut self, code: impl Into<String>, value: impl Into<String>) -> Self {
        self.invoice.legends.push(Legend {
            code: code.into(),
            value: value.into(),
        });
        self
    }
    pub fn observation(mut self, value: impl Into<String>) -> Self {
        self.invoice.observation = Some(value.into());
        self
    }
    pub fn charge(mut self, charge: AllowanceCharge) -> Self {
        self.invoice.charges.push(charge);
        self
    }
    pub fn discount(mut self, discount: AllowanceCharge) -> Self {
        self.invoice.discounts.push(discount);
        self
    }
    pub fn installment(mut self, installment: PaymentInstallment) -> Self {
        self.invoice.installments.push(installment);
        self
    }
    pub fn prepaid_payment(mut self, payment: PrepaidPayment) -> Self {
        self.invoice.prepaid_payments.push(payment);
        self
    }
    pub fn reference(mut self, reference: DocumentReference) -> Self {
        self.invoice.references.push(reference);
        self
    }
    pub fn order_reference(mut self, value: impl Into<String>) -> Self {
        self.invoice.order_reference = Some(value.into());
        self
    }
    pub fn despatch(mut self, value: DespatchReference) -> Self {
        self.invoice.despatches.push(value);
        self
    }
    pub fn payment_means(mut self, value: PaymentMeans) -> Self {
        self.invoice.payment_means = Some(value);
        self
    }
    pub fn detraccion(mut self, value: Detraccion) -> Self {
        self.invoice.detraccion = Some(value);
        self
    }
    pub fn perception(mut self, value: InvoicePerception) -> Self {
        self.invoice.perception = Some(value);
        self
    }
    pub fn retention(mut self, value: InvoiceRetention) -> Self {
        self.invoice.retention = Some(value);
        self
    }
    pub fn delivery_address(mut self, value: Address) -> Self {
        self.invoice.delivery_address = Some(value);
        self
    }
    pub fn incoterm(mut self, value: impl Into<String>) -> Self {
        self.invoice.incoterm = Some(value.into());
        self
    }
    pub fn sales_agent(mut self, value: Agent) -> Self {
        self.invoice.sales_agent = Some(value);
        self
    }
    /// Declares the business collaboration contract of the operation.
    pub fn contract(mut self, value: CollaborationContract) -> Self {
        self.invoice.contract = Some(value);
        self
    }
    pub fn participant(mut self, value: Client) -> Self {
        self.invoice.participants.push(value);
        self
    }
    pub fn destination_address(mut self, value: Address) -> Self {
        self.invoice.destination_address = Some(value);
        self
    }
    pub fn build(self) -> crate::error::Result<Invoice> {
        if self.invoice.items.is_empty() {
            return Err(crate::error::GreenterError::Validation(
                "invoice needs an item".into(),
            ));
        }
        crate::validation::validate_invoice(&self.invoice)?;
        Ok(self.invoice)
    }
}

impl Invoice {
    fn sale_totals(&self) -> crate::error::Result<crate::ubl::SaleTotals> {
        crate::ubl::sale_totals(
            &self.items,
            &self.charges,
            &self.discounts,
            &self.prepaid_payments,
        )
    }

    /// Total amount payable according to the document rules.
    pub fn total(&self) -> crate::error::Result<Decimal> {
        Ok(self.sale_totals()?.payable)
    }

    /// SUNAT legend `1000` with the total amount in words.
    pub fn legend_1000(&self) -> crate::error::Result<Legend> {
        crate::letters::legend_1000_currency(self.total()?, self.currency.clone())
    }

    /// Builds the SUNAT QR payload using the digest of the signed XML.
    pub fn qr_string(&self, digest_value: &str) -> crate::error::Result<String> {
        let amounts = self.sale_totals()?;
        crate::qr::build(
            &self.company.ruc,
            self.document_type.code(),
            &self.id,
            amounts.adjusted_tax,
            amounts.payable,
            self.issue_date,
            self.client.document_type.code(),
            &self.client.document_number,
            digest_value,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub issue_date: Date,
    pub currency: Currency,
    pub company: Company,
    pub client: Client,
    pub items: Vec<Item>,
    pub kind: NoteKind,
    pub reference_id: String,
    pub reference_type: String,
    pub reason_code: NoteReason,
    pub reason: String,
    pub operation_type: OperationType,
    pub issue_time: Option<String>,
    pub legends: Vec<Legend>,
    pub observation: Option<String>,
    pub charges: Vec<AllowanceCharge>,
    pub discounts: Vec<AllowanceCharge>,
    pub installments: Vec<PaymentInstallment>,
    pub prepaid_payments: Vec<PrepaidPayment>,
    pub references: Vec<DocumentReference>,
    pub order_reference: Option<String>,
    pub despatches: Vec<DespatchReference>,
    pub payment_means: Option<PaymentMeans>,
    pub detraccion: Option<Detraccion>,
    pub perception: Option<InvoicePerception>,
    pub retention: Option<InvoiceRetention>,
    pub delivery_address: Option<Address>,
    pub incoterm: Option<String>,
    pub sales_agent: Option<Agent>,
    #[serde(default)]
    pub contract: Option<CollaborationContract>,
    /// Other participants associated with the transaction.
    #[serde(default)]
    pub participants: Vec<Client>,
}

impl Note {
    pub fn builder(
        id: impl Into<String>,
        issue_date: Date,
        company: Company,
        client: Client,
        kind: NoteKind,
        reference_id: impl Into<String>,
    ) -> NoteBuilder {
        NoteBuilder {
            note: Self {
                id: id.into(),
                issue_date,
                currency: Currency::Pen,
                company,
                client,
                items: vec![],
                kind,
                reference_id: reference_id.into(),
                reference_type: "01".into(),
                reason_code: match kind {
                    NoteKind::Credit => NoteReason::Credit(CreditNoteReason::Annulling),
                    NoteKind::Debit => NoteReason::Debit(DebitNoteReason::Interest),
                },
                reason: String::new(),
                operation_type: OperationType::DomesticSale,
                issue_time: None,
                legends: vec![],
                observation: None,
                charges: vec![],
                discounts: vec![],
                installments: vec![],
                prepaid_payments: vec![],
                references: vec![],
                order_reference: None,
                despatches: vec![],
                payment_means: None,
                detraccion: None,
                perception: None,
                retention: None,
                delivery_address: None,
                incoterm: None,
                sales_agent: None,
                contract: None,
                participants: vec![],
            },
        }
    }
}
pub struct NoteBuilder {
    note: Note,
}
impl NoteBuilder {
    pub fn currency(mut self, value: Currency) -> Self {
        self.note.currency = value;
        self
    }
    pub fn reference_type(mut self, value: impl Into<String>) -> Self {
        self.note.reference_type = value.into();
        self
    }
    pub fn reason(mut self, value: impl Into<String>) -> Self {
        self.note.reason = value.into();
        self
    }
    pub fn credit_reason(
        mut self,
        reason: CreditNoteReason,
        description: impl Into<String>,
    ) -> Self {
        self.note.reason_code = NoteReason::Credit(reason);
        self.note.reason = description.into();
        self
    }
    pub fn debit_reason(mut self, reason: DebitNoteReason, description: impl Into<String>) -> Self {
        self.note.reason_code = NoteReason::Debit(reason);
        self.note.reason = description.into();
        self
    }
    pub fn add_item(mut self, item: Item) -> Self {
        self.note.items.push(item);
        self
    }
    pub fn operation_type(mut self, value: OperationType) -> Self {
        self.note.operation_type = value;
        self
    }
    pub fn issue_time(mut self, value: impl Into<String>) -> Self {
        self.note.issue_time = Some(value.into());
        self
    }
    pub fn legend(mut self, code: impl Into<String>, value: impl Into<String>) -> Self {
        self.note.legends.push(Legend {
            code: code.into(),
            value: value.into(),
        });
        self
    }
    pub fn observation(mut self, value: impl Into<String>) -> Self {
        self.note.observation = Some(value.into());
        self
    }
    pub fn charge(mut self, charge: AllowanceCharge) -> Self {
        self.note.charges.push(charge);
        self
    }
    pub fn discount(mut self, discount: AllowanceCharge) -> Self {
        self.note.discounts.push(discount);
        self
    }
    pub fn installment(mut self, installment: PaymentInstallment) -> Self {
        self.note.installments.push(installment);
        self
    }
    pub fn prepaid_payment(mut self, payment: PrepaidPayment) -> Self {
        self.note.prepaid_payments.push(payment);
        self
    }
    pub fn reference(mut self, reference: DocumentReference) -> Self {
        self.note.references.push(reference);
        self
    }
    pub fn order_reference(mut self, value: impl Into<String>) -> Self {
        self.note.order_reference = Some(value.into());
        self
    }
    pub fn despatch(mut self, value: DespatchReference) -> Self {
        self.note.despatches.push(value);
        self
    }
    pub fn payment_means(mut self, value: PaymentMeans) -> Self {
        self.note.payment_means = Some(value);
        self
    }
    pub fn detraccion(mut self, value: Detraccion) -> Self {
        self.note.detraccion = Some(value);
        self
    }
    pub fn perception(mut self, value: InvoicePerception) -> Self {
        self.note.perception = Some(value);
        self
    }
    pub fn retention(mut self, value: InvoiceRetention) -> Self {
        self.note.retention = Some(value);
        self
    }
    pub fn delivery_address(mut self, value: Address) -> Self {
        self.note.delivery_address = Some(value);
        self
    }
    pub fn incoterm(mut self, value: impl Into<String>) -> Self {
        self.note.incoterm = Some(value.into());
        self
    }
    pub fn sales_agent(mut self, value: Agent) -> Self {
        self.note.sales_agent = Some(value);
        self
    }
    /// Declares the business collaboration contract of the operation.
    pub fn contract(mut self, value: CollaborationContract) -> Self {
        self.note.contract = Some(value);
        self
    }
    pub fn participant(mut self, value: Client) -> Self {
        self.note.participants.push(value);
        self
    }
    pub fn build(self) -> crate::error::Result<Note> {
        if self.note.items.is_empty() {
            return Err(crate::error::GreenterError::Validation(
                "note needs an item".into(),
            ));
        }
        if self.note.reason.is_empty() {
            return Err(crate::error::GreenterError::Validation(
                "note reason is required".into(),
            ));
        }
        let valid_reason = matches!(
            (self.note.kind, self.note.reason_code),
            (NoteKind::Credit, NoteReason::Credit(_)) | (NoteKind::Debit, NoteReason::Debit(_))
        );
        if !valid_reason {
            return Err(crate::error::GreenterError::Validation(
                "note reason does not match note kind".into(),
            ));
        }
        crate::validation::validate_note(&self.note)?;
        Ok(self.note)
    }
}

impl Note {
    fn sale_totals(&self) -> crate::error::Result<crate::ubl::SaleTotals> {
        crate::ubl::sale_totals(
            &self.items,
            &self.charges,
            &self.discounts,
            &self.prepaid_payments,
        )
    }

    /// Total amount payable according to the document rules.
    pub fn total(&self) -> crate::error::Result<Decimal> {
        Ok(self.sale_totals()?.payable)
    }

    /// SUNAT legend `1000` with the total amount in words.
    pub fn legend_1000(&self) -> crate::error::Result<Legend> {
        crate::letters::legend_1000_currency(self.total()?, self.currency.clone())
    }

    /// Builds the SUNAT QR payload using the digest of the signed XML.
    pub fn qr_string(&self, digest_value: &str) -> crate::error::Result<String> {
        let amounts = self.sale_totals()?;
        let document_type = match self.kind {
            NoteKind::Credit => "07",
            NoteKind::Debit => "08",
        };
        crate::qr::build(
            &self.company.ruc,
            document_type,
            &self.id,
            amounts.adjusted_tax,
            amounts.payable,
            self.issue_date,
            self.client.document_type.code(),
            &self.client.document_number,
            digest_value,
        )
    }
}

#[derive(Debug, Clone)]
pub struct CdrResponse {
    pub id: Option<String>,
    pub code: Option<String>,
    pub description: Option<String>,
    pub notes: Vec<String>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoidedDetail {
    pub document_type: DocumentType,
    pub serie: String,
    pub correlativo: u64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voided {
    pub xml_id: String,
    pub generation_date: Date,
    pub communication_date: Date,
    pub company: Company,
    pub details: Vec<VoidedDetail>,
}

/// Payment associated with a withholding or perception document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub number: Option<u32>,
    pub currency: String,
    pub amount: Decimal,
    pub date: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeRate {
    pub source_currency: String,
    pub target_currency: String,
    pub factor: Decimal,
    pub date: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetentionDetail {
    /// Catalog 01 document type of the retained receipt.
    pub document_type: String,
    pub document_id: String,
    pub issue_date: Date,
    pub total_amount: Decimal,
    pub currency: String,
    #[serde(default)]
    pub payments: Vec<Payment>,
    pub retention_date: Option<Date>,
    pub retained_amount: Option<Decimal>,
    pub payable_amount: Option<Decimal>,
    pub exchange_rate: Option<ExchangeRate>,
}

/// Withholding receipt (document type 20).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Retention {
    pub id: String,
    pub issue_date: Date,
    pub issue_time: Option<String>,
    pub company: Company,
    pub provider: Client,
    pub regime: String,
    pub percent: Decimal,
    pub retained_amount: Decimal,
    pub paid_amount: Decimal,
    pub observation: Option<String>,
    pub rounding: Option<Decimal>,
    pub details: Vec<RetentionDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerceptionDetail {
    /// Catalog 01 document type of the perceived receipt.
    pub document_type: String,
    pub document_id: String,
    pub issue_date: Date,
    pub total_amount: Decimal,
    pub currency: String,
    #[serde(default)]
    pub collections: Vec<Payment>,
    pub perception_date: Option<Date>,
    pub perceived_amount: Option<Decimal>,
    pub collectible_amount: Option<Decimal>,
    pub exchange_rate: Option<ExchangeRate>,
}

/// Perception receipt (document type 40).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Perception {
    pub id: String,
    pub issue_date: Date,
    pub issue_time: Option<String>,
    pub company: Company,
    pub provider: Client,
    pub regime: String,
    pub percent: Decimal,
    pub perceived_amount: Decimal,
    pub collected_amount: Decimal,
    pub observation: Option<String>,
    pub rounding: Option<Decimal>,
    pub exceptional_indicator: Option<String>,
    pub details: Vec<PerceptionDetail>,
}

/// Summary of reverted withholding/perception receipts (document type RR).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reversion {
    pub xml_id: String,
    pub generation_date: Date,
    pub communication_date: Date,
    pub company: Company,
    pub details: Vec<VoidedDetail>,
}

/// Free-operation amounts reported in a daily summary.
///
/// `combined` is the legacy value reported with `InstructionID` 05, which SUNAT
/// rejects from 01/01/2027 (rule 2256).
/// The category fields are reported with 06-09 and must not be combined
/// with `combined`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SummaryFree {
    #[serde(default)]
    pub combined: Decimal,
    #[serde(default)]
    pub taxed: Decimal,
    #[serde(default)]
    pub exonerated: Decimal,
    #[serde(default)]
    pub unaffected: Decimal,
    #[serde(default)]
    pub exported: Decimal,
    /// Referential IGV of free taxed operations (tax scheme 9996).
    #[serde(default)]
    pub igv: Decimal,
}

impl SummaryFree {
    pub fn has_breakdown(&self) -> bool {
        !self.taxed.is_zero()
            || !self.exonerated.is_zero()
            || !self.unaffected.is_zero()
            || !self.exported.is_zero()
    }
}

/// `InstructionID` code from SUNAT catalog 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryInstruction {
    Taxed,
    Exonerated,
    Unaffected,
    Exported,
    Free,
    FreeTaxed,
    FreeExonerated,
    FreeUnaffected,
    FreeExported,
}

impl SummaryInstruction {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Taxed => "01",
            Self::Exonerated => "02",
            Self::Unaffected => "03",
            Self::Exported => "04",
            Self::Free => "05",
            Self::FreeTaxed => "06",
            Self::FreeExonerated => "07",
            Self::FreeUnaffected => "08",
            Self::FreeExported => "09",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryDetail {
    pub document_type: DocumentType,
    pub id: String,
    pub customer_document_type: Option<DocumentIdType>,
    pub customer_document_number: Option<String>,
    pub customer_name: Option<String>,
    pub status: String,
    pub total: Decimal,
    pub taxable: Decimal,
    pub igv: Decimal,
    /// IGV rate in force, required on every line from 01/01/2027 even when it
    /// has no taxed amount (rules 2992 and 3504).
    pub igv_percent: Decimal,
    #[serde(default)]
    pub exonerated: Decimal,
    #[serde(default)]
    pub unaffected: Decimal,
    #[serde(default)]
    pub exported: Decimal,
    #[serde(default)]
    pub free: SummaryFree,
    #[serde(default)]
    pub isc: Decimal,
    #[serde(default)]
    pub icbper: Decimal,
    #[serde(default)]
    pub other_taxes: Decimal,
    #[serde(default)]
    pub other_charges: Decimal,
    /// Required for a credit/debit note in an RC; document type 03 or 12.
    #[serde(default)]
    pub reference: Option<DocumentReference>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub xml_id: String,
    pub generation_date: Date,
    pub summary_date: Date,
    pub currency: Currency,
    pub company: Company,
    pub details: Vec<SummaryDetail>,
}
impl CdrResponse {
    pub fn is_accepted(&self) -> bool {
        self.code
            .as_deref()
            .and_then(|v| v.parse::<u32>().ok())
            .map(|v| v == 0 || v >= 4000)
            .unwrap_or(false)
    }
}
