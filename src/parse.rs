use crate::{
    catalog::{
        AllowanceChargeReason, CreditNoteReason, Currency, DebitNoteReason, DocumentIdType,
        DocumentType, OperationType, PaymentMethod, TaxAffectation,
    },
    despatch::{
        Carrier, DespatchItem, DespatchPoint, Driver, Establishment, RelatedDocument,
        SenderDespatch, Shipment, TransferReason, Transport, Trip, Vehicle, WeightUnit,
        EMPTY_CONTAINERS_RETURN, EMPTY_VEHICLE_RETURN, LIGHT_VEHICLE, TRANSSHIPMENT,
    },
    error::{GreenterError, Result},
    model::{
        Address, Agent, AllowanceCharge, CargoTransport, Client, CollaborationContract, Company,
        ContractKind, DespatchReference, Detraccion, DocumentReference, ExchangeRate, Invoice,
        InvoicePerception, InvoiceRetention, Item, Legend, Note, NoteKind, NoteReason, Payment,
        PaymentInstallment, PaymentMeans, Perception, PerceptionDetail, PrepaidPayment,
        ProductAttribute, Retention, RetentionDetail, Reversion, Summary, SummaryDetail,
        SummaryFree, TransportLeg, TransportPoint, TransportVehicle, Voided, VoidedDetail,
    },
};
use jiff::civil::Date;
use roxmltree::{Document, Node};
use rust_decimal::Decimal;

/// A document parsed from SUNAT UBL XML.
#[derive(Debug, Clone)]
pub enum ParsedDocument {
    Invoice(Invoice),
    Receipt(Invoice),
    Note(Note),
    Summary(Summary),
    Voided(Voided),
    Retention(Retention),
    Perception(Perception),
    Reversion(Reversion),
}

/// Parses a SUNAT invoice (`01`).
pub fn invoice(xml: &str) -> Result<Invoice> {
    parse_sale(xml, false)
}

/// Parses a SUNAT receipt / boleta (`03`).
pub fn receipt(xml: &str) -> Result<Invoice> {
    parse_sale(xml, true)
}

fn parse_sale(xml: &str, expect_receipt: bool) -> Result<Invoice> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "Invoice" {
        return Err(fail("XML root is not Invoice"));
    }
    let document_type = match required_text(root, "InvoiceTypeCode", "invoice type")? {
        "01" => DocumentType::Invoice,
        "03" => DocumentType::Receipt,
        other => {
            return Err(fail(format!(
                "unsupported invoice type code {other}; expected 01 or 03"
            )))
        }
    };
    if expect_receipt != matches!(document_type, DocumentType::Receipt) {
        return Err(fail(if expect_receipt {
            "document is not a receipt (03)"
        } else {
            "document is not an invoice (01)"
        }));
    }
    let header = parse_header(root)?;
    let items = children(root, "InvoiceLine")
        .into_iter()
        .map(|line| parse_item(line, "InvoicedQuantity"))
        .collect::<Result<Vec<_>>>()?;
    Ok(Invoice {
        id: header.id,
        document_type,
        issue_date: header.issue_date,
        currency: header.currency,
        company: header.company,
        client: header.client,
        items,
        operation_type: header.operation_type,
        issue_time: header.issue_time,
        due_date: header.due_date,
        legends: header.legends,
        observation: header.observation,
        charges: header.charges,
        discounts: header.discounts,
        installments: header.installments,
        prepaid_payments: header.prepaid_payments,
        references: header.references,
        order_reference: header.order_reference,
        despatches: header.despatches,
        payment_means: header.payment_means,
        detraccion: header.detraccion,
        perception: header.perception,
        retention: header.retention,
        delivery_address: header.delivery_address,
        incoterm: header.incoterm,
        sales_agent: header.sales_agent,
        contract: header.contract,
        participants: header.participants,
        destination_address: header.destination_address,
    })
}

/// Parses a credit or debit note (`07` / `08`).
pub fn note(xml: &str) -> Result<Note> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    let kind = match root.tag_name().name() {
        "CreditNote" => NoteKind::Credit,
        "DebitNote" => NoteKind::Debit,
        other => return Err(fail(format!("unsupported note root {other}"))),
    };
    let (line_tag, quantity_tag) = match kind {
        NoteKind::Credit => ("CreditNoteLine", "CreditedQuantity"),
        NoteKind::Debit => ("DebitNoteLine", "DebitedQuantity"),
    };
    let header = parse_header(root)?;
    let discrepancy = child(root, "DiscrepancyResponse")
        .ok_or_else(|| fail("note is missing DiscrepancyResponse"))?;
    let code = required_text(discrepancy, "ResponseCode", "note reason code")?;
    let reason = required_text(discrepancy, "Description", "note reason")?.to_owned();
    let reason_code = match kind {
        NoteKind::Credit => NoteReason::Credit(
            CreditNoteReason::from_code(code)
                .ok_or_else(|| fail(format!("unknown credit note reason code {code}")))?,
        ),
        NoteKind::Debit => NoteReason::Debit(
            DebitNoteReason::from_code(code)
                .ok_or_else(|| fail(format!("unknown debit note reason code {code}")))?,
        ),
    };
    let billing = child(root, "BillingReference")
        .and_then(|value| child(value, "InvoiceDocumentReference"))
        .ok_or_else(|| fail("note is missing BillingReference"))?;
    let reference_id = required_text(billing, "ID", "referenced document ID")?.to_owned();
    let reference_type =
        required_text(billing, "DocumentTypeCode", "referenced document type")?.to_owned();
    let items = children(root, line_tag)
        .into_iter()
        .map(|line| parse_item(line, quantity_tag))
        .collect::<Result<Vec<_>>>()?;
    Ok(Note {
        id: header.id,
        issue_date: header.issue_date,
        currency: header.currency,
        company: header.company,
        client: header.client,
        items,
        kind,
        reference_id,
        reference_type,
        reason_code,
        reason,
        operation_type: header.operation_type,
        issue_time: header.issue_time,
        legends: header.legends,
        observation: header.observation,
        charges: header.charges,
        discounts: header.discounts,
        installments: header.installments,
        prepaid_payments: header.prepaid_payments,
        references: header.references,
        order_reference: header.order_reference,
        despatches: header.despatches,
        payment_means: header.payment_means,
        detraccion: header.detraccion,
        perception: header.perception,
        retention: header.retention,
        delivery_address: header.delivery_address,
        incoterm: header.incoterm,
        sales_agent: header.sales_agent,
        contract: header.contract,
        participants: header.participants,
    })
}

/// Parses a daily summary (`RC`).
pub fn summary(xml: &str) -> Result<Summary> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "SummaryDocuments" {
        return Err(fail("XML root is not SummaryDocuments"));
    }
    let raw_id = required_text(root, "ID", "summary ID")?;
    let xml_id = raw_id
        .strip_prefix("RC-")
        .ok_or_else(|| fail("summary ID must start with RC-"))?
        .to_owned();
    let generation_date = parse_date(required_text(root, "IssueDate", "summary issue date")?)?;
    let summary_date = parse_date(required_text(
        root,
        "ReferenceDate",
        "summary reference date",
    )?)?;
    let company = parse_summary_company(
        child(root, "AccountingSupplierParty")
            .ok_or_else(|| fail("summary is missing AccountingSupplierParty"))?,
    )?;
    let details = children(root, "SummaryDocumentsLine")
        .into_iter()
        .map(parse_summary_detail)
        .collect::<Result<Vec<_>>>()?;
    let currency = children(root, "SummaryDocumentsLine")
        .first()
        .and_then(|line| child(*line, "TotalAmount"))
        .and_then(|node| node.attribute("currencyID"))
        .map(|code| Currency::from(code.to_owned()))
        .unwrap_or(Currency::Pen);
    Ok(Summary {
        xml_id,
        generation_date,
        summary_date,
        currency,
        company,
        details,
    })
}

/// Parses a voided-documents communication (`RA`).
pub fn voided(xml: &str) -> Result<Voided> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "VoidedDocuments" {
        return Err(fail("XML root is not VoidedDocuments"));
    }
    let raw_id = required_text(root, "ID", "voided ID")?;
    let xml_id = raw_id
        .strip_prefix("RA-")
        .ok_or_else(|| fail("only RA documents are supported by parse::voided"))?
        .to_owned();
    let generation_date = parse_date(required_text(root, "ReferenceDate", "generation date")?)?;
    let communication_date = parse_date(required_text(root, "IssueDate", "communication date")?)?;
    let company = parse_summary_company(
        child(root, "AccountingSupplierParty")
            .ok_or_else(|| fail("voided document is missing AccountingSupplierParty"))?,
    )?;
    Ok(Voided {
        xml_id,
        generation_date,
        communication_date,
        company,
        details: parse_voided_details(root)?,
    })
}

/// Parses a withholding receipt (`20`).
pub fn retention(xml: &str) -> Result<Retention> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "Retention" {
        return Err(fail("XML root is not Retention"));
    }
    Ok(Retention {
        id: required_text(root, "ID", "retention ID")?.to_owned(),
        issue_date: parse_date(required_text(root, "IssueDate", "retention issue date")?)?,
        issue_time: child_text(root, "IssueTime").map(str::to_owned),
        company: parse_agent_party(
            child(root, "AgentParty").ok_or_else(|| fail("retention is missing AgentParty"))?,
        )?,
        provider: parse_receiver_party(
            child(root, "ReceiverParty")
                .ok_or_else(|| fail("retention is missing ReceiverParty"))?,
        )?,
        regime: required_text(root, "SUNATRetentionSystemCode", "retention system code")?
            .to_owned(),
        percent: amount_child(root, "SUNATRetentionPercent", "retention percent")?,
        retained_amount: amount_child(root, "TotalInvoiceAmount", "retained amount")?,
        paid_amount: amount_child(root, "SUNATTotalPaid", "paid amount")?,
        observation: child_text(root, "Note").map(str::to_owned),
        rounding: child(root, "PayableRoundingAmount")
            .map(|node| amount(node, "rounding amount"))
            .transpose()?,
        details: children(root, "SUNATRetentionDocumentReference")
            .into_iter()
            .map(parse_retention_detail)
            .collect::<Result<Vec<_>>>()?,
    })
}

/// Parses a perception receipt (`40`).
pub fn perception(xml: &str) -> Result<Perception> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "Perception" {
        return Err(fail("XML root is not Perception"));
    }
    Ok(Perception {
        id: required_text(root, "ID", "perception ID")?.to_owned(),
        issue_date: parse_date(required_text(root, "IssueDate", "perception issue date")?)?,
        issue_time: child_text(root, "IssueTime").map(str::to_owned),
        company: parse_agent_party(
            child(root, "AgentParty").ok_or_else(|| fail("perception is missing AgentParty"))?,
        )?,
        provider: parse_receiver_party(
            child(root, "ReceiverParty")
                .ok_or_else(|| fail("perception is missing ReceiverParty"))?,
        )?,
        regime: required_text(root, "SUNATPerceptionSystemCode", "perception system code")?
            .to_owned(),
        percent: amount_child(root, "SUNATPerceptionPercent", "perception percent")?,
        perceived_amount: amount_child(root, "TotalInvoiceAmount", "perceived amount")?,
        collected_amount: amount_child(root, "SUNATTotalCashed", "collected amount")?,
        observation: child_text(root, "Note").map(str::to_owned),
        rounding: child(root, "PayableRoundingAmount")
            .map(|node| amount(node, "rounding amount"))
            .transpose()?,
        exceptional_indicator: child_text(root, "ExceptionalIndicator").map(str::to_owned),
        details: children(root, "SUNATPerceptionDocumentReference")
            .into_iter()
            .map(parse_perception_detail)
            .collect::<Result<Vec<_>>>()?,
    })
}

/// Parses a reversion summary (`RR`).
pub fn reversion(xml: &str) -> Result<Reversion> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "VoidedDocuments" {
        return Err(fail("XML root is not VoidedDocuments"));
    }
    let raw_id = required_text(root, "ID", "reversion ID")?;
    let xml_id = raw_id
        .strip_prefix("RR-")
        .ok_or_else(|| fail("reversion ID must start with RR-"))?
        .to_owned();
    let generation_date = parse_date(required_text(root, "ReferenceDate", "generation date")?)?;
    let communication_date = parse_date(required_text(root, "IssueDate", "communication date")?)?;
    let company = parse_summary_company(
        child(root, "AccountingSupplierParty")
            .ok_or_else(|| fail("reversion is missing AccountingSupplierParty"))?,
    )?;
    Ok(Reversion {
        xml_id,
        generation_date,
        communication_date,
        company,
        details: parse_voided_details(root)?,
    })
}

fn parse_voided_details(root: Node) -> Result<Vec<VoidedDetail>> {
    children(root, "VoidedDocumentsLine")
        .into_iter()
        .map(|line| {
            Ok(VoidedDetail {
                document_type: DocumentType::from(
                    required_text(line, "DocumentTypeCode", "voided document type")?.to_owned(),
                ),
                serie: required_text(line, "DocumentSerialID", "voided series")?.to_owned(),
                correlativo: required_text(line, "DocumentNumberID", "voided number")?
                    .parse()
                    .map_err(|_| fail("voided number must be numeric"))?,
                reason: required_text(line, "VoidReasonDescription", "voided reason")?.to_owned(),
            })
        })
        .collect()
}

fn parse_retention_detail(node: Node) -> Result<RetentionDetail> {
    let id = child(node, "ID").ok_or_else(|| fail("retention detail is missing ID"))?;
    let total = child(node, "TotalInvoiceAmount")
        .ok_or_else(|| fail("retention detail is missing TotalInvoiceAmount"))?;
    let information = child(node, "SUNATRetentionInformation");
    Ok(RetentionDetail {
        document_type: id.attribute("schemeID").unwrap_or("01").to_owned(),
        document_id: text(id).unwrap_or_default().to_owned(),
        issue_date: parse_date(required_text(node, "IssueDate", "retained document date")?)?,
        total_amount: amount(total, "retained document total")?,
        currency: total.attribute("currencyID").unwrap_or("PEN").to_owned(),
        payments: children(node, "Payment")
            .into_iter()
            .map(parse_payment)
            .collect::<Result<Vec<_>>>()?,
        retention_date: information
            .and_then(|value| child_text(value, "SUNATRetentionDate"))
            .map(parse_date)
            .transpose()?,
        retained_amount: information
            .and_then(|value| child(value, "SUNATRetentionAmount"))
            .map(|value| amount(value, "detail retained amount"))
            .transpose()?,
        payable_amount: information
            .and_then(|value| child(value, "SUNATNetTotalPaid"))
            .map(|value| amount(value, "detail net paid"))
            .transpose()?,
        exchange_rate: information
            .and_then(|value| child(value, "ExchangeRate"))
            .map(parse_exchange_rate)
            .transpose()?,
    })
}

fn parse_perception_detail(node: Node) -> Result<PerceptionDetail> {
    let id = child(node, "ID").ok_or_else(|| fail("perception detail is missing ID"))?;
    let total = child(node, "TotalInvoiceAmount")
        .ok_or_else(|| fail("perception detail is missing TotalInvoiceAmount"))?;
    let information = child(node, "SUNATPerceptionInformation");
    Ok(PerceptionDetail {
        document_type: id.attribute("schemeID").unwrap_or("01").to_owned(),
        document_id: text(id).unwrap_or_default().to_owned(),
        issue_date: parse_date(required_text(node, "IssueDate", "perceived document date")?)?,
        total_amount: amount(total, "perceived document total")?,
        currency: total.attribute("currencyID").unwrap_or("PEN").to_owned(),
        collections: children(node, "Payment")
            .into_iter()
            .map(parse_payment)
            .collect::<Result<Vec<_>>>()?,
        perception_date: information
            .and_then(|value| child_text(value, "SUNATPerceptionDate"))
            .map(parse_date)
            .transpose()?,
        perceived_amount: information
            .and_then(|value| child(value, "SUNATPerceptionAmount"))
            .map(|value| amount(value, "detail perceived amount"))
            .transpose()?,
        collectible_amount: information
            .and_then(|value| child(value, "SUNATNetTotalCashed"))
            .map(|value| amount(value, "detail net cashed"))
            .transpose()?,
        exchange_rate: information
            .and_then(|value| child(value, "ExchangeRate"))
            .map(parse_exchange_rate)
            .transpose()?,
    })
}

fn parse_payment(node: Node) -> Result<Payment> {
    let paid = child(node, "PaidAmount").ok_or_else(|| fail("payment is missing PaidAmount"))?;
    Ok(Payment {
        number: child_text(node, "ID").and_then(|value| value.parse().ok()),
        currency: paid.attribute("currencyID").unwrap_or("PEN").to_owned(),
        amount: amount(paid, "payment amount")?,
        date: parse_date(required_text(node, "PaidDate", "payment date")?)?,
    })
}

fn parse_exchange_rate(node: Node) -> Result<ExchangeRate> {
    Ok(ExchangeRate {
        source_currency: required_text(node, "SourceCurrencyCode", "source currency")?.to_owned(),
        target_currency: required_text(node, "TargetCurrencyCode", "target currency")?.to_owned(),
        factor: amount_child(node, "CalculationRate", "exchange rate")?,
        date: parse_date(required_text(node, "Date", "exchange rate date")?)?,
    })
}

fn parse_agent_party(node: Node) -> Result<Company> {
    let ruc = child(node, "PartyIdentification")
        .and_then(|value| child_text(value, "ID"))
        .ok_or_else(|| fail("agent party is missing RUC"))?
        .to_owned();
    let legal = child(node, "PartyLegalEntity")
        .ok_or_else(|| fail("agent party is missing PartyLegalEntity"))?;
    Ok(Company {
        ruc,
        name: required_text(legal, "RegistrationName", "agent name")?.to_owned(),
        commercial_name: child(node, "PartyName")
            .and_then(|value| child_text(value, "Name"))
            .map(str::to_owned),
        telephone: None,
        email: None,
        address: child(node, "PostalAddress").map(parse_address),
    })
}

fn parse_receiver_party(node: Node) -> Result<Client> {
    let identification = child(node, "PartyIdentification")
        .and_then(|value| child(value, "ID"))
        .ok_or_else(|| fail("receiver party is missing identification"))?;
    let legal = child(node, "PartyLegalEntity");
    Ok(Client {
        document_type: DocumentIdType::from(
            identification
                .attribute("schemeID")
                .unwrap_or("0")
                .to_owned(),
        ),
        document_number: text(identification).unwrap_or_default().to_owned(),
        name: legal
            .and_then(|value| child_text(value, "RegistrationName"))
            .or_else(|| child(node, "PartyName").and_then(|value| child_text(value, "Name")))
            .unwrap_or_default()
            .to_owned(),
        commercial_name: child(node, "PartyName")
            .and_then(|value| child_text(value, "Name"))
            .map(str::to_owned),
        address: child(node, "PostalAddress").map(parse_address),
    })
}

/// Parses a sender's despatch advice (guía de remisión remitente, `09`).
///
/// Fails when the guide holds data that [`SenderDespatch`] cannot represent yet,
/// such as containers, ports or special authorizations.
pub fn sender_despatch(xml: &str) -> Result<SenderDespatch> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    if root.tag_name().name() != "DespatchAdvice" {
        return Err(fail("XML root is not DespatchAdvice"));
    }
    if required_text(root, "DespatchAdviceTypeCode", "guide type")? != "09" {
        return Err(fail("document is not a sender's guide (09)"));
    }
    if required_text(root, "CustomizationID", "guide version")? != "2.0" {
        return Err(fail("only sender's guides of version 2.0 are supported"));
    }
    let shipment_node = child(root, "Shipment").ok_or_else(|| fail("guide is missing Shipment"))?;
    if let Some(node) = shipment_node.descendants().find(|node| {
        matches!(
            node.tag_name().name(),
            "AgentParty"
                | "ShipmentDocumentReference"
                | "Package"
                | "FirstArrivalPortLocation"
                | "NetWeightMeasure"
                | "Information"
        )
    }) {
        return Err(fail(format!(
            "guides with {} are not supported yet",
            node.tag_name().name()
        )));
    }
    let party = |name| child(root, name).map(parse_despatch_party).transpose();
    let sender = party("DespatchSupplierParty")?.ok_or_else(|| fail("guide is missing sender"))?;
    Ok(SenderDespatch {
        id: required_text(root, "ID", "guide ID")?.to_owned(),
        issue_date: parse_date(required_text(root, "IssueDate", "issue date")?)?,
        issue_time: required_text(root, "IssueTime", "issue time")?.to_owned(),
        company: Company {
            ruc: sender.document_number,
            name: sender.name,
            commercial_name: None,
            telephone: None,
            email: None,
            address: None,
        },
        recipient: party("DeliveryCustomerParty")?
            .ok_or_else(|| fail("guide is missing recipient"))?,
        supplier: party("SellerSupplierParty")?,
        buyer: party("BuyerCustomerParty")?,
        observation: child_text(root, "Note").map(str::to_owned),
        related_documents: children(root, "AdditionalDocumentReference")
            .into_iter()
            .map(|node| {
                Ok(RelatedDocument {
                    document_type: required_text(
                        node,
                        "DocumentTypeCode",
                        "related document type",
                    )?
                    .to_owned(),
                    id: required_text(node, "ID", "related document ID")?.to_owned(),
                    issuer_ruc: child(node, "IssuerParty")
                        .and_then(|value| child(value, "PartyIdentification"))
                        .and_then(|value| child_text(value, "ID"))
                        .map(str::to_owned),
                })
            })
            .collect::<Result<Vec<_>>>()?,
        shipment: parse_shipment(shipment_node)?,
        items: children(root, "DespatchLine")
            .into_iter()
            .map(parse_despatch_item)
            .collect::<Result<Vec<_>>>()?,
    })
}

fn parse_despatch_party(node: Node) -> Result<Client> {
    child(node, "Party")
        .ok_or_else(|| fail("guide party is missing Party"))
        .and_then(parse_receiver_party)
}

fn parse_shipment(node: Node) -> Result<Shipment> {
    let reason = required_text(node, "HandlingCode", "transfer reason")?;
    let weight =
        child(node, "GrossWeightMeasure").ok_or_else(|| fail("guide is missing gross weight"))?;
    let unit = weight.attribute("unitCode").unwrap_or_default();
    let delivery = child(node, "Delivery").ok_or_else(|| fail("guide is missing Delivery"))?;
    let origin = child(delivery, "Despatch")
        .and_then(|value| child(value, "DespatchAddress"))
        .ok_or_else(|| fail("guide is missing its origin"))?;
    let indicators = children(node, "SpecialInstructions")
        .into_iter()
        .filter_map(text)
        .collect::<Vec<_>>();
    let mut shipment = Shipment::new(
        TransferReason::from_code(reason)
            .ok_or_else(|| fail(format!("unknown transfer reason {reason}")))?,
        amount(weight, "gross weight")?,
        WeightUnit::from_code(unit).ok_or_else(|| fail(format!("unknown weight unit {unit}")))?,
        parse_transport(node, indicators.contains(&LIGHT_VEHICLE))?,
        parse_despatch_point(origin)?,
    );
    shipment.reason_description = child_text(node, "HandlingInstructions").map(str::to_owned);
    shipment.packages = child_text(node, "TotalTransportHandlingUnitQuantity")
        .map(|value| {
            value
                .parse()
                .map_err(|_| fail("number of packages must be a whole number"))
        })
        .transpose()?;
    shipment.destination = child(delivery, "DeliveryAddress")
        .map(parse_despatch_point)
        .transpose()?;
    shipment.scheduled_transshipment = indicators.contains(&TRANSSHIPMENT);
    shipment.returns_empty_containers = indicators.contains(&EMPTY_CONTAINERS_RETURN);
    shipment.returns_empty_vehicle = indicators.contains(&EMPTY_VEHICLE_RETURN);
    Ok(shipment)
}

fn parse_transport(shipment: Node, light: bool) -> Result<Transport> {
    let stage =
        child(shipment, "ShipmentStage").ok_or_else(|| fail("guide is missing ShipmentStage"))?;
    let start_date = child(stage, "TransitPeriod")
        .and_then(|value| child_text(value, "StartDate"))
        .map(parse_date)
        .transpose()?;
    let equipment = children(shipment, "TransportHandlingUnit")
        .into_iter()
        .find_map(|value| child(value, "TransportEquipment"));
    let plate = equipment
        .and_then(|value| child_text(value, "ID"))
        .map(str::to_owned);
    let start = || start_date.ok_or_else(|| fail("guide is missing the transfer start date"));
    let handover = || {
        child(stage, "LoadingTransportEvent")
            .and_then(|value| child_text(value, "OccurrenceDate"))
            .ok_or_else(|| fail("guide is missing the handover date"))
            .and_then(parse_date)
    };
    let carrier = child(stage, "CarrierParty")
        .map(|node| {
            let party = parse_receiver_party(node)?;
            let mut carrier = Carrier::new(party.document_number, party.name);
            carrier.mtc_registration = child(node, "PartyLegalEntity")
                .and_then(|value| child_text(value, "CompanyID"))
                .map(str::to_owned);
            Ok::<_, GreenterError>(carrier)
        })
        .transpose()?;
    let trip = || -> Result<Option<Trip>> {
        let Some(equipment) = equipment else {
            return Ok(None);
        };
        let (mut primary, mut secondary) = (None, vec![]);
        for node in children(stage, "DriverPerson") {
            let driver = parse_driver(node)?;
            if primary.is_none() && child_text(node, "JobTitle") == Some("Principal") {
                primary = Some(driver);
            } else {
                secondary.push(driver);
            }
        }
        let mut trip = Trip::new(
            start()?,
            parse_vehicle(equipment)?,
            primary.ok_or_else(|| fail("guide is missing the main driver"))?,
        );
        trip.secondary_drivers = secondary;
        trip.secondary_vehicles = children(equipment, "AttachedTransportEquipment")
            .into_iter()
            .map(parse_vehicle)
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(trip))
    };
    match (
        required_text(stage, "TransportModeCode", "transport mode")?,
        light,
    ) {
        ("01", true) => Ok(Transport::PublicLight {
            handover_date: handover()?,
            carrier,
            plate,
        }),
        ("01", false) => Ok(Transport::Public {
            handover_date: handover()?,
            carrier: carrier.ok_or_else(|| fail("guide is missing the carrier"))?,
            trip: trip()?,
        }),
        ("02", true) => Ok(Transport::PrivateLight {
            start_date: start()?,
            plate,
        }),
        ("02", false) => trip()?
            .map(Transport::Private)
            .ok_or_else(|| fail("guide is missing the vehicle")),
        (other, _) => Err(fail(format!("unknown transport mode {other}"))),
    }
}

fn parse_vehicle(node: Node) -> Result<Vehicle> {
    let mut vehicle = Vehicle::new(required_text(node, "ID", "vehicle plate")?);
    vehicle.circulation_card = child(node, "ApplicableTransportMeans")
        .and_then(|value| child_text(value, "RegistrationNationalityID"))
        .map(str::to_owned);
    Ok(vehicle)
}

fn parse_driver(node: Node) -> Result<Driver> {
    let id = child(node, "ID").ok_or_else(|| fail("driver is missing identification"))?;
    Ok(Driver {
        document_type: DocumentIdType::from(id.attribute("schemeID").unwrap_or("0").to_owned()),
        document_number: text(id).unwrap_or_default().to_owned(),
        first_name: required_text(node, "FirstName", "driver first name")?.to_owned(),
        last_name: required_text(node, "FamilyName", "driver last name")?.to_owned(),
        license: child(node, "IdentityDocumentReference")
            .and_then(|value| child_text(value, "ID"))
            .ok_or_else(|| fail("driver is missing license"))?
            .to_owned(),
    })
}

fn parse_despatch_point(node: Node) -> Result<DespatchPoint> {
    let mut point = DespatchPoint::new(
        required_text(node, "ID", "ubigeo")?,
        address_line(node).unwrap_or_default(),
    );
    point.establishment = child(node, "AddressTypeCode")
        .map(|value| {
            Ok::<_, GreenterError>(Establishment {
                ruc: value
                    .attribute("listID")
                    .ok_or_else(|| fail("establishment is missing its RUC"))?
                    .to_owned(),
                code: text(value).unwrap_or_default().to_owned(),
            })
        })
        .transpose()?;
    point.coordinates = child(node, "LocationCoordinate")
        .map(|value| {
            Ok::<_, GreenterError>((
                amount_child(value, "LatitudeDegreesMeasure", "latitude")?,
                amount_child(value, "LongitudeDegreesMeasure", "longitude")?,
            ))
        })
        .transpose()?;
    Ok(point)
}

fn parse_despatch_item(line: Node) -> Result<DespatchItem> {
    let node = child(line, "Item").ok_or_else(|| fail("guide line is missing Item"))?;
    let quantity =
        child(line, "DeliveredQuantity").ok_or_else(|| fail("guide line is missing quantity"))?;
    let mut item = DespatchItem::new(
        required_text(node, "Description", "item description")?,
        amount(quantity, "item quantity")?,
        quantity.attribute("unitCode").unwrap_or_default(),
    );
    let identification = |name| {
        child(node, name)
            .and_then(|value| child_text(value, "ID"))
            .map(str::to_owned)
    };
    item.code = identification("SellersItemIdentification");
    item.gtin = identification("StandardItemIdentification");
    item.sunat_code = child(node, "CommodityClassification")
        .and_then(|value| child_text(value, "ItemClassificationCode"))
        .map(str::to_owned);
    for property in children(node, "AdditionalItemProperty") {
        let value = child_text(property, "Value");
        match child_text(property, "NameCode") {
            Some("7020") => item.tariff_code = value.map(str::to_owned),
            Some("7022") => item.normalized = value == Some("1"),
            code => {
                return Err(fail(format!(
                    "item property {} is not supported yet",
                    code.unwrap_or_default()
                )))
            }
        }
    }
    Ok(item)
}

/// Detects the XML root and parses the corresponding document.
pub fn document(xml: &str) -> Result<ParsedDocument> {
    let document = Document::parse(xml).map_err(|error| GreenterError::Xml(error.to_string()))?;
    let root = document.root_element();
    match root.tag_name().name() {
        "Invoice" => {
            if required_text(root, "InvoiceTypeCode", "invoice type")? == "03" {
                receipt(xml).map(ParsedDocument::Receipt)
            } else {
                invoice(xml).map(ParsedDocument::Invoice)
            }
        }
        "CreditNote" | "DebitNote" => note(xml).map(ParsedDocument::Note),
        "SummaryDocuments" => summary(xml).map(ParsedDocument::Summary),
        "Retention" => retention(xml).map(ParsedDocument::Retention),
        "Perception" => perception(xml).map(ParsedDocument::Perception),
        "VoidedDocuments" => {
            if required_text(root, "ID", "document ID")?.starts_with("RR-") {
                reversion(xml).map(ParsedDocument::Reversion)
            } else {
                voided(xml).map(ParsedDocument::Voided)
            }
        }
        "DespatchAdvice" => Err(fail(
            "despatch advice parsing requires the GRE model (phase 5)",
        )),
        other => Err(fail(format!("unsupported document root {other}"))),
    }
}

struct HeaderData {
    id: String,
    issue_date: Date,
    issue_time: Option<String>,
    due_date: Option<Date>,
    currency: Currency,
    company: Company,
    client: Client,
    operation_type: OperationType,
    legends: Vec<Legend>,
    observation: Option<String>,
    charges: Vec<AllowanceCharge>,
    discounts: Vec<AllowanceCharge>,
    installments: Vec<PaymentInstallment>,
    prepaid_payments: Vec<PrepaidPayment>,
    references: Vec<DocumentReference>,
    order_reference: Option<String>,
    despatches: Vec<DespatchReference>,
    payment_means: Option<PaymentMeans>,
    detraccion: Option<Detraccion>,
    perception: Option<InvoicePerception>,
    retention: Option<InvoiceRetention>,
    delivery_address: Option<Address>,
    incoterm: Option<String>,
    sales_agent: Option<Agent>,
    contract: Option<CollaborationContract>,
    participants: Vec<Client>,
    destination_address: Option<Address>,
}

fn parse_header(root: Node) -> Result<HeaderData> {
    let supplier_node =
        child(root, "AccountingSupplierParty").ok_or_else(|| fail("missing supplier party"))?;
    let company = parse_company(supplier_node)?;
    let customer_node =
        child(root, "AccountingCustomerParty").ok_or_else(|| fail("missing customer party"))?;
    let client = parse_client(customer_node)?;
    let customer_party = child(customer_node, "Party");
    let participants = customer_party
        .and_then(|node| child(node, "PartyLegalEntity"))
        .map(|node| children(node, "ShareholderParty"))
        .unwrap_or_default()
        .into_iter()
        .map(parse_client)
        .collect::<Result<Vec<_>>>()?;
    let destination_address = customer_party
        .and_then(|node| child(node, "PhysicalLocation"))
        .and_then(|node| child(node, "Address"))
        .map(parse_delivery_address);
    let contract = child(root, "ContractDocumentReference")
        .map(parse_contract)
        .transpose()?;
    let id = required_text(root, "ID", "document ID")?.to_owned();
    let issue_date = parse_date(required_text(root, "IssueDate", "issue date")?)?;
    let issue_time = child_text(root, "IssueTime").map(str::to_owned);
    let due_date = child_text(root, "DueDate").map(parse_date).transpose()?;
    let currency =
        Currency::from(required_text(root, "DocumentCurrencyCode", "currency")?.to_owned());
    let operation_type = child(root, "InvoiceTypeCode")
        .and_then(|node| node.attribute("listID"))
        .map(|code| OperationType::from(code.to_owned()))
        .unwrap_or(OperationType::DomesticSale);

    let mut legends = Vec::new();
    let mut observation = None;
    for note in children(root, "Note") {
        let value = text(note).unwrap_or_default().to_owned();
        if let Some(code) = note.attribute("languageLocaleID") {
            legends.push(Legend {
                code: code.to_owned(),
                value,
            });
        } else if observation.is_none() {
            observation = Some(value);
        }
    }

    let mut references = Vec::new();
    let mut prepaid_references: Vec<(u32, DocumentReference)> = Vec::new();
    for reference in children(root, "AdditionalDocumentReference") {
        let id = required_text(reference, "ID", "document reference ID")?.to_owned();
        let document_type =
            required_text(reference, "DocumentTypeCode", "document reference type")?.to_owned();
        if let Some(index) = child_text(reference, "DocumentStatusCode") {
            let index = index
                .parse()
                .map_err(|_| fail("prepaid reference index must be numeric"))?;
            prepaid_references.push((index, DocumentReference { id, document_type }));
        } else {
            references.push(DocumentReference { id, document_type });
        }
    }

    let mut prepaid_payments = Vec::new();
    for payment in children(root, "PrepaidPayment") {
        let amount = amount_child(payment, "PaidAmount", "prepaid amount")?;
        let reference = child_text(payment, "ID")
            .and_then(|index| index.parse::<u32>().ok())
            .and_then(|index| {
                prepaid_references
                    .iter()
                    .find(|(value, _)| *value == index)
                    .map(|(_, reference)| reference)
            });
        prepaid_payments.push(PrepaidPayment {
            document_id: reference.map(|value| value.id.clone()).unwrap_or_default(),
            document_type: reference
                .map(|value| value.document_type.clone())
                .unwrap_or_default(),
            amount,
        });
    }

    let mut installments = Vec::new();
    let mut detraccion_term = None;
    let mut perception_term = None;
    let mut retention_term = None;
    for term in children(root, "PaymentTerms") {
        match child_text(term, "ID") {
            Some("FormaPago") => {
                if child_text(term, "PaymentMeansID")
                    .map(|value| value.starts_with("Cuota"))
                    .unwrap_or(false)
                {
                    let amount_node = child(term, "Amount")
                        .ok_or_else(|| fail("installment is missing Amount"))?;
                    installments.push(PaymentInstallment {
                        amount: amount(amount_node, "installment amount")?,
                        due_date: child_text(term, "PaymentDueDate")
                            .map(parse_date)
                            .transpose()?,
                        currency: amount_node
                            .attribute("currencyID")
                            .map(|code| Currency::from(code.to_owned())),
                    });
                }
            }
            Some("Detraccion") => detraccion_term = Some(term),
            Some("Percepcion") => perception_term = Some(term),
            Some("Retencion") => retention_term = Some(term),
            _ => {}
        }
    }

    let detraccion = match detraccion_term {
        Some(term) => {
            let means = children(root, "PaymentMeans")
                .into_iter()
                .find(|node| child_text(*node, "ID") == Some("Detraccion"));
            Some(Detraccion {
                payment_code: means
                    .and_then(|node| child_text(node, "PaymentMeansCode"))
                    .unwrap_or_default()
                    .to_owned(),
                bank_account: means
                    .and_then(|node| child(node, "PayeeFinancialAccount"))
                    .and_then(|node| child_text(node, "ID"))
                    .unwrap_or_default()
                    .to_owned(),
                good_service_code: child_text(term, "PaymentMeansID")
                    .unwrap_or_default()
                    .to_owned(),
                percent: amount_child(term, "PaymentPercent", "detraction percent")?,
                amount: amount_child(term, "Amount", "detraction amount")?,
            })
        }
        None => None,
    };

    let mut consumed = Vec::new();
    let perception = match perception_term {
        Some(term) => match next_allowance_charge(term) {
            Some(charge) => {
                consumed.push(charge);
                Some(InvoicePerception {
                    regime_code: child_text(charge, "AllowanceChargeReasonCode")
                        .unwrap_or_default()
                        .to_owned(),
                    percent: amount_child(charge, "MultiplierFactorNumeric", "perception percent")?,
                    base_amount: amount_child(charge, "BaseAmount", "perception base")?,
                    amount: amount_child(charge, "Amount", "perception amount")?,
                    total_amount: amount_child(term, "Amount", "perception total")?,
                })
            }
            None => None,
        },
        None => None,
    };
    let retention = match retention_term {
        Some(term) => match next_allowance_charge(term) {
            Some(charge) => {
                consumed.push(charge);
                Some(InvoiceRetention {
                    regime_code: child_text(charge, "AllowanceChargeReasonCode")
                        .unwrap_or_default()
                        .to_owned(),
                    percent: amount_child(charge, "MultiplierFactorNumeric", "retention percent")?,
                    base_amount: amount_child(charge, "BaseAmount", "retention base")?,
                    amount: amount_child(charge, "Amount", "retention amount")?,
                })
            }
            None => None,
        },
        None => None,
    };

    let mut charges = Vec::new();
    let mut discounts = Vec::new();
    for adjustment in children(root, "AllowanceCharge") {
        if consumed.contains(&adjustment) {
            continue;
        }
        let is_charge = child_text(adjustment, "ChargeIndicator") == Some("true");
        let value = AllowanceCharge {
            reason_code: child_text(adjustment, "AllowanceChargeReasonCode")
                .map(|code| AllowanceChargeReason::from(code.to_owned()))
                .unwrap_or_else(|| AllowanceChargeReason::Custom(String::new())),
            amount: amount_child(adjustment, "Amount", "allowance amount")?,
            base_amount: amount_child(adjustment, "BaseAmount", "allowance base")?,
            factor: child_text(adjustment, "MultiplierFactorNumeric")
                .map(parse_decimal)
                .transpose()?,
        };
        if is_charge {
            charges.push(value);
        } else {
            discounts.push(value);
        }
    }

    let payment_means = children(root, "PaymentMeans")
        .into_iter()
        .find(|node| child_text(*node, "ID") != Some("Detraccion"))
        .and_then(|node| {
            let code = child_text(node, "PaymentMeansCode")?;
            Some(PaymentMeans {
                code: PaymentMethod::from(code.to_owned()),
                authorization: child_text(node, "PaymentID").map(str::to_owned),
            })
        });

    let delivery_address = child(root, "Delivery")
        .and_then(|node| child(node, "DeliveryLocation"))
        .and_then(|node| child(node, "Address"))
        .map(parse_delivery_address);
    let incoterm = child(root, "DeliveryTerms")
        .and_then(|node| child_text(node, "ID"))
        .map(str::to_owned);
    let order_reference = child(root, "OrderReference")
        .and_then(|node| child_text(node, "ID"))
        .map(str::to_owned);
    let despatches = children(root, "DespatchDocumentReference")
        .into_iter()
        .map(|node| {
            Ok(DespatchReference {
                id: required_text(node, "ID", "despatch ID")?.to_owned(),
                document_type: required_text(node, "DocumentTypeCode", "despatch type")?.to_owned(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let supplier_party = child(supplier_node, "Party");
    let sales_agent = supplier_party
        .and_then(|node| child(node, "AgentParty"))
        .and_then(|node| child(node, "PartyIdentification"))
        .and_then(|node| child(node, "ID"))
        .map(|node| Agent {
            document_type: DocumentIdType::from(
                node.attribute("schemeID").unwrap_or("0").to_owned(),
            ),
            document_number: text(node).unwrap_or_default().to_owned(),
        });

    Ok(HeaderData {
        id,
        issue_date,
        issue_time,
        due_date,
        currency,
        company,
        client,
        operation_type,
        legends,
        observation,
        charges,
        discounts,
        installments,
        prepaid_payments,
        references,
        order_reference,
        despatches,
        payment_means,
        detraccion,
        perception,
        retention,
        delivery_address,
        incoterm,
        sales_agent,
        contract,
        participants,
        destination_address,
    })
}

fn parse_contract(node: Node) -> Result<CollaborationContract> {
    let kind = required_text(node, "DocumentTypeCode", "contract type")?;
    let shareholder = child(node, "IssuerParty")
        .and_then(|value| child(value, "PartyLegalEntity"))
        .and_then(|value| child(value, "ShareholderParty"))
        .ok_or_else(|| fail("contract is missing its participation percent"))?;
    Ok(CollaborationContract {
        kind: ContractKind::from_code(kind)
            .ok_or_else(|| fail(format!("unknown contract type {kind}")))?,
        number: required_text(node, "ID", "contract number")?.to_owned(),
        description: required_text(node, "DocumentDescription", "contract description")?.to_owned(),
        participation_percent: amount_child(
            shareholder,
            "PartecipationPercent",
            "contract participation percent",
        )?,
    })
}

fn parse_company(node: Node) -> Result<Company> {
    let party = child(node, "Party").ok_or_else(|| fail("supplier is missing Party"))?;
    let ruc = child(party, "PartyIdentification")
        .and_then(|value| child_text(value, "ID"))
        .ok_or_else(|| fail("supplier is missing RUC"))?
        .to_owned();
    let legal = child(party, "PartyLegalEntity")
        .ok_or_else(|| fail("supplier is missing PartyLegalEntity"))?;
    let name = required_text(legal, "RegistrationName", "supplier name")?.to_owned();
    let commercial_name = child(party, "PartyName")
        .and_then(|value| child_text(value, "Name"))
        .map(str::to_owned);
    let address = child(party, "PostalAddress").map(parse_address);
    let contact = child(party, "Contact");
    Ok(Company {
        ruc,
        name,
        commercial_name,
        telephone: contact
            .and_then(|value| child_text(value, "Telephone"))
            .map(str::to_owned),
        email: contact
            .and_then(|value| child_text(value, "ElectronicMail"))
            .map(str::to_owned),
        address,
    })
}

fn parse_summary_company(node: Node) -> Result<Company> {
    let ruc = required_text(node, "CustomerAssignedAccountID", "supplier RUC")?.to_owned();
    let name = child(node, "Party")
        .and_then(|party| child(party, "PartyLegalEntity"))
        .and_then(|legal| child_text(legal, "RegistrationName"))
        .unwrap_or_default()
        .to_owned();
    Ok(Company {
        ruc,
        name,
        commercial_name: None,
        telephone: None,
        email: None,
        address: None,
    })
}

fn parse_client(node: Node) -> Result<Client> {
    let party = child(node, "Party").ok_or_else(|| fail("customer is missing Party"))?;
    let identification = child(party, "PartyIdentification")
        .and_then(|value| child(value, "ID"))
        .ok_or_else(|| fail("customer is missing identification"))?;
    let name = child(party, "PartyName")
        .and_then(|value| child_text(value, "Name"))
        .or_else(|| {
            child(party, "PartyLegalEntity").and_then(|value| child_text(value, "RegistrationName"))
        })
        .unwrap_or_default()
        .to_owned();
    Ok(Client {
        document_type: DocumentIdType::from(
            identification
                .attribute("schemeID")
                .unwrap_or("0")
                .to_owned(),
        ),
        document_number: text(identification).unwrap_or_default().to_owned(),
        name,
        commercial_name: None,
        address: child(party, "PostalAddress").map(parse_address),
    })
}

fn parse_address(node: Node) -> Address {
    Address {
        ubigeo: child_text(node, "ID").map(str::to_owned),
        street: child_text(node, "StreetName")
            .unwrap_or_default()
            .to_owned(),
        urbanization: child_text(node, "CitySubdivisionName").map(str::to_owned),
        city: child_text(node, "CityName").map(str::to_owned),
        country_subdivision: child_text(node, "CountrySubentity").map(str::to_owned),
        district: child_text(node, "District").map(str::to_owned),
        country: child(node, "Country")
            .and_then(|value| child_text(value, "IdentificationCode"))
            .unwrap_or("PE")
            .to_owned(),
    }
}

fn address_line(node: Node) -> Option<String> {
    child(node, "AddressLine")
        .and_then(|value| child_text(value, "Line"))
        .map(str::to_owned)
}

fn parse_delivery_address(node: Node) -> Address {
    Address {
        street: address_line(node).unwrap_or_default(),
        ..parse_address(node)
    }
}

fn parse_attribute(node: Node) -> Result<ProductAttribute> {
    let quantity = child(node, "ValueQuantity");
    let period = child(node, "UsabilityPeriod");
    let period_text = |name| period.and_then(|value| child_text(value, name));
    Ok(ProductAttribute {
        name: required_text(node, "Name", "attribute name")?.to_owned(),
        code: required_text(node, "NameCode", "attribute code")?.to_owned(),
        value: child_text(node, "Value").map(str::to_owned),
        quantity: quantity
            .map(|value| amount(value, "attribute quantity"))
            .transpose()?,
        quantity_unit: quantity
            .and_then(|value| value.attribute("unitCode"))
            .map(str::to_owned),
        start_date: period_text("StartDate").map(parse_date).transpose()?,
        start_time: period_text("StartTime").map(str::to_owned),
        end_date: period_text("EndDate").map(parse_date).transpose()?,
        duration_days: period_text("DurationMeasure")
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| fail("attribute duration must be a whole number of days"))
            })
            .transpose()?,
    })
}

fn optional_amount(node: Option<Node>, name: &str) -> Result<Option<Decimal>> {
    node.and_then(|value| child(value, name))
        .map(|value| amount(value, name))
        .transpose()
}

fn parse_transport_point(node: Node) -> Result<TransportPoint> {
    Ok(TransportPoint {
        ubigeo: required_text(node, "ID", "transport ubigeo")?.to_owned(),
        address: address_line(node),
    })
}

fn parse_cargo_transport(node: Node) -> Result<CargoTransport> {
    let despatch = child(node, "Despatch");
    let value = |id: &str| {
        let terms = children(node, "DeliveryTerms")
            .into_iter()
            .find(|terms| child_text(*terms, "ID") == Some(id));
        optional_amount(terms, "Amount")
    };
    Ok(CargoTransport {
        origin: despatch
            .and_then(|value| child(value, "DespatchAddress"))
            .map(parse_transport_point)
            .transpose()?,
        destination: child(node, "DeliveryLocation")
            .and_then(|value| child(value, "Address"))
            .map(parse_transport_point)
            .transpose()?,
        trip_detail: despatch
            .and_then(|value| child_text(value, "Instructions"))
            .map(str::to_owned),
        reference_value: value("01")?,
        effective_load_value: value("02")?,
        nominal_load_value: value("03")?,
        legs: child(node, "Shipment")
            .map(|value| children(value, "Consignment"))
            .unwrap_or_default()
            .into_iter()
            .map(parse_transport_leg)
            .collect::<Result<Vec<_>>>()?,
    })
}

fn parse_transport_leg(node: Node) -> Result<TransportLeg> {
    let event_ubigeo = |name| {
        child(node, name)
            .and_then(|value| child(value, "Location"))
            .and_then(|value| child_text(value, "ID"))
            .map(str::to_owned)
    };
    Ok(TransportLeg {
        id: required_text(node, "ID", "transport leg ID")?.to_owned(),
        origin_ubigeo: event_ubigeo("PlannedPickupTransportEvent"),
        destination_ubigeo: event_ubigeo("PlannedDeliveryTransportEvent"),
        description: child_text(node, "CarrierServiceInstructions").map(str::to_owned),
        effective_load_value: optional_amount(child(node, "DeliveryTerms"), "Amount")?,
        nominal_load_value: optional_amount(Some(node), "DeclaredForCarriageValueAmount")?,
        vehicles: children(node, "TransportHandlingUnit")
            .into_iter()
            .map(parse_transport_vehicle)
            .collect::<Result<Vec<_>>>()?,
    })
}

fn parse_transport_vehicle(node: Node) -> Result<TransportVehicle> {
    let equipment = child(node, "TransportEquipment");
    let load = |id: &str| {
        let dimension = children(node, "MeasurementDimension")
            .into_iter()
            .find(|value| child_text(*value, "AttributeID") == Some(id));
        optional_amount(dimension, "Measure")
    };
    Ok(TransportVehicle {
        configuration: equipment
            .and_then(|value| child_text(value, "SizeTypeCode"))
            .map(str::to_owned),
        payload: load("01")?,
        effective_load: load("02")?,
        reference_value_per_ton: optional_amount(
            equipment
                .and_then(|value| child(value, "Delivery"))
                .and_then(|value| child(value, "DeliveryTerms")),
            "Amount",
        )?,
        empty_return: equipment
            .and_then(|value| child_text(value, "ReturnabilityIndicator"))
            .map(|value| value == "true"),
    })
}

fn parse_item(line: Node, quantity_tag: &str) -> Result<Item> {
    let quantity_node =
        child(line, quantity_tag).ok_or_else(|| fail(format!("line is missing {quantity_tag}")))?;
    let quantity = parse_decimal(text(quantity_node).unwrap_or_default())?;
    let unit_code = quantity_node
        .attribute("unitCode")
        .unwrap_or("NIU")
        .to_owned();
    let tax_total = child(line, "TaxTotal").ok_or_else(|| fail("line is missing TaxTotal"))?;
    let subtotals = children(tax_total, "TaxSubtotal");
    let igv = subtotals
        .iter()
        .find(|value| {
            tax_scheme_id(**value)
                .map(|code| matches!(code, "1000" | "1016" | "9995" | "9996" | "9997" | "9998"))
                .unwrap_or(false)
        })
        .or_else(|| {
            subtotals.iter().find(|value| {
                child(**value, "TaxCategory")
                    .and_then(|category| child_text(category, "TaxExemptionReasonCode"))
                    .is_some()
            })
        })
        .ok_or_else(|| fail("line is missing its IGV subtotal"))?;
    let category = child(*igv, "TaxCategory")
        .ok_or_else(|| fail("line tax subtotal is missing TaxCategory"))?;
    let affectation_code = required_text(category, "TaxExemptionReasonCode", "tax affectation")?;
    let tax_affectation = TaxAffectation::from_code(affectation_code)
        .ok_or_else(|| fail(format!("unknown tax affectation code {affectation_code}")))?;
    let tax_percent = child_text(category, "Percent")
        .map(parse_decimal)
        .transpose()?
        .unwrap_or(Decimal::ZERO);
    let free = crate::ubl::is_free(tax_affectation);
    let price = if free {
        child(line, "PricingReference")
            .and_then(|value| child(value, "AlternativeConditionPrice"))
            .and_then(|value| child_text(value, "PriceAmount"))
    } else {
        child(line, "Price").and_then(|value| child_text(value, "PriceAmount"))
    };
    let unit_price = parse_decimal(price.unwrap_or_default())?;
    let item_node = child(line, "Item").ok_or_else(|| fail("line is missing Item"))?;
    let attributes = children(item_node, "AdditionalItemProperty")
        .into_iter()
        .map(parse_attribute)
        .collect::<Result<Vec<_>>>()?;
    let mut charges = Vec::new();
    let mut discounts = Vec::new();
    for adjustment in children(line, "AllowanceCharge") {
        let is_charge = child_text(adjustment, "ChargeIndicator") == Some("true");
        let value = AllowanceCharge {
            reason_code: child_text(adjustment, "AllowanceChargeReasonCode")
                .map(|code| AllowanceChargeReason::from(code.to_owned()))
                .unwrap_or_else(|| AllowanceChargeReason::Custom(String::new())),
            amount: amount_child(adjustment, "Amount", "line allowance amount")?,
            base_amount: amount_child(adjustment, "BaseAmount", "line allowance base")?,
            factor: child_text(adjustment, "MultiplierFactorNumeric")
                .map(parse_decimal)
                .transpose()?,
        };
        if is_charge {
            charges.push(value);
        } else {
            discounts.push(value);
        }
    }
    Ok(Item {
        description: required_text(item_node, "Description", "item description")?.to_owned(),
        quantity,
        unit_code,
        unit_price,
        tax_percent,
        tax_affectation,
        product_code: child(item_node, "SellersItemIdentification")
            .and_then(|value| child_text(value, "ID"))
            .map(str::to_owned),
        gtin: child(item_node, "StandardItemIdentification")
            .and_then(|value| child_text(value, "ID"))
            .map(str::to_owned),
        sunat_code: child(item_node, "CommodityClassification")
            .and_then(|value| child_text(value, "ItemClassificationCode"))
            .map(str::to_owned),
        attributes,
        charges,
        discounts,
        isc_amount: tax_amount(&subtotals, "2000")?,
        icbper_amount: tax_amount(&subtotals, "7152")?,
        other_tax_amount: tax_amount(&subtotals, "9999")?,
        cargo_transport: child(line, "Delivery")
            .map(parse_cargo_transport)
            .transpose()?,
    })
}

fn parse_summary_detail(line: Node) -> Result<SummaryDetail> {
    let customer = child(line, "AccountingCustomerParty");
    let mut detail = SummaryDetail {
        document_type: DocumentType::from(
            required_text(line, "DocumentTypeCode", "summary document type")?.to_owned(),
        ),
        id: required_text(line, "ID", "summary document ID")?.to_owned(),
        customer_document_type: customer
            .and_then(|value| child_text(value, "AdditionalAccountID"))
            .map(|code| DocumentIdType::from(code.to_owned())),
        customer_document_number: customer
            .and_then(|value| child_text(value, "CustomerAssignedAccountID"))
            .map(str::to_owned),
        customer_name: customer
            .and_then(|value| child(value, "Party"))
            .and_then(|value| child(value, "PartyLegalEntity"))
            .and_then(|value| child_text(value, "RegistrationName"))
            .map(str::to_owned),
        status: child(line, "Status")
            .and_then(|value| child_text(value, "ConditionCode"))
            .unwrap_or_default()
            .to_owned(),
        total: amount_child(line, "TotalAmount", "summary total")?,
        taxable: Decimal::ZERO,
        igv: Decimal::ZERO,
        igv_percent: Decimal::ZERO,
        exonerated: Decimal::ZERO,
        unaffected: Decimal::ZERO,
        exported: Decimal::ZERO,
        free: SummaryFree::default(),
        isc: Decimal::ZERO,
        icbper: Decimal::ZERO,
        other_taxes: Decimal::ZERO,
        other_charges: Decimal::ZERO,
        reference: None,
    };
    for payment in children(line, "BillingPayment") {
        let amount = amount_child(payment, "PaidAmount", "summary payment")?;
        match child_text(payment, "InstructionID") {
            Some("01") => detail.taxable = amount,
            Some("02") => detail.exonerated = amount,
            Some("03") => detail.unaffected = amount,
            Some("04") => detail.exported = amount,
            Some("05") => detail.free.combined = amount,
            Some("06") => detail.free.taxed = amount,
            Some("07") => detail.free.exonerated = amount,
            Some("08") => detail.free.unaffected = amount,
            Some("09") => detail.free.exported = amount,
            _ => {}
        }
    }
    for tax in children(line, "TaxTotal") {
        for subtotal in children(tax, "TaxSubtotal") {
            let Some(code) = tax_scheme_id(subtotal) else {
                continue;
            };
            let amount = amount_child(subtotal, "TaxAmount", "summary tax amount")?;
            match code {
                "1000" => {
                    detail.igv = amount;
                    detail.igv_percent = child(subtotal, "TaxCategory")
                        .and_then(|value| child_text(value, "Percent"))
                        .map(parse_decimal)
                        .transpose()?
                        .unwrap_or(Decimal::ZERO);
                }
                "2000" => detail.isc = amount,
                "7152" => detail.icbper = amount,
                "9999" => detail.other_taxes = amount,
                "9996" => detail.free.igv = amount,
                _ => {}
            }
        }
    }
    for charge in children(line, "AllowanceCharge") {
        detail.other_charges += amount_child(charge, "Amount", "summary charge")?;
    }
    detail.reference = child(line, "BillingReference")
        .and_then(|value| child(value, "InvoiceDocumentReference"))
        .map(|value| -> Result<DocumentReference> {
            Ok(DocumentReference {
                id: required_text(value, "ID", "summary reference ID")?.to_owned(),
                document_type: required_text(value, "DocumentTypeCode", "summary reference type")?
                    .to_owned(),
            })
        })
        .transpose()?;
    Ok(detail)
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|value| value.is_element() && value.tag_name().name() == name)
}

fn children<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Vec<Node<'a, 'input>> {
    node.children()
        .filter(|value| value.is_element() && value.tag_name().name() == name)
        .collect()
}

fn text<'a, 'input>(node: Node<'a, 'input>) -> Option<&'a str> {
    node.text().map(str::trim).filter(|value| !value.is_empty())
}

fn child_text<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<&'a str> {
    child(node, name).and_then(text)
}

fn required_text<'a, 'input>(node: Node<'a, 'input>, name: &str, label: &str) -> Result<&'a str> {
    child_text(node, name).ok_or_else(|| fail(format!("missing {label} ({name})")))
}

fn amount(node: Node, label: &str) -> Result<Decimal> {
    parse_decimal(text(node).ok_or_else(|| fail(format!("{label} is empty")))?)
}

fn amount_child(node: Node, name: &str, label: &str) -> Result<Decimal> {
    parse_decimal(required_text(node, name, label)?)
}

fn parse_decimal(value: &str) -> Result<Decimal> {
    value
        .trim()
        .parse()
        .map_err(|_| fail(format!("invalid decimal value {value:?}")))
}

fn parse_date(value: &str) -> Result<Date> {
    value
        .parse()
        .map_err(|_| fail(format!("invalid date value {value:?}")))
}

fn tax_scheme_id<'a, 'input>(subtotal: Node<'a, 'input>) -> Option<&'a str> {
    child(subtotal, "TaxCategory")
        .and_then(|value| child(value, "TaxScheme"))
        .and_then(|value| child_text(value, "ID"))
}

fn tax_amount(subtotals: &[Node], code: &str) -> Result<Option<Decimal>> {
    subtotals
        .iter()
        .find(|value| tax_scheme_id(**value) == Some(code))
        .map(|value| amount_child(*value, "TaxAmount", "tax amount"))
        .transpose()
}

fn next_allowance_charge<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    node.next_siblings()
        .find(|value| value.is_element() && value.tag_name().name() == "AllowanceCharge")
}

fn fail(message: impl Into<String>) -> GreenterError {
    GreenterError::Validation(message.into())
}
