//! Sender's electronic despatch advice (guía de remisión remitente, `09`).
//!
//! Follows the GRE rules that SUNAT published on 2026-11-06. Import, export and
//! foreign goods (reasons `08`, `09` and `19`), containers and special
//! authorizations are not supported yet.
use crate::{
    error::{GreenterError, Result},
    model::{Client, Company},
    ubl::{address_line, e, gtin_identification, optional_tag, signature_reference, Document},
    validation::{valid_text, validate_ruc},
};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

pub(crate) const TRANSSHIPMENT: &str = "SUNAT_Envio_IndicadorTransbordoProgramado";
pub(crate) const LIGHT_VEHICLE: &str = "SUNAT_Envio_IndicadorTrasladoVehiculoM1L";
pub(crate) const EMPTY_CONTAINERS_RETURN: &str = "SUNAT_Envio_IndicadorRetornoVehiculoEnvaseVacio";
pub(crate) const EMPTY_VEHICLE_RETURN: &str = "SUNAT_Envio_IndicadorRetornoVehiculoVacio";
pub(crate) const CARRIER_TRIP: &str = "SUNAT_Envio_IndicadorVehiculoConductoresTransp";

/// Reason for the transfer (catalog 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferReason {
    /// `01`: venta.
    Sale,
    /// `02`: compra.
    Purchase,
    /// `03`: venta con entrega a terceros.
    SaleToThirdParty,
    /// `04`: traslado entre establecimientos de la misma empresa.
    BetweenEstablishments,
    /// `05`: consignación.
    Consignment,
    /// `06`: devolución.
    Return,
    /// `07`: recojo de bienes transformados.
    TransformedGoodsPickup,
    /// `08`: importación. Not supported yet.
    Import,
    /// `09`: exportación. Not supported yet.
    Export,
    /// `13`: otros. Requires a description.
    Other,
    /// `14`: venta sujeta a confirmación del comprador.
    SaleSubjectToConfirmation,
    /// `17`: traslado de bienes para transformación.
    ForTransformation,
    /// `18`: traslado emisor itinerante.
    ItinerantIssuer,
    /// `19`: traslado de mercancía extranjera. Not supported yet.
    ForeignGoods,
}

impl TransferReason {
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "01" => Self::Sale,
            "02" => Self::Purchase,
            "03" => Self::SaleToThirdParty,
            "04" => Self::BetweenEstablishments,
            "05" => Self::Consignment,
            "06" => Self::Return,
            "07" => Self::TransformedGoodsPickup,
            "08" => Self::Import,
            "09" => Self::Export,
            "13" => Self::Other,
            "14" => Self::SaleSubjectToConfirmation,
            "17" => Self::ForTransformation,
            "18" => Self::ItinerantIssuer,
            "19" => Self::ForeignGoods,
            _ => return None,
        })
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Sale => "01",
            Self::Purchase => "02",
            Self::SaleToThirdParty => "03",
            Self::BetweenEstablishments => "04",
            Self::Consignment => "05",
            Self::Return => "06",
            Self::TransformedGoodsPickup => "07",
            Self::Import => "08",
            Self::Export => "09",
            Self::Other => "13",
            Self::SaleSubjectToConfirmation => "14",
            Self::ForTransformation => "17",
            Self::ItinerantIssuer => "18",
            Self::ForeignGoods => "19",
        }
    }
}

/// Unit of the gross weight of the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeightUnit {
    /// `KGM`
    Kilogram,
    /// `TNE`
    Tonne,
}

impl WeightUnit {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "KGM" => Some(Self::Kilogram),
            "TNE" => Some(Self::Tonne),
            _ => None,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Kilogram => "KGM",
            Self::Tonne => "TNE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Vehicle {
    /// 6 to 8 uppercase letters and digits, without hyphen.
    pub plate: String,
    /// Tarjeta Única de Circulación or vehicle authorization certificate.
    pub circulation_card: Option<String>,
}

impl Vehicle {
    pub fn new(plate: impl Into<String>) -> Self {
        Self {
            plate: plate.into(),
            circulation_card: None,
        }
    }
    pub fn circulation_card(mut self, value: impl Into<String>) -> Self {
        self.circulation_card = Some(value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Driver {
    /// Identity document type (catalog 06), except RUC.
    pub document_type: crate::catalog::DocumentIdType,
    pub document_number: String,
    pub first_name: String,
    pub last_name: String,
    /// 9 or 10 uppercase letters and digits.
    pub license: String,
}

/// Vehicles and drivers of a transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Trip {
    pub start_date: Date,
    pub vehicle: Vehicle,
    /// Up to two.
    pub secondary_vehicles: Vec<Vehicle>,
    pub driver: Driver,
    /// Up to two.
    pub secondary_drivers: Vec<Driver>,
}

impl Trip {
    pub fn new(start_date: Date, vehicle: Vehicle, driver: Driver) -> Self {
        Self {
            start_date,
            vehicle,
            secondary_vehicles: vec![],
            driver,
            secondary_drivers: vec![],
        }
    }
    pub fn secondary_vehicle(mut self, value: Vehicle) -> Self {
        self.secondary_vehicles.push(value);
        self
    }
    pub fn secondary_driver(mut self, value: Driver) -> Self {
        self.secondary_drivers.push(value);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Carrier {
    pub ruc: String,
    pub name: String,
    /// MTC registration number, up to 20 characters.
    pub mtc_registration: Option<String>,
}

impl Carrier {
    pub fn new(ruc: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            ruc: ruc.into(),
            name: name.into(),
            mtc_registration: None,
        }
    }
    pub fn mtc_registration(mut self, value: impl Into<String>) -> Self {
        self.mtc_registration = Some(value.into());
        self
    }
}

/// Who moves the goods. Each variant only holds the data SUNAT accepts for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transport {
    /// `02`: own vehicles.
    Private(Trip),
    /// `02` in vehicles of category M1 or L, such as cars and motorcycles.
    PrivateLight {
        start_date: Date,
        plate: Option<String>,
    },
    /// `01`: a hired carrier.
    Public {
        /// Date on which the goods are handed over to the carrier.
        handover_date: Date,
        carrier: Carrier,
        /// Vehicles and drivers of the carrier, when the sender reports them.
        trip: Option<Trip>,
    },
    /// `01` in vehicles of category M1 or L.
    PublicLight {
        handover_date: Date,
        carrier: Option<Carrier>,
        plate: Option<String>,
    },
}

impl Transport {
    /// Transport mode (catalog 18).
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Public { .. } | Self::PublicLight { .. } => "01",
            Self::Private(_) | Self::PrivateLight { .. } => "02",
        }
    }
    fn is_light(&self) -> bool {
        matches!(self, Self::PrivateLight { .. } | Self::PublicLight { .. })
    }
    fn trip(&self) -> Option<&Trip> {
        match self {
            Self::Private(trip) => Some(trip),
            Self::Public { trip, .. } => trip.as_ref(),
            _ => None,
        }
    }
    fn carrier(&self) -> Option<&Carrier> {
        match self {
            Self::Public { carrier, .. } => Some(carrier),
            Self::PublicLight { carrier, .. } => carrier.as_ref(),
            _ => None,
        }
    }
    fn start_date(&self) -> Option<Date> {
        match self {
            Self::PrivateLight { start_date, .. } => Some(*start_date),
            _ => self.trip().map(|trip| trip.start_date),
        }
    }
    fn handover_date(&self) -> Option<Date> {
        match self {
            Self::Public { handover_date, .. } | Self::PublicLight { handover_date, .. } => {
                Some(*handover_date)
            }
            _ => None,
        }
    }
}

/// Establishment registered in a RUC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Establishment {
    pub ruc: String,
    /// Four digits; `0000` is the tax address.
    pub code: String,
}

/// Point of origin or destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DespatchPoint {
    /// Six digits (catalog 13).
    pub ubigeo: String,
    pub address: String,
    pub establishment: Option<Establishment>,
    /// Latitude and longitude in decimal degrees.
    pub coordinates: Option<(Decimal, Decimal)>,
}

impl DespatchPoint {
    pub fn new(ubigeo: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            ubigeo: ubigeo.into(),
            address: address.into(),
            establishment: None,
            coordinates: None,
        }
    }
    pub fn establishment(mut self, ruc: impl Into<String>, code: impl Into<String>) -> Self {
        self.establishment = Some(Establishment {
            ruc: ruc.into(),
            code: code.into(),
        });
        self
    }
    pub fn coordinates(mut self, latitude: Decimal, longitude: Decimal) -> Self {
        self.coordinates = Some((latitude, longitude));
        self
    }
}

/// Document that supports the transfer (catalog 61).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelatedDocument {
    pub document_type: String,
    pub id: String,
    /// Required for types `01`, `03`, `04`, `09`, `12` and `48`.
    pub issuer_ruc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DespatchItem {
    pub code: Option<String>,
    pub description: String,
    pub quantity: Decimal,
    pub unit_code: String,
    /// SUNAT product code (catalog 25).
    pub sunat_code: Option<String>,
    pub gtin: Option<String>,
    /// Partida arancelaria, up to 10 digits.
    pub tariff_code: Option<String>,
    /// Whether it is a "bien normalizado", which requires `sunat_code`,
    /// `tariff_code` and a related document of type `49` or `80`.
    pub normalized: bool,
}

impl DespatchItem {
    pub fn new(
        description: impl Into<String>,
        quantity: Decimal,
        unit_code: impl Into<String>,
    ) -> Self {
        Self {
            code: None,
            description: description.into(),
            quantity,
            unit_code: unit_code.into(),
            sunat_code: None,
            gtin: None,
            tariff_code: None,
            normalized: false,
        }
    }
    pub fn code(mut self, value: impl Into<String>) -> Self {
        self.code = Some(value.into());
        self
    }
    pub fn sunat_code(mut self, value: impl Into<String>) -> Self {
        self.sunat_code = Some(value.into());
        self
    }
    pub fn gtin(mut self, value: impl Into<String>) -> Self {
        self.gtin = Some(value.into());
        self
    }
    pub fn tariff_code(mut self, value: impl Into<String>) -> Self {
        self.tariff_code = Some(value.into());
        self
    }
    pub fn normalized(mut self) -> Self {
        self.normalized = true;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Shipment {
    pub reason: TransferReason,
    pub reason_description: Option<String>,
    pub gross_weight: Decimal,
    pub weight_unit: WeightUnit,
    /// Number of packages or pallets.
    pub packages: Option<u64>,
    pub transport: Transport,
    pub origin: DespatchPoint,
    /// Only optional for an itinerant issuer (`18`).
    pub destination: Option<DespatchPoint>,
    pub scheduled_transshipment: bool,
    pub returns_empty_containers: bool,
    pub returns_empty_vehicle: bool,
}

impl Shipment {
    pub fn new(
        reason: TransferReason,
        gross_weight: Decimal,
        weight_unit: WeightUnit,
        transport: Transport,
        origin: DespatchPoint,
    ) -> Self {
        Self {
            reason,
            reason_description: None,
            gross_weight,
            weight_unit,
            packages: None,
            transport,
            origin,
            destination: None,
            scheduled_transshipment: false,
            returns_empty_containers: false,
            returns_empty_vehicle: false,
        }
    }
    pub fn destination(mut self, value: DespatchPoint) -> Self {
        self.destination = Some(value);
        self
    }
    pub fn reason_description(mut self, value: impl Into<String>) -> Self {
        self.reason_description = Some(value.into());
        self
    }
    pub fn packages(mut self, value: u64) -> Self {
        self.packages = Some(value);
        self
    }
    pub fn scheduled_transshipment(mut self) -> Self {
        self.scheduled_transshipment = true;
        self
    }
    pub fn returns_empty_containers(mut self) -> Self {
        self.returns_empty_containers = true;
        self
    }
    pub fn returns_empty_vehicle(mut self) -> Self {
        self.returns_empty_vehicle = true;
        self
    }
}

/// Sender's despatch advice (`09`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SenderDespatch {
    /// `T###-########`
    pub id: String,
    pub issue_date: Date,
    /// `HH:MM:SS`
    pub issue_time: String,
    pub company: Company,
    pub recipient: Client,
    /// Only for reasons `02`, `07` and `13`.
    pub supplier: Option<Client>,
    /// Only for reasons `03` and `13`.
    pub buyer: Option<Client>,
    pub observation: Option<String>,
    pub related_documents: Vec<RelatedDocument>,
    pub shipment: Shipment,
    pub items: Vec<DespatchItem>,
}

pub struct SenderDespatchBuilder {
    despatch: SenderDespatch,
}

impl SenderDespatch {
    pub fn builder(
        id: impl Into<String>,
        issue_date: Date,
        issue_time: impl Into<String>,
        company: Company,
        recipient: Client,
        shipment: Shipment,
    ) -> SenderDespatchBuilder {
        SenderDespatchBuilder {
            despatch: Self {
                id: id.into(),
                issue_date,
                issue_time: issue_time.into(),
                company,
                recipient,
                supplier: None,
                buyer: None,
                observation: None,
                related_documents: vec![],
                shipment,
                items: vec![],
            },
        }
    }
}

impl SenderDespatchBuilder {
    pub fn supplier(mut self, value: Client) -> Self {
        self.despatch.supplier = Some(value);
        self
    }
    pub fn buyer(mut self, value: Client) -> Self {
        self.despatch.buyer = Some(value);
        self
    }
    pub fn observation(mut self, value: impl Into<String>) -> Self {
        self.despatch.observation = Some(value.into());
        self
    }
    pub fn related_document(mut self, value: RelatedDocument) -> Self {
        self.despatch.related_documents.push(value);
        self
    }
    pub fn add_item(mut self, value: DespatchItem) -> Self {
        self.despatch.items.push(value);
        self
    }
    pub fn build(self) -> Result<SenderDespatch> {
        validate_sender_despatch(&self.despatch)?;
        Ok(self.despatch)
    }
}

/// Catalog 61 entries that a sender's guide accepts, except the customs and port
/// documents (`50`, `52`, `91` and `92`), which are not supported yet.
fn related_document_name(code: &str) -> Option<&'static str> {
    Some(match code {
        "01" => "Factura",
        "03" => "Boleta de Venta",
        "04" => "Liquidación de Compra",
        "09" => "Guía de Remisión Remitente",
        "12" => "Ticket o cinta emitido por máquina registradora",
        "48" => "Comprobante de Operaciones – Ley N° 29972",
        "49" => "Constancia de Depósito - IVAP (Ley 28211)",
        "71" => "Resolución de Adjudicación de bienes – SUNAT",
        "72" => "Resolución de Comiso de bienes – SUNAT",
        "73" => "Guía de Transporte Forestal o de Fauna - SERFOR",
        "74" => "Guía de Tránsito – SUCAMEC",
        "75" => "Autorización para operar como empresa de Saneamiento Ambiental – MINSA",
        "76" => "Autorización para manejo y recojo de residuos sólidos peligrosos y no peligrosos",
        "77" => "Certificado fitosanitario la movilización de plantas, productos vegetales, y otros artículos reglamentados",
        "78" => "Registro Único de Usuarios y Transportistas de Alcohol Etílico",
        "80" => "Constancia de Depósito – Detracción",
        "81" => "Código de autorización emitida por el SCOP",
        _ => return None,
    })
}

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(GreenterError::Validation(message.into()))
}

fn ensure(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        invalid(message)
    }
}

fn digits(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn positive_digits(value: &str, max: usize) -> bool {
    digits(value, 1, max) && value.bytes().any(|byte| byte != b'0')
}

/// Uppercase letters and digits, but not only zeros.
fn uppercase_code(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && value.bytes().any(|byte| byte != b'0')
}

/// Positive decimal with up to 12 integer digits and `scale` decimals.
fn positive_decimal(value: Decimal, scale: u32) -> bool {
    value > Decimal::ZERO
        && value < Decimal::from(1_000_000_000_000_u64)
        && value.normalize().scale() <= scale
}

fn valid_time(value: &str) -> bool {
    value.len() == 8 && value.parse::<jiff::civil::Time>().is_ok()
}

fn valid_identity(document_type: &str, number: &str) -> bool {
    match document_type {
        "6" => digits(number, 11, 11),
        "1" => digits(number, 8, 8),
        "0" | "4" | "7" | "A" | "B" | "C" | "D" | "E" | "F" | "G" => {
            (1..=15).contains(&number.chars().count()) && !number.chars().any(char::is_whitespace)
        }
        _ => false,
    }
}

fn validate_person(person: &Client, role: &str) -> Result<()> {
    if !valid_identity(person.document_type.code(), &person.document_number) {
        return invalid(format!("{role} has an invalid identity document"));
    }
    if person.name.trim().is_empty() {
        return invalid(format!("{role} name is required"));
    }
    Ok(())
}

fn is_company(person: &Client, company: &Company) -> bool {
    person.document_type.code() == "6" && person.document_number == company.ruc
}

fn same_person(left: &Client, right: &Client) -> bool {
    left.document_type.code() == right.document_type.code()
        && left.document_number == right.document_number
}

/// `<series>-<number>` with one of the electronic prefixes, one of the fixed
/// series or, when allowed, a numeric series.
fn valid_series_number(id: &str, prefix: char, fixed: &[&str], numeric: bool) -> bool {
    let Some((series, number)) = id.split_once('-') else {
        return false;
    };
    let electronic = series.len() == 4
        && series.starts_with(prefix)
        && series
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    positive_digits(number, 8)
        && (electronic || fixed.contains(&series) || (numeric && digits(series, 1, 4)))
}

/// Rule 3441.
fn valid_related_id(document_type: &str, id: &str) -> bool {
    match document_type {
        "01" => valid_series_number(id, 'F', &["E001"], true),
        "03" => valid_series_number(id, 'B', &["EB01"], true),
        "04" => valid_series_number(id, 'L', &["E001"], true),
        "09" => valid_series_number(id, 'T', &["EG07", "EG02"], false),
        "12" => {
            // Both parts may contain hyphens, so any split that fits is valid.
            id.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && id.match_indices('-').any(|(index, _)| {
                    (1..=20).contains(&index) && (1..=20).contains(&(id.len() - index - 1))
                })
        }
        "48" => id
            .split_once('-')
            .is_some_and(|(series, number)| digits(series, 1, 4) && positive_digits(number, 7)),
        "49" | "80" => positive_digits(id, 15),
        "81" => (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric()),
        _ => (1..=100).contains(&id.chars().count()) && !id.chars().any(char::is_whitespace),
    }
}

fn validate_related_documents(despatch: &SenderDespatch) -> Result<()> {
    let sender = despatch.company.ruc.as_str();
    let reason = despatch.shipment.reason;
    let documents = &despatch.related_documents;
    for (index, document) in documents.iter().enumerate() {
        let code = document.document_type.as_str();
        if related_document_name(code).is_none() {
            return invalid(format!(
                "related document type {code} is not supported in a sender's guide"
            ));
        }
        if !valid_related_id(code, &document.id) {
            return invalid(format!(
                "related document {} has an invalid format for type {code}",
                document.id
            ));
        }
        ensure(
            !documents[..index]
                .iter()
                .any(|other| other.document_type == code && other.id == document.id),
            "related documents cannot be repeated",
        )?;
        let Some(issuer) = document.issuer_ruc.as_deref() else {
            ensure(
                !matches!(code, "01" | "03" | "04" | "09" | "12" | "48"),
                "the RUC of the issuer of the related document is required",
            )?;
            continue;
        };
        ensure(
            digits(issuer, 11, 11),
            "the RUC of the issuer of the related document must contain 11 digits",
        )?;
        // Rule 3381.
        let expected = match (reason, code) {
            (_, "09")
            | (TransferReason::Sale | TransferReason::SaleToThirdParty, "01" | "03" | "12")
            | (TransferReason::Purchase, "04" | "48") => Some(sender),
            (TransferReason::Return, "01" | "03" | "12") => {
                Some(despatch.recipient.document_number.as_str())
            }
            _ => None,
        };
        if expected.is_some_and(|expected| expected != issuer) {
            return invalid(format!(
                "related document {} must be issued by {} for transfer reason {}",
                document.id,
                expected.unwrap_or_default(),
                reason.code()
            ));
        }
    }
    Ok(())
}

fn validate_parties(despatch: &SenderDespatch) -> Result<()> {
    use TransferReason as Reason;
    let reason = despatch.shipment.reason;
    let recipient = &despatch.recipient;
    validate_ruc(&despatch.company.ruc)?;
    ensure(
        !despatch.company.name.trim().is_empty(),
        "sender name is required",
    )?;
    validate_person(recipient, "recipient")?;
    // Rule 3417.
    ensure(
        !matches!(reason, Reason::Return | Reason::ForTransformation)
            || recipient.document_type.code() == "6",
        "this transfer reason requires a recipient with RUC",
    )?;
    // Rules 2554 and 2555.
    let to_itself = is_company(recipient, &despatch.company);
    match reason {
        Reason::Purchase
        | Reason::BetweenEstablishments
        | Reason::ItinerantIssuer
        | Reason::TransformedGoodsPickup => ensure(
            to_itself,
            "this transfer reason requires the sender as recipient",
        )?,
        Reason::Other => {}
        _ => ensure(
            !to_itself,
            "the recipient must differ from the sender for this transfer reason",
        )?,
    }
    if let Some(supplier) = &despatch.supplier {
        validate_person(supplier, "supplier")?;
        let code = supplier.document_type.code();
        // Rules 3447 and 4054.
        ensure(
            match reason {
                Reason::Purchase => matches!(code, "1" | "4" | "6" | "7"),
                Reason::TransformedGoodsPickup => code == "6",
                Reason::Other => true,
                _ => false,
            },
            "the supplier or its document type is not accepted for this transfer reason",
        )?;
        if reason != Reason::Other {
            ensure(
                !is_company(supplier, &despatch.company),
                "the supplier must differ from the sender",
            )?;
            // Rule 3442.
            let mut issuers = despatch
                .related_documents
                .iter()
                .filter(|document| matches!(document.document_type.as_str(), "01" | "03" | "12"))
                .peekable();
            ensure(
                issuers.peek().is_none()
                    || issuers.any(|document| {
                        document.issuer_ruc.as_deref() == Some(supplier.document_number.as_str())
                    }),
                "the supplier must be the issuer of a related sales document",
            )?;
        }
    }
    if let Some(buyer) = &despatch.buyer {
        validate_person(buyer, "buyer")?;
        // Rule 4377.
        ensure(
            matches!(reason, Reason::SaleToThirdParty | Reason::Other),
            "the buyer is only accepted for transfer reasons 03 and 13",
        )?;
        ensure(
            reason == Reason::Other
                || !(is_company(buyer, &despatch.company) || same_person(buyer, recipient)),
            "the buyer must differ from the sender and the recipient",
        )?;
    }
    Ok(())
}

fn validate_driver(driver: &Driver) -> Result<()> {
    let code = driver.document_type.code();
    ensure(
        code != "6" && valid_identity(code, &driver.document_number),
        "driver has an invalid identity document",
    )?;
    ensure(
        !driver.first_name.trim().is_empty() && !driver.last_name.trim().is_empty(),
        "driver first and last names are required",
    )?;
    ensure(
        uppercase_code(&driver.license, 9, 10),
        "driver license must contain 9 or 10 uppercase letters and digits",
    )
}

fn validate_plate(plate: &str) -> Result<()> {
    ensure(
        uppercase_code(plate, 6, 8),
        "vehicle plate must contain 6 to 8 uppercase letters and digits, without hyphen",
    )
}

fn validate_trip(trip: &Trip) -> Result<()> {
    ensure(
        trip.secondary_vehicles.len() <= 2 && trip.secondary_drivers.len() <= 2,
        "a guide accepts up to two secondary vehicles and two secondary drivers",
    )?;
    for vehicle in std::iter::once(&trip.vehicle).chain(&trip.secondary_vehicles) {
        validate_plate(&vehicle.plate)?;
        ensure(
            vehicle
                .circulation_card
                .as_deref()
                .is_none_or(|value| uppercase_code(value, 10, 15)),
            "circulation card must contain 10 to 15 uppercase letters and digits",
        )?;
    }
    std::iter::once(&trip.driver)
        .chain(&trip.secondary_drivers)
        .try_for_each(validate_driver)?;
    if let [first, second] = trip.secondary_drivers.as_slice() {
        ensure(
            first.license != second.license,
            "secondary drivers cannot share a license",
        )?;
    }
    Ok(())
}

fn validate_transport(despatch: &SenderDespatch) -> Result<()> {
    let transport = &despatch.shipment.transport;
    if let Some(trip) = transport.trip() {
        validate_trip(trip)?;
    }
    if let Transport::PrivateLight { plate, .. } | Transport::PublicLight { plate, .. } = transport
    {
        plate.as_deref().map(validate_plate).transpose()?;
    }
    if let Some(carrier) = transport.carrier() {
        ensure(
            validate_ruc(&carrier.ruc).is_ok(),
            "carrier has an invalid RUC",
        )?;
        ensure(!carrier.name.trim().is_empty(), "carrier name is required")?;
        ensure(
            carrier.ruc != despatch.company.ruc,
            "the carrier must differ from the sender",
        )?;
        ensure(
            carrier.mtc_registration.as_deref().is_none_or(|value| {
                (1..=20).contains(&value.len())
                    && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }),
            "carrier MTC registration must contain up to 20 letters and digits",
        )?;
    }
    // Rules 3343, 3616 and 3618.
    if let Some(handover) = transport.handover_date() {
        ensure(
            handover >= despatch.issue_date,
            "the handover date cannot precede the issue date",
        )?;
    }
    let earliest = transport.handover_date().unwrap_or(despatch.issue_date);
    ensure(
        transport.start_date().is_none_or(|date| date >= earliest),
        "the transfer cannot start before the issue or handover date",
    )?;
    // Rule 3615.
    ensure(
        !(despatch.shipment.scheduled_transshipment
            && matches!(transport, Transport::Public { trip: Some(_), .. })),
        "a scheduled transshipment cannot report the vehicles and drivers of the carrier",
    )
}

fn validate_point(point: &DespatchPoint, name: &str) -> Result<()> {
    if !digits(&point.ubigeo, 6, 6) {
        return invalid(format!("{name} ubigeo must contain 6 digits"));
    }
    if !valid_text(&point.address, 3, 500) {
        return invalid(format!(
            "{name} address must contain 3 to 500 characters on one line"
        ));
    }
    if let Some(establishment) = &point.establishment {
        if !digits(&establishment.ruc, 11, 11) || !digits(&establishment.code, 4, 4) {
            return invalid(format!(
                "{name} establishment requires an 11-digit RUC and a 4-digit code"
            ));
        }
    }
    if let Some((latitude, longitude)) = point.coordinates {
        if latitude.abs() > Decimal::from(90)
            || longitude.abs() > Decimal::from(180)
            || latitude.normalize().scale() > 8
            || longitude.normalize().scale() > 8
        {
            return invalid(format!("{name} coordinates are invalid"));
        }
    }
    Ok(())
}

fn validate_points(despatch: &SenderDespatch) -> Result<()> {
    use TransferReason as Reason;
    let shipment = &despatch.shipment;
    let ruc_at = |point: &DespatchPoint| {
        point
            .establishment
            .as_ref()
            .map(|establishment| establishment.ruc == despatch.company.ruc)
    };
    validate_point(&shipment.origin, "origin")?;
    let origin = ruc_at(&shipment.origin);
    let Some(destination) = &shipment.destination else {
        return ensure(
            shipment.reason == Reason::ItinerantIssuer,
            "the destination is required for this transfer reason",
        );
    };
    validate_point(destination, "destination")?;
    let destination = ruc_at(destination);
    // Rules 3365, 3369, 3411, 3414 and 3416.
    match shipment.reason {
        Reason::BetweenEstablishments => ensure(
            origin == Some(true) && destination == Some(true),
            "transfers between establishments require the sender's establishment codes at both points",
        ),
        Reason::Purchase | Reason::TransformedGoodsPickup => ensure(
            origin != Some(true),
            "the origin cannot be an establishment of the sender for this transfer reason",
        ),
        Reason::ItinerantIssuer => ensure(
            destination.is_none(),
            "an itinerant issuer cannot report a destination establishment",
        ),
        Reason::Other => Ok(()),
        _ => ensure(
            destination != Some(true),
            "the destination cannot be an establishment of the sender for this transfer reason",
        ),
    }
}

fn validate_items(despatch: &SenderDespatch) -> Result<()> {
    ensure(
        (1..=9999).contains(&despatch.items.len()),
        "a guide needs between 1 and 9999 items",
    )?;
    let deposit = despatch
        .related_documents
        .iter()
        .any(|document| matches!(document.document_type.as_str(), "49" | "80"));
    for item in &despatch.items {
        ensure(
            !item.description.trim().is_empty(),
            "item description is required",
        )?;
        ensure(
            positive_decimal(item.quantity, 10),
            "item quantity must be positive, with up to 10 decimals",
        )?;
        ensure(
            !item.unit_code.trim().is_empty(),
            "item unit code is required",
        )?;
        ensure(
            item.sunat_code
                .as_deref()
                .is_none_or(|code| positive_digits(code, 8)),
            "item SUNAT product code must contain up to 8 digits",
        )?;
        ensure(
            item.gtin.as_deref().is_none_or(|code| {
                (1..=14).contains(&code.len())
                    && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }),
            "item GTIN must contain up to 14 letters and digits",
        )?;
        ensure(
            item.tariff_code
                .as_deref()
                .is_none_or(|code| positive_digits(code, 10)),
            "item tariff code must contain up to 10 digits",
        )?;
        // Rules 3372, 3379 and 3426.
        ensure(
            !item.normalized
                || (item.sunat_code.is_some() && item.tariff_code.is_some() && deposit),
            "normalized goods require SUNAT code, tariff code and a related document 49 or 80",
        )?;
    }
    // Rule 3352.
    ensure(
        !deposit || despatch.items.iter().any(|item| item.tariff_code.is_some()),
        "related documents 49 and 80 require an item with tariff code",
    )
}

/// Validates the local GRE rules. SUNAT also checks its own records: RUC and DNI,
/// ubigeos, establishments, plates, licenses and product codes.
pub fn validate_sender_despatch(despatch: &SenderDespatch) -> Result<()> {
    let shipment = &despatch.shipment;
    if matches!(
        shipment.reason,
        TransferReason::Import | TransferReason::Export | TransferReason::ForeignGoods
    ) {
        return invalid(format!(
            "transfer reason {} is not supported yet",
            shipment.reason.code()
        ));
    }
    ensure(
        valid_series_number(&despatch.id, 'T', &[], false),
        "guide ID must use the format T###-######## with a number greater than zero",
    )?;
    ensure(
        valid_time(&despatch.issue_time),
        "issue time must use the format HH:MM:SS",
    )?;
    ensure(
        despatch
            .observation
            .as_deref()
            .is_none_or(|value| valid_text(value, 1, 250)),
        "observation must contain up to 250 characters on one line",
    )?;
    // Rules 3457 and 4190.
    let description = shipment.reason_description.as_deref();
    ensure(
        match shipment.reason {
            TransferReason::Other => description.is_some_and(|value| {
                valid_text(value, 3, 100)
                    && value.chars().filter(|ch| ch.is_alphabetic()).count() >= 3
            }),
            _ => description.is_none_or(|value| valid_text(value, 1, 100)),
        },
        "transfer reason 13 requires a description of 3 to 100 characters on one line",
    )?;
    ensure(
        positive_decimal(shipment.gross_weight, 3),
        "gross weight must be positive, with up to 3 decimals",
    )?;
    ensure(
        shipment
            .packages
            .is_none_or(|value| (1..10_000_000_000_000).contains(&value)),
        "number of packages must contain up to 13 digits",
    )?;
    validate_parties(despatch)?;
    validate_related_documents(despatch)?;
    validate_transport(despatch)?;
    validate_points(despatch)?;
    validate_items(despatch)
}

const IDENTITY_ATTRIBUTES: &str = "schemeName=\"Documento de Identidad\" schemeAgencyName=\"PE:SUNAT\" schemeURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo06\"";

fn identity_xml(document_type: &str, number: &str) -> String {
    format!(
        "<cbc:ID schemeID=\"{}\" {IDENTITY_ATTRIBUTES}>{}</cbc:ID>",
        e(document_type),
        e(number)
    )
}

fn party_xml(tag: &str, document_type: &str, number: &str, name: &str) -> String {
    format!(
        "<cac:{tag}><cac:Party><cac:PartyIdentification>{}</cac:PartyIdentification><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:{tag}>",
        identity_xml(document_type, number),
        e(name)
    )
}

fn client_xml(tag: &str, client: &Client) -> String {
    party_xml(
        tag,
        client.document_type.code(),
        &client.document_number,
        &client.name,
    )
}

fn related_document_xml(document: &RelatedDocument) -> String {
    let issuer = document
        .issuer_ruc
        .as_deref()
        .map(|ruc| {
            format!(
                "<cac:IssuerParty><cac:PartyIdentification>{}</cac:PartyIdentification></cac:IssuerParty>",
                identity_xml("6", ruc)
            )
        })
        .unwrap_or_default();
    format!(
        "<cac:AdditionalDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode listAgencyName=\"PE:SUNAT\" listName=\"Documento relacionado al transporte\" listURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo61\">{}</cbc:DocumentTypeCode><cbc:DocumentType>{}</cbc:DocumentType>{issuer}</cac:AdditionalDocumentReference>",
        e(&document.id),
        e(&document.document_type),
        related_document_name(&document.document_type).unwrap_or_default()
    )
}

fn point_xml(tag: &str, point: &DespatchPoint) -> String {
    let establishment = point
        .establishment
        .as_ref()
        .map(|value| format!(
            "<cbc:AddressTypeCode listID=\"{}\" listAgencyName=\"PE:SUNAT\" listName=\"Establecimientos anexos\">{}</cbc:AddressTypeCode>",
            e(&value.ruc),
            e(&value.code)
        ))
        .unwrap_or_default();
    let coordinates = point
        .coordinates
        .map(|(latitude, longitude)| format!(
            "<cac:LocationCoordinate><cbc:LatitudeDegreesMeasure unitCode=\"DD\">{}</cbc:LatitudeDegreesMeasure><cbc:LongitudeDegreesMeasure unitCode=\"DD\">{}</cbc:LongitudeDegreesMeasure></cac:LocationCoordinate>",
            latitude.normalize(),
            longitude.normalize()
        ))
        .unwrap_or_default();
    format!(
        "<cac:{tag}><cbc:ID schemeAgencyName=\"PE:INEI\" schemeName=\"Ubigeos\">{}</cbc:ID>{establishment}{}{coordinates}</cac:{tag}>",
        e(&point.ubigeo),
        address_line(Some(&point.address))
    )
}

fn driver_xml(driver: &Driver, role: &str) -> String {
    format!(
        "<cac:DriverPerson>{}<cbc:FirstName>{}</cbc:FirstName><cbc:FamilyName>{}</cbc:FamilyName><cbc:JobTitle>{role}</cbc:JobTitle><cac:IdentityDocumentReference><cbc:ID>{}</cbc:ID></cac:IdentityDocumentReference></cac:DriverPerson>",
        identity_xml(driver.document_type.code(), &driver.document_number),
        e(&driver.first_name),
        e(&driver.last_name),
        e(&driver.license)
    )
}

fn stage_xml(transport: &Transport) -> String {
    let period = transport
        .start_date()
        .map(|date| {
            format!("<cac:TransitPeriod><cbc:StartDate>{date}</cbc:StartDate></cac:TransitPeriod>")
        })
        .unwrap_or_default();
    let carrier = transport
        .carrier()
        .map(|carrier| format!(
            "<cac:CarrierParty><cac:PartyIdentification>{}</cac:PartyIdentification><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName>{}</cac:PartyLegalEntity></cac:CarrierParty>",
            identity_xml("6", &carrier.ruc),
            e(&carrier.name),
            optional_tag("cbc:CompanyID", carrier.mtc_registration.as_deref())
        ))
        .unwrap_or_default();
    let handover = transport
        .handover_date()
        .map(|date| format!(
            "<cac:LoadingTransportEvent><cbc:OccurrenceDate>{date}</cbc:OccurrenceDate></cac:LoadingTransportEvent>"
        ))
        .unwrap_or_default();
    let drivers = transport
        .trip()
        .map(|trip| {
            let secondary = trip
                .secondary_drivers
                .iter()
                .map(|driver| driver_xml(driver, "Secundario"))
                .collect::<String>();
            format!("{}{secondary}", driver_xml(&trip.driver, "Principal"))
        })
        .unwrap_or_default();
    format!(
        "<cac:ShipmentStage><cbc:TransportModeCode listName=\"Modalidad de traslado\" listAgencyName=\"PE:SUNAT\" listURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo18\">{}</cbc:TransportModeCode>{period}{carrier}{handover}{drivers}</cac:ShipmentStage>",
        transport.code()
    )
}

fn vehicle_body(vehicle: &Vehicle) -> String {
    let card = vehicle
        .circulation_card
        .as_deref()
        .map(|value| format!(
            "<cac:ApplicableTransportMeans><cbc:RegistrationNationalityID>{}</cbc:RegistrationNationalityID></cac:ApplicableTransportMeans>",
            e(value)
        ))
        .unwrap_or_default();
    format!("<cbc:ID>{}</cbc:ID>{card}", e(&vehicle.plate))
}

fn vehicles_xml(transport: &Transport) -> String {
    let body = match transport {
        Transport::PrivateLight { plate, .. } | Transport::PublicLight { plate, .. } => plate
            .as_deref()
            .map(|plate| format!("<cbc:ID>{}</cbc:ID>", e(plate))),
        _ => transport.trip().map(|trip| {
            let secondary = trip
                .secondary_vehicles
                .iter()
                .map(|vehicle| {
                    format!(
                        "<cac:AttachedTransportEquipment>{}</cac:AttachedTransportEquipment>",
                        vehicle_body(vehicle)
                    )
                })
                .collect::<String>();
            format!("{}{secondary}", vehicle_body(&trip.vehicle))
        }),
    };
    body.map(|body| format!(
        "<cac:TransportHandlingUnit><cac:TransportEquipment>{body}</cac:TransportEquipment></cac:TransportHandlingUnit>"
    ))
    .unwrap_or_default()
}

fn shipment_xml(shipment: &Shipment) -> String {
    let transport = &shipment.transport;
    let indicators = [
        (shipment.scheduled_transshipment, TRANSSHIPMENT),
        (transport.is_light(), LIGHT_VEHICLE),
        (shipment.returns_empty_containers, EMPTY_CONTAINERS_RETURN),
        (shipment.returns_empty_vehicle, EMPTY_VEHICLE_RETURN),
        (
            matches!(transport, Transport::Public { trip: Some(_), .. }),
            CARRIER_TRIP,
        ),
    ]
    .into_iter()
    .filter(|(active, _)| *active)
    .map(|(_, name)| format!("<cbc:SpecialInstructions>{name}</cbc:SpecialInstructions>"))
    .collect::<String>();
    let packages = shipment
        .packages
        .map(|value| format!(
            "<cbc:TotalTransportHandlingUnitQuantity>{value}</cbc:TotalTransportHandlingUnitQuantity>"
        ))
        .unwrap_or_default();
    let destination = shipment
        .destination
        .as_ref()
        .map(|point| point_xml("DeliveryAddress", point))
        .unwrap_or_default();
    format!(
        "<cac:Shipment><cbc:ID>SUNAT_Envio</cbc:ID><cbc:HandlingCode listAgencyName=\"PE:SUNAT\" listName=\"Motivo de traslado\" listURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo20\">{}</cbc:HandlingCode>{}<cbc:GrossWeightMeasure unitCode=\"{}\">{}</cbc:GrossWeightMeasure>{packages}{indicators}{}<cac:Delivery>{destination}<cac:Despatch>{}</cac:Despatch></cac:Delivery>{}</cac:Shipment>",
        shipment.reason.code(),
        optional_tag(
            "cbc:HandlingInstructions",
            shipment.reason_description.as_deref()
        ),
        shipment.weight_unit.code(),
        shipment.gross_weight.normalize(),
        stage_xml(transport),
        point_xml("DespatchAddress", &shipment.origin),
        vehicles_xml(transport)
    )
}

fn item_xml(index: usize, item: &DespatchItem) -> String {
    let number = index + 1;
    let code = item
        .code
        .as_deref()
        .map(|code| {
            format!(
            "<cac:SellersItemIdentification><cbc:ID>{}</cbc:ID></cac:SellersItemIdentification>",
            e(code)
        )
        })
        .unwrap_or_default();
    let sunat = item
        .sunat_code
        .as_deref()
        .map(|code| format!(
            "<cac:CommodityClassification><cbc:ItemClassificationCode listID=\"UNSPSC\" listAgencyName=\"GS1 US\" listName=\"Item Classification\">{}</cbc:ItemClassificationCode></cac:CommodityClassification>",
            e(code)
        ))
        .unwrap_or_default();
    let properties = [
        (
            "Partida arancelaria",
            "7020",
            item.tariff_code.as_deref(),
        ),
        (
            "Indicador de bien normalizado",
            "7022",
            item.normalized.then_some("1"),
        ),
    ]
    .into_iter()
    .filter_map(|(name, code, value)| value.map(|value| (name, code, value)))
    .map(|(name, code, value)| format!(
        "<cac:AdditionalItemProperty><cbc:Name>{name}</cbc:Name><cbc:NameCode listName=\"Propiedad del item\" listAgencyName=\"PE:SUNAT\" listURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo55\">{code}</cbc:NameCode><cbc:Value>{}</cbc:Value></cac:AdditionalItemProperty>",
        e(value)
    ))
    .collect::<String>();
    format!(
        "<cac:DespatchLine><cbc:ID>{number}</cbc:ID><cbc:DeliveredQuantity unitCode=\"{}\" unitCodeListID=\"UN/ECE rec 20\" unitCodeListAgencyName=\"United Nations Economic Commission for Europe\">{}</cbc:DeliveredQuantity><cac:OrderLineReference><cbc:LineID>{number}</cbc:LineID></cac:OrderLineReference><cac:Item><cbc:Description>{}</cbc:Description>{code}{}{sunat}{properties}</cac:Item></cac:DespatchLine>",
        e(&item.unit_code),
        item.quantity.normalize(),
        e(&item.description),
        item.gtin
            .as_deref()
            .map(gtin_identification)
            .unwrap_or_default()
    )
}

impl Document for SenderDespatch {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        format!("{}-09-{}", self.company.ruc, self.id)
    }
    fn xml(&self) -> Result<String> {
        validate_sender_despatch(self)?;
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><DespatchAdvice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:DespatchAdvice-2\" xmlns:cac=\"urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2\" xmlns:cbc=\"urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2\" xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\" xmlns:ext=\"urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2\"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.1</cbc:UBLVersionID><cbc:CustomizationID>2.0</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate><cbc:IssueTime>{}</cbc:IssueTime><cbc:DespatchAdviceTypeCode listAgencyName=\"PE:SUNAT\" listName=\"Tipo de Documento\" listURI=\"urn:pe:gob:sunat:cpe:see:gem:catalogos:catalogo01\">09</cbc:DespatchAdviceTypeCode>{}{}{}{}{}{}{}{}{}</DespatchAdvice>",
            e(&self.id),
            self.issue_date,
            e(&self.issue_time),
            optional_tag("cbc:Note", self.observation.as_deref()),
            self.related_documents
                .iter()
                .map(related_document_xml)
                .collect::<String>(),
            signature_reference(&self.company),
            party_xml(
                "DespatchSupplierParty",
                "6",
                &self.company.ruc,
                &self.company.name
            ),
            client_xml("DeliveryCustomerParty", &self.recipient),
            self.buyer
                .as_ref()
                .map(|buyer| client_xml("BuyerCustomerParty", buyer))
                .unwrap_or_default(),
            self.supplier
                .as_ref()
                .map(|supplier| client_xml("SellerSupplierParty", supplier))
                .unwrap_or_default(),
            shipment_xml(&self.shipment),
            self.items
                .iter()
                .enumerate()
                .map(|(index, item)| item_xml(index, item))
                .collect::<String>()
        ))
    }
}
