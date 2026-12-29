use crate::{
    catalog::AllowanceChargeReason,
    error::Result,
    model::{
        Address, AllowanceCharge, CargoTransport, Client, CollaborationContract, Company,
        DespatchReference, Detraccion, DocumentReference, ExchangeRate, Invoice, InvoicePerception,
        InvoiceRetention, Item, Legend, Note, Payment, PaymentInstallment, PaymentMeans,
        Perception, PerceptionDetail, PrepaidPayment, ProductAttribute, Retention, RetentionDetail,
        Reversion, Summary, SummaryInstruction, TransportLeg, TransportPoint, TransportVehicle,
        Voided,
    },
    TaxAffectation,
};
use quick_xml::{
    escape::escape,
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Reader, Writer,
};
use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;

pub trait Document {
    fn id(&self) -> &str;
    fn filename(&self) -> String;
    fn xml(&self) -> Result<String>;
}

pub(crate) fn e(value: &str) -> String {
    escape(value).into_owned()
}

fn write_fragment(writer: &mut Writer<Vec<u8>>, fragment: &str) -> Result<()> {
    let mut reader = Reader::from_str(fragment);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => return Ok(()),
            Ok(event) => writer.write_event(event.into_owned())?,
            Err(error) => return Err(crate::error::GreenterError::Xml(error.to_string())),
        }
    }
}
const MONEY_SCALE: u32 = 2;

pub(crate) fn rounded(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(MONEY_SCALE, RoundingStrategy::MidpointAwayFromZero)
}

pub(crate) fn money(v: Decimal) -> String {
    format!("{:.2}", rounded(v))
}

fn valid_summary_id(id: &str) -> bool {
    let Some((series, number)) = id.split_once('-') else {
        return false;
    };
    series.len() == 4
        && series.as_bytes()[0].eq_ignore_ascii_case(&b'B')
        && series.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && number.len() <= 8
        && matches!(number.parse::<u64>(), Ok(value) if value > 0)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LineAmounts {
    pub(crate) subtotal: Decimal,
    pub(crate) igv: Decimal,
    pub(crate) other_taxes: Decimal,
}

#[allow(deprecated)]
pub(crate) fn is_free(affectation: TaxAffectation) -> bool {
    matches!(
        affectation,
        TaxAffectation::TaxedPrize
            | TaxAffectation::TaxedDonation
            | TaxAffectation::TaxedWithdrawal
            | TaxAffectation::TaxedAdvertising
            | TaxAffectation::TaxedBonus
            | TaxAffectation::TaxedEmployeeDelivery
            | TaxAffectation::ExoneratedFree
            | TaxAffectation::UnaffectedBonus
            | TaxAffectation::UnaffectedWithdrawal
            | TaxAffectation::UnaffectedMedicalSamples
            | TaxAffectation::UnaffectedCollectiveAgreement
            | TaxAffectation::UnaffectedPrize
            | TaxAffectation::UnaffectedAdvertising
            | TaxAffectation::UnaffectedFree
            | TaxAffectation::Free
    )
}

struct TaxCategory {
    id: &'static str,
    exemption: &'static str,
    scheme_id: &'static str,
    scheme_name: &'static str,
    scheme_type: &'static str,
}

fn tax_category(affectation: TaxAffectation) -> TaxCategory {
    let (id, scheme_id, scheme_name, scheme_type) = match affectation {
        TaxAffectation::TaxedIvap => ("S", "1016", "IVAP", "VAT"),
        TaxAffectation::Exonerated => ("E", "9997", "EXO", "VAT"),
        TaxAffectation::Unaffected => ("O", "9998", "INA", "FRE"),
        TaxAffectation::Export => ("G", "9995", "EXP", "FRE"),
        free if is_free(free) => ("Z", "9996", "GRA", "FRE"),
        _ => ("S", "1000", "IGV", "VAT"),
    };
    TaxCategory {
        id,
        exemption: affectation.code(),
        scheme_id,
        scheme_name,
        scheme_type,
    }
}

pub(crate) fn is_taxed(affectation: TaxAffectation) -> bool {
    matches!(
        affectation,
        TaxAffectation::Taxed
            | TaxAffectation::TaxedPrize
            | TaxAffectation::TaxedDonation
            | TaxAffectation::TaxedWithdrawal
            | TaxAffectation::TaxedAdvertising
            | TaxAffectation::TaxedBonus
            | TaxAffectation::TaxedEmployeeDelivery
            | TaxAffectation::TaxedIvap
    )
}

pub(crate) fn line_amounts(item: &Item) -> LineAmounts {
    let charges: Decimal = item.charges.iter().map(|value| rounded(value.amount)).sum();
    let discounts: Decimal = item
        .discounts
        .iter()
        .map(|value| rounded(value.amount))
        .sum();
    let subtotal = if is_free(item.tax_affectation) {
        Decimal::ZERO
    } else {
        rounded(rounded(item.quantity * item.unit_price) + charges - discounts)
    };
    let igv = if is_taxed(item.tax_affectation) && !is_free(item.tax_affectation) {
        rounded(subtotal * item.tax_percent / Decimal::from(100))
    } else {
        Decimal::ZERO
    };
    let other_taxes = if is_free(item.tax_affectation) {
        Decimal::ZERO
    } else {
        rounded(
            item.isc_amount.unwrap_or(Decimal::ZERO)
                + item.icbper_amount.unwrap_or(Decimal::ZERO)
                + item.other_tax_amount.unwrap_or(Decimal::ZERO),
        )
    };
    LineAmounts {
        subtotal,
        igv,
        other_taxes,
    }
}

fn global_tax_subtotals(items: &[Item], currency: &str, base_factor: Decimal) -> String {
    let mut groups: Vec<(TaxCategory, Decimal, Decimal)> = Vec::new();
    for item in items {
        let key = tax_category(item.tax_affectation);
        let amounts = line_amounts(item);
        let (taxable_amount, tax_amount) = if is_free(item.tax_affectation) {
            let reference = rounded(item.quantity * item.unit_price);
            let tax = if is_taxed(item.tax_affectation) {
                rounded(reference * item.tax_percent / Decimal::from(100))
            } else {
                Decimal::ZERO
            };
            (reference, tax)
        } else {
            (amounts.subtotal, amounts.igv)
        };
        if let Some((_, taxable, tax)) = groups
            .iter_mut()
            .find(|(group, _, _)| group.scheme_id == key.scheme_id)
        {
            *taxable += taxable_amount;
            *tax += tax_amount;
        } else {
            groups.push((key, taxable_amount, tax_amount));
        }
    }
    groups
        .into_iter()
        .map(|(category, taxable, tax)| {
            let (taxable, tax) = if matches!(category.scheme_id, "1000" | "1016")
                && base_factor != Decimal::ONE
            {
                (
                    rounded(taxable * base_factor),
                    rounded(tax * base_factor),
                )
            } else {
                (taxable, tax)
            };
            format!(
                "<cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"{}\">{}</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cbc:ID>{}</cbc:ID><cac:TaxScheme><cbc:ID>{}</cbc:ID><cbc:Name>{}</cbc:Name><cbc:TaxTypeCode>{}</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>",
                e(currency),
                money(taxable),
                e(currency),
                money(tax),
                category.id,
                category.scheme_id,
                category.scheme_name,
                category.scheme_type,
            )
        })
        .collect()
}

fn totals(items: &[Item]) -> (Decimal, Decimal, Decimal) {
    items.iter().map(line_amounts).fold(
        (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO),
        |(subtotal, igv, other), line| {
            (
                subtotal + line.subtotal,
                igv + line.igv,
                other + line.other_taxes,
            )
        },
    )
}

fn other_tax_total(items: &[Item]) -> Decimal {
    items
        .iter()
        .map(|item| line_amounts(item).other_taxes)
        .sum()
}
fn global_other_tax_subtotals(items: &[Item], currency: &str) -> String {
    let isc = items
        .iter()
        .filter(|item| !is_free(item.tax_affectation))
        .filter_map(|item| item.isc_amount)
        .map(rounded)
        .sum::<Decimal>();
    let icbper = items
        .iter()
        .filter(|item| !is_free(item.tax_affectation))
        .filter_map(|item| item.icbper_amount)
        .map(rounded)
        .sum::<Decimal>();
    let other = items
        .iter()
        .filter(|item| !is_free(item.tax_affectation))
        .filter_map(|item| item.other_tax_amount)
        .map(rounded)
        .sum::<Decimal>();
    let subtotal = |amount: Decimal, id: &str, name: &str, code: &str| {
        if amount > Decimal::ZERO {
            format!(
                "<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>{}</cbc:ID><cbc:Name>{}</cbc:Name><cbc:TaxTypeCode>{}</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>",
                e(currency), money(amount), id, name, code
            )
        } else {
            String::new()
        }
    };
    format!(
        "{}{}{}",
        subtotal(isc, "2000", "ISC", "EXC"),
        subtotal(icbper, "7152", "ICBPER", "OTH"),
        subtotal(other, "9999", "OTROS", "OTH")
    )
}
fn adjustment_total(values: &[AllowanceCharge]) -> Decimal {
    values.iter().map(|value| rounded(value.amount)).sum()
}
fn is_base_discount(value: &AllowanceCharge) -> bool {
    matches!(
        &value.reason_code,
        AllowanceChargeReason::GlobalDiscountBase
    )
}
fn is_advance_discount(value: &AllowanceCharge) -> bool {
    matches!(
        &value.reason_code,
        AllowanceChargeReason::GlobalDiscountAdvance
    )
}
fn is_base_charge(value: &AllowanceCharge) -> bool {
    matches!(&value.reason_code, AllowanceChargeReason::BaseCharge)
}
fn base_adjustment_total(
    charges: &[AllowanceCharge],
    discounts: &[AllowanceCharge],
) -> (Decimal, Decimal, Decimal) {
    let discount = discounts
        .iter()
        .filter(|value| is_base_discount(value))
        .map(|value| rounded(value.amount))
        .sum();
    let advance = discounts
        .iter()
        .filter(|value| is_advance_discount(value))
        .map(|value| rounded(value.amount))
        .sum();
    let charge = charges
        .iter()
        .filter(|value| is_base_charge(value))
        .map(|value| rounded(value.amount))
        .sum();
    (discount, charge, advance)
}
fn taxed_base(items: &[Item]) -> Decimal {
    items
        .iter()
        .filter(|item| !is_free(item.tax_affectation))
        .filter(|item| {
            matches!(
                tax_category(item.tax_affectation).scheme_id,
                "1000" | "1016"
            )
        })
        .map(|item| line_amounts(item).subtotal)
        .sum()
}
fn base_factor(items: &[Item], discount: Decimal, charge: Decimal) -> Result<Decimal> {
    if discount.is_zero() && charge.is_zero() {
        return Ok(Decimal::ONE);
    }
    let base = taxed_base(items);
    if base <= Decimal::ZERO {
        return Err(crate::error::GreenterError::Validation(
            "global base adjustments require taxed operations".into(),
        ));
    }
    let adjusted = base - discount + charge;
    if adjusted < Decimal::ZERO {
        return Err(crate::error::GreenterError::Validation(
            "global base discount exceeds the taxed base".into(),
        ));
    }
    Ok(adjusted / base)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SaleTotals {
    pub(crate) factor: Decimal,
    pub(crate) other_taxes: Decimal,
    pub(crate) adjusted_tax: Decimal,
    pub(crate) line_extension: Decimal,
    pub(crate) tax_inclusive: Decimal,
    pub(crate) payable: Decimal,
    pub(crate) charge_total: Decimal,
    pub(crate) discount_total: Decimal,
    pub(crate) prepaid_total: Decimal,
}

pub(crate) fn sale_totals(
    items: &[Item],
    charges: &[AllowanceCharge],
    discounts: &[AllowanceCharge],
    prepaid: &[PrepaidPayment],
) -> Result<SaleTotals> {
    let (subtotal, tax, _) = totals(items);
    let other_taxes = other_tax_total(items);
    let (base_discount, base_charge, advance_discount) = base_adjustment_total(charges, discounts);
    let factor = base_factor(items, base_discount + advance_discount, base_charge)?;
    let gross_factor = base_factor(items, base_discount, base_charge)?;
    let adjusted_tax = if factor == Decimal::ONE {
        tax
    } else {
        rounded(tax * factor)
    };
    let gross_tax = if gross_factor == Decimal::ONE {
        tax
    } else {
        rounded(tax * gross_factor)
    };
    let line_extension = rounded(subtotal - base_discount + base_charge);
    let charge_total = rounded(adjustment_total(charges) - base_charge);
    let discount_total = rounded(adjustment_total(discounts) - base_discount - advance_discount);
    let prepaid_total: Decimal = prepaid.iter().map(|value| rounded(value.amount)).sum();
    let tax_inclusive = rounded(line_extension + gross_tax + other_taxes);
    let payable = rounded(tax_inclusive + charge_total - discount_total - prepaid_total);
    Ok(SaleTotals {
        factor,
        other_taxes,
        adjusted_tax,
        line_extension,
        tax_inclusive,
        payable,
        charge_total,
        discount_total,
        prepaid_total,
    })
}
fn allowance_charges(
    charges: &[AllowanceCharge],
    discounts: &[AllowanceCharge],
    currency: &str,
) -> String {
    charges
        .iter()
        .map(|value| allowance_charge(value, true, currency))
        .chain(
            discounts
                .iter()
                .map(|value| allowance_charge(value, false, currency)),
        )
        .collect()
}
fn allowance_charge(value: &AllowanceCharge, charge: bool, currency: &str) -> String {
    format!(
        "<cac:AllowanceCharge><cbc:ChargeIndicator>{charge}</cbc:ChargeIndicator><cbc:AllowanceChargeReasonCode>{}</cbc:AllowanceChargeReasonCode>{}<cbc:Amount currencyID=\"{}\">{}</cbc:Amount><cbc:BaseAmount currencyID=\"{}\">{}</cbc:BaseAmount></cac:AllowanceCharge>",
        e(value.reason_code.code()),
         value.factor.map(|factor| format!("<cbc:MultiplierFactorNumeric>{factor:.5}</cbc:MultiplierFactorNumeric>")).unwrap_or_default(),
        e(currency), money(value.amount), e(currency), money(value.base_amount)
    )
}
fn item_allowance_charges(item: &Item, currency: &str) -> String {
    item.charges
        .iter()
        .map(|value| allowance_charge(value, true, currency))
        .chain(
            item.discounts
                .iter()
                .map(|value| allowance_charge(value, false, currency)),
        )
        .collect()
}
fn payment_terms(installments: &[PaymentInstallment], currency: &str, total: Decimal) -> String {
    if installments.is_empty() {
        return String::new();
    }
    let mut output = format!(
        "<cac:PaymentTerms><cbc:ID>FormaPago</cbc:ID><cbc:PaymentMeansID>Credito</cbc:PaymentMeansID><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms>",
        e(currency),
        money(total)
    );
    output.push_str(
        &installments
            .iter()
            .enumerate()
            .map(|(index, installment)| format!(
                "<cac:PaymentTerms><cbc:ID>FormaPago</cbc:ID><cbc:PaymentMeansID>Cuota{:03}</cbc:PaymentMeansID><cbc:Amount currencyID=\"{}\">{}</cbc:Amount>{}</cac:PaymentTerms>",
                index + 1,
                e(installment
                    .currency
                    .as_ref()
                    .map(|value| value.code())
                    .unwrap_or(currency)),
                money(installment.amount),
                installment.due_date.map(|date| format!("<cbc:PaymentDueDate>{date}</cbc:PaymentDueDate>")).unwrap_or_default()
            ))
            .collect::<String>(),
    );
    output
}
fn prepaid_references(values: &[PrepaidPayment], issuer_ruc: &str) -> String {
    values.iter().enumerate().map(|(index, value)| format!(
        "<cac:AdditionalDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><cbc:DocumentStatusCode>{}</cbc:DocumentStatusCode><cac:IssuerParty><cac:PartyIdentification><cbc:ID schemeID=\"6\">{}</cbc:ID></cac:PartyIdentification></cac:IssuerParty></cac:AdditionalDocumentReference>",
        e(&value.document_id), e(&value.document_type), index + 1, e(issuer_ruc)
    )).collect()
}
fn prepaid_payments(values: &[PrepaidPayment], currency: &str) -> String {
    values.iter().enumerate().map(|(index, value)| format!(
        "<cac:PrepaidPayment><cbc:ID>{}</cbc:ID><cbc:PaidAmount currencyID=\"{}\">{}</cbc:PaidAmount></cac:PrepaidPayment>",
        index + 1, e(currency), money(value.amount)
    )).collect()
}
fn references(values: &[DocumentReference]) -> String {
    values.iter().map(|value| format!(
        "<cac:AdditionalDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
        e(&value.id), e(&value.document_type)
    )).collect()
}
fn contract_reference(contract: &CollaborationContract) -> String {
    format!(
        "<cac:ContractDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><cbc:DocumentDescription>{}</cbc:DocumentDescription><cac:IssuerParty><cac:PartyLegalEntity><cac:ShareholderParty><cbc:PartecipationPercent>{}</cbc:PartecipationPercent></cac:ShareholderParty></cac:PartyLegalEntity></cac:IssuerParty></cac:ContractDocumentReference>",
        e(&contract.number),
        contract.kind.code(),
        e(&contract.description),
        money(contract.participation_percent)
    )
}
fn advanced_references(
    order: Option<&str>,
    despatches: &[DespatchReference],
    contract: Option<&CollaborationContract>,
) -> String {
    let order = order
        .map(|id| {
            format!(
                "<cac:OrderReference><cbc:ID>{}</cbc:ID></cac:OrderReference>",
                e(id)
            )
        })
        .unwrap_or_default();
    let despatches = despatches.iter().map(|value| format!(
        "<cac:DespatchDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:DespatchDocumentReference>",
        e(&value.id), e(&value.document_type)
    )).collect::<String>();
    let contract = contract.map(contract_reference).unwrap_or_default();
    format!("{order}{despatches}{contract}")
}
fn payment_extras(
    means: Option<&PaymentMeans>,
    detraccion: Option<&Detraccion>,
    perception: Option<&InvoicePerception>,
    retention: Option<&InvoiceRetention>,
    currency: &str,
) -> String {
    let means = means.map(|value| format!(
        "<cac:PaymentMeans><cbc:PaymentMeansCode>{}</cbc:PaymentMeansCode>{}</cac:PaymentMeans>",
        e(value.code.code()),
        value.authorization.as_ref().map(|id| format!("<cbc:PaymentID>{}</cbc:PaymentID>", e(id))).unwrap_or_default()
    )).unwrap_or_default();
    let detraccion = detraccion.map(|value| format!(
        "<cac:PaymentMeans><cbc:ID>Detraccion</cbc:ID><cbc:PaymentMeansCode>{}</cbc:PaymentMeansCode><cac:PayeeFinancialAccount><cbc:ID>{}</cbc:ID></cac:PayeeFinancialAccount></cac:PaymentMeans><cac:PaymentTerms><cbc:ID>Detraccion</cbc:ID><cbc:PaymentMeansID>{}</cbc:PaymentMeansID><cbc:PaymentPercent>{:.2}</cbc:PaymentPercent><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms>",
        e(&value.payment_code), e(&value.bank_account), e(&value.good_service_code), value.percent, "PEN", money(value.amount)
    )).unwrap_or_default();
    let perception = perception.map(|value| format!(
        "<cac:PaymentTerms><cbc:ID>Percepcion</cbc:ID><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms><cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator><cbc:AllowanceChargeReasonCode>{}</cbc:AllowanceChargeReasonCode><cbc:MultiplierFactorNumeric>{:.5}</cbc:MultiplierFactorNumeric><cbc:Amount currencyID=\"{}\">{}</cbc:Amount><cbc:BaseAmount currencyID=\"{}\">{}</cbc:BaseAmount></cac:AllowanceCharge>",
        e(currency), money(value.total_amount), e(&value.regime_code), value.percent, e(currency), money(value.amount), e(currency), money(value.base_amount)
    )).unwrap_or_default();
    let retention = retention.map(|value| format!(
        "<cac:PaymentTerms><cbc:ID>Retencion</cbc:ID><cbc:PaymentPercent>{:.2}</cbc:PaymentPercent><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms><cac:AllowanceCharge><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:AllowanceChargeReasonCode>{}</cbc:AllowanceChargeReasonCode><cbc:MultiplierFactorNumeric>{:.5}</cbc:MultiplierFactorNumeric><cbc:Amount currencyID=\"{}\">{}</cbc:Amount><cbc:BaseAmount currencyID=\"{}\">{}</cbc:BaseAmount></cac:AllowanceCharge>",
        value.percent, e(currency), money(value.amount), e(&value.regime_code), value.percent, e(currency), money(value.amount), e(currency), money(value.base_amount)
    )).unwrap_or_default();
    format!("{means}{detraccion}{perception}{retention}")
}
/// Emits `<{tag}>value</{tag}>`, or nothing when the value is missing or blank.
pub(crate) fn optional_tag(tag: &str, value: Option<&str>) -> String {
    value
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("<{tag}>{}</{tag}>", e(value)))
        .unwrap_or_default()
}
pub(crate) fn address_line(street: Option<&str>) -> String {
    let line = optional_tag("cbc:Line", street);
    if line.is_empty() {
        line
    } else {
        format!("<cac:AddressLine>{line}</cac:AddressLine>")
    }
}
/// `cac:Address` with ubigeo. Only the country is mandatory, so an exported
/// service can declare just the country where it is used (rule 3098).
fn ubigeo_address(address: &Address) -> String {
    format!(
        "<cac:Address>{}{}{}{}{}{}<cac:Country><cbc:IdentificationCode>{}</cbc:IdentificationCode></cac:Country></cac:Address>",
        optional_tag("cbc:ID", address.ubigeo.as_deref()),
        optional_tag("cbc:CitySubdivisionName", address.urbanization.as_deref()),
        optional_tag("cbc:CityName", address.city.as_deref()),
        optional_tag("cbc:CountrySubentity", address.country_subdivision.as_deref()),
        optional_tag("cbc:District", address.district.as_deref()),
        address_line(Some(&address.street)),
        e(&address.country)
    )
}
fn delivery_extras(address: Option<&Address>, incoterm: Option<&str>) -> String {
    let delivery = address
        .map(|value| {
            format!(
                "<cac:Delivery><cac:DeliveryLocation>{}</cac:DeliveryLocation></cac:Delivery>",
                ubigeo_address(value)
            )
        })
        .unwrap_or_default();
    let incoterm = incoterm
        .map(|value| {
            format!(
                "<cac:DeliveryTerms><cbc:ID>{}</cbc:ID></cac:DeliveryTerms>",
                e(value)
            )
        })
        .unwrap_or_default();
    format!("{delivery}{incoterm}")
}
fn party(company: &crate::model::Company, agent: Option<&crate::model::Agent>) -> String {
    let address = company.address.as_ref().map(|a| format!(
        "<cac:PostalAddress><cbc:ID>{}</cbc:ID><cbc:StreetName>{}</cbc:StreetName><cbc:CityName>{}</cbc:CityName><cbc:CountrySubentity>{}</cbc:CountrySubentity><cac:Country><cbc:IdentificationCode>{}</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
        e(a.ubigeo.as_deref().unwrap_or("")), e(&a.street), e(a.city.as_deref().unwrap_or("")), e(a.country_subdivision.as_deref().unwrap_or("")), e(&a.country)
    )).unwrap_or_default();
    let commercial_name = company
        .commercial_name
        .as_ref()
        .map(|name| {
            format!(
                "<cac:PartyName><cbc:Name>{}</cbc:Name></cac:PartyName>",
                e(name)
            )
        })
        .unwrap_or_default();
    let contact = if company.telephone.is_some() || company.email.is_some() {
        format!(
            "<cac:Contact>{}<cbc:ElectronicMail>{}</cbc:ElectronicMail></cac:Contact>",
            company
                .telephone
                .as_ref()
                .map(|value| format!("<cbc:Telephone>{}</cbc:Telephone>", e(value)))
                .unwrap_or_default(),
            company.email.as_deref().map(e).unwrap_or_default()
        )
    } else {
        String::new()
    };
    let agent = agent.map(|value| format!(
        "<cac:AgentParty><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification></cac:AgentParty>",
        e(value.document_type.code()), e(&value.document_number)
    )).unwrap_or_default();
    format!("<cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"6\">{}</cbc:ID></cac:PartyIdentification>{commercial_name}{address}<cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName><cbc:CompanyID schemeID=\"6\">{}</cbc:CompanyID><cac:RegistrationAddress><cbc:AddressTypeCode listAgencyName=\"PE:SUNAT\" listName=\"Establecimientos anexos\">0000</cbc:AddressTypeCode></cac:RegistrationAddress></cac:PartyLegalEntity>{contact}{agent}</cac:Party>",
         e(&company.ruc), e(&company.name), e(&company.ruc))
}
fn client_party(client: &Client, destination: Option<&Address>, participants: &[Client]) -> String {
    let destination = destination
        .map(|value| {
            format!(
                "<cac:PhysicalLocation>{}</cac:PhysicalLocation>",
                ubigeo_address(value)
            )
        })
        .unwrap_or_default();
    let participants = participants
        .iter()
        .map(|value| format!(
            "<cac:ShareholderParty><cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:ShareholderParty>",
            e(value.document_type.code()), e(&value.document_number), e(&value.name)
        ))
        .collect::<String>();
    format!("<cac:AccountingCustomerParty><cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>{}</cbc:Name></cac:PartyName>{destination}<cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName><cbc:CompanyID schemeID=\"{}\">{}</cbc:CompanyID>{participants}</cac:PartyLegalEntity></cac:Party></cac:AccountingCustomerParty>",
        e(client.document_type.code()), e(&client.document_number),
        e(&client.name), e(&client.name), e(client.document_type.code()), e(&client.document_number))
}
pub(crate) fn gtin_identification(code: &str) -> String {
    let scheme = match code.len() {
        length @ (8 | 12 | 13 | 14) => format!(" schemeID=\"GTIN-{length}\""),
        _ => String::new(),
    };
    format!(
        "<cac:StandardItemIdentification><cbc:ID{scheme}>{}</cbc:ID></cac:StandardItemIdentification>",
        e(code)
    )
}
fn item_property(attribute: &ProductAttribute) -> String {
    let quantity = attribute
        .quantity
        .map(|value| {
            let unit = attribute
                .quantity_unit
                .as_deref()
                .map(|unit| format!(" unitCode=\"{}\"", e(unit)))
                .unwrap_or_default();
            format!(
                "<cbc:ValueQuantity{unit}>{}</cbc:ValueQuantity>",
                money(value)
            )
        })
        .unwrap_or_default();
    let period = format!(
        "{}{}{}{}",
        optional_tag(
            "cbc:StartDate",
            attribute.start_date.map(|date| date.to_string()).as_deref()
        ),
        optional_tag("cbc:StartTime", attribute.start_time.as_deref()),
        optional_tag(
            "cbc:EndDate",
            attribute.end_date.map(|date| date.to_string()).as_deref()
        ),
        attribute
            .duration_days
            .map(|days| format!(
                "<cbc:DurationMeasure unitCode=\"DAY\">{days}</cbc:DurationMeasure>"
            ))
            .unwrap_or_default()
    );
    let period = if period.is_empty() {
        period
    } else {
        format!("<cac:UsabilityPeriod>{period}</cac:UsabilityPeriod>")
    };
    format!(
        "<cac:AdditionalItemProperty><cbc:Name>{}</cbc:Name><cbc:NameCode>{}</cbc:NameCode>{}{quantity}{period}</cac:AdditionalItemProperty>",
        e(&attribute.name),
        e(&attribute.code),
        attribute
            .value
            .as_ref()
            .map(|value| format!("<cbc:Value>{}</cbc:Value>", e(value)))
            .unwrap_or_default()
    )
}

const UBIGEO_ID: &str = "cbc:ID schemeAgencyName=\"PE:INEI\" schemeName=\"Ubigeos\"";

/// Money tag in PEN, the only currency allowed in cargo transport amounts.
fn pen_amount(tag: &str, value: Option<Decimal>) -> String {
    value
        .map(|value| format!("<{tag} currencyID=\"PEN\">{}</{tag}>", money(value)))
        .unwrap_or_default()
}
fn wrapped(tag: &str, content: String) -> String {
    if content.is_empty() {
        content
    } else {
        format!("<{tag}>{content}</{tag}>")
    }
}
fn transport_point(point: &TransportPoint) -> String {
    format!(
        "<{UBIGEO_ID}>{}</cbc:ID>{}",
        e(&point.ubigeo),
        address_line(point.address.as_deref())
    )
}
fn transport_event(tag: &str, ubigeo: Option<&str>) -> String {
    ubigeo
        .map(|ubigeo| {
            format!(
                "<{tag}><cac:Location><{UBIGEO_ID}>{}</cbc:ID></cac:Location></{tag}>",
                e(ubigeo)
            )
        })
        .unwrap_or_default()
}
fn transport_vehicle(vehicle: &TransportVehicle) -> String {
    let equipment = format!(
        "{}{}{}",
        vehicle
            .configuration
            .as_deref()
            .map(|value| format!(
                "<cbc:SizeTypeCode listAgencyName=\"PE:MTC\" listName=\"Configuracion Vehícular\">{}</cbc:SizeTypeCode>",
                e(value)
            ))
            .unwrap_or_default(),
        vehicle
            .empty_return
            .map(|value| format!(
                "<cbc:ReturnabilityIndicator>{value}</cbc:ReturnabilityIndicator>"
            ))
            .unwrap_or_default(),
        wrapped(
            "cac:Delivery",
            wrapped(
                "cac:DeliveryTerms",
                pen_amount("cbc:Amount", vehicle.reference_value_per_ton)
            )
        )
    );
    let loads = [("01", vehicle.payload), ("02", vehicle.effective_load)]
        .into_iter()
        .filter_map(|(id, value)| value.map(|value| (id, value)))
        .map(|(id, value)| format!(
            "<cac:MeasurementDimension><cbc:AttributeID>{id}</cbc:AttributeID><cbc:Measure unitCode=\"TNE\">{}</cbc:Measure></cac:MeasurementDimension>",
            money(value)
        ))
        .collect::<String>();
    wrapped(
        "cac:TransportHandlingUnit",
        format!("{}{loads}", wrapped("cac:TransportEquipment", equipment)),
    )
}
fn transport_leg(leg: &TransportLeg) -> String {
    format!(
        "<cac:Consignment><cbc:ID>{}</cbc:ID>{}{}{}{}{}{}</cac:Consignment>",
        e(&leg.id),
        optional_tag("cbc:CarrierServiceInstructions", leg.description.as_deref()),
        pen_amount("cbc:DeclaredForCarriageValueAmount", leg.nominal_load_value),
        transport_event(
            "cac:PlannedPickupTransportEvent",
            leg.origin_ubigeo.as_deref()
        ),
        transport_event(
            "cac:PlannedDeliveryTransportEvent",
            leg.destination_ubigeo.as_deref()
        ),
        wrapped(
            "cac:DeliveryTerms",
            pen_amount("cbc:Amount", leg.effective_load_value)
        ),
        leg.vehicles
            .iter()
            .map(transport_vehicle)
            .collect::<String>()
    )
}
fn cargo_transport(cargo: &CargoTransport) -> String {
    let destination = cargo
        .destination
        .as_ref()
        .map(|point| {
            format!(
                "<cac:DeliveryLocation><cac:Address>{}</cac:Address></cac:DeliveryLocation>",
                transport_point(point)
            )
        })
        .unwrap_or_default();
    let origin = cargo
        .origin
        .as_ref()
        .map(|point| wrapped("cac:DespatchAddress", transport_point(point)))
        .unwrap_or_default();
    let despatch = wrapped(
        "cac:Despatch",
        format!(
            "{}{origin}",
            optional_tag("cbc:Instructions", cargo.trip_detail.as_deref())
        ),
    );
    let values = [
        ("01", cargo.reference_value),
        ("02", cargo.effective_load_value),
        ("03", cargo.nominal_load_value),
    ]
    .into_iter()
    .filter(|(_, value)| value.is_some())
    .map(|(id, value)| {
        format!(
            "<cac:DeliveryTerms><cbc:ID>{id}</cbc:ID>{}</cac:DeliveryTerms>",
            pen_amount("cbc:Amount", value)
        )
    })
    .collect::<String>();
    let shipment = if cargo.legs.is_empty() {
        String::new()
    } else {
        format!(
            "<cac:Shipment><cbc:ID>01</cbc:ID>{}</cac:Shipment>",
            cargo.legs.iter().map(transport_leg).collect::<String>()
        )
    };
    wrapped(
        "cac:Delivery",
        format!("{destination}{despatch}{values}{shipment}"),
    )
}
fn line_xml(
    index: usize,
    item: &Item,
    line_tag: &str,
    quantity_tag: &str,
    currency: &str,
) -> Result<String> {
    let i = item;
    let amounts = line_amounts(i);
    let line_total = if is_free(i.tax_affectation) {
        rounded(i.quantity * i.unit_price)
    } else {
        amounts.subtotal
    };
    let unit_price_with_tax = if i.quantity == Decimal::ZERO {
        Decimal::ZERO
    } else {
        rounded(i.unit_price + amounts.igv / i.quantity)
    };
    let line_tax = if is_free(i.tax_affectation) && is_taxed(i.tax_affectation) {
        rounded(line_total * i.tax_percent / Decimal::from(100))
    } else {
        amounts.igv
    };
    let line_tax_total = line_tax + amounts.other_taxes;
    let category = tax_category(i.tax_affectation);
    let tax_category_id = category.id;
    let tax_exemption_code = category.exemption;
    let scheme_id = category.scheme_id;
    let scheme_name = category.scheme_name;
    let scheme_type = category.scheme_type;
    let tax_percent = if is_taxed(i.tax_affectation) {
        i.tax_percent
    } else {
        Decimal::ZERO
    };
    let price_type_code = if is_free(i.tax_affectation) {
        "02"
    } else {
        "01"
    };
    let product_identification = format!(
            "{}{}{}",
            i.product_code.as_ref().map(|code| format!("<cac:SellersItemIdentification><cbc:ID>{}</cbc:ID></cac:SellersItemIdentification>", e(code))).unwrap_or_default(),
            i.gtin.as_deref().map(gtin_identification).unwrap_or_default(),
            i.sunat_code.as_ref().map(|code| format!("<cac:CommodityClassification><cbc:ItemClassificationCode>{}</cbc:ItemClassificationCode></cac:CommodityClassification>", e(code))).unwrap_or_default()
        );
    let attributes = i.attributes.iter().map(item_property).collect::<String>();
    let item_adjustments = if is_free(i.tax_affectation) {
        String::new()
    } else {
        item_allowance_charges(i, currency)
    };
    let item_other_taxes = if is_free(i.tax_affectation) {
        String::new()
    } else {
        format!(
            "{}{}{}",
            i.isc_amount.map(|amount| format!("<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>2000</cbc:ID><cbc:Name>ISC</cbc:Name><cbc:TaxTypeCode>EXC</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>", e(currency), money(amount))).unwrap_or_default(),
            i.icbper_amount.map(|amount| {
                let unit_amount = if i.quantity.is_zero() { Decimal::ZERO } else { amount / i.quantity };
                format!(
                    "<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cbc:BaseUnitMeasure unitCode=\"NIU\">{}</cbc:BaseUnitMeasure><cac:TaxCategory><cbc:PerUnitAmount currencyID=\"{}\">{}</cbc:PerUnitAmount><cac:TaxScheme><cbc:ID>7152</cbc:ID><cbc:Name>ICBPER</cbc:Name><cbc:TaxTypeCode>OTH</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>",
                    e(currency),
                    money(amount),
                    i.quantity.trunc(),
                    e(currency),
                    money(unit_amount)
                )
            }).unwrap_or_default(),
            i.other_tax_amount.map(|amount| format!("<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>9999</cbc:ID><cbc:Name>OTROS</cbc:Name><cbc:TaxTypeCode>OTH</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>", e(currency), money(amount))).unwrap_or_default()
        )
    };
    let mut writer = Writer::new(Vec::new());
    writer.write_event(Event::Start(BytesStart::new(format!("cac:{line_tag}"))))?;
    write_fragment(&mut writer, &format!("<cbc:ID>{}</cbc:ID>", index + 1))?;

    let quantity_name = format!("cbc:{quantity_tag}");
    let mut quantity = BytesStart::new(quantity_name.as_str());
    quantity.push_attribute(("unitCode", i.unit_code.as_str()));
    writer.write_event(Event::Start(quantity))?;
    // Keep the two-decimal representation for whole quantities, but never
    // round away fractional digits used to calculate the line amount.
    write_fragment(
        &mut writer,
        &format!("{:.*}", i.quantity.scale().max(2) as usize, i.quantity),
    )?;
    writer.write_event(Event::End(BytesEnd::new(quantity_name)))?;

    write_fragment(
        &mut writer,
        &format!(
            "<cbc:LineExtensionAmount currencyID=\"{}\">{}</cbc:LineExtensionAmount>",
            e(currency),
            money(line_total)
        ),
    )?;
    write_fragment(
            &mut writer,
            &format!(
                "<cac:PricingReference><cac:AlternativeConditionPrice><cbc:PriceAmount currencyID=\"{}\">{}</cbc:PriceAmount><cbc:PriceTypeCode>{price_type_code}</cbc:PriceTypeCode></cac:AlternativeConditionPrice></cac:PricingReference>",
                e(currency),
                money(if is_free(i.tax_affectation) { i.unit_price } else { unit_price_with_tax })
            ),
        )?;
    if line_tag == "InvoiceLine" {
        if let Some(cargo) = &i.cargo_transport {
            write_fragment(&mut writer, &cargo_transport(cargo))?;
        }
        write_fragment(&mut writer, &item_adjustments)?;
    }
    write_fragment(
            &mut writer,
            &format!(
                 "<cac:TaxTotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"{}\">{}</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cbc:ID>{tax_category_id}</cbc:ID><cbc:Percent>{}</cbc:Percent><cbc:TaxExemptionReasonCode>{tax_exemption_code}</cbc:TaxExemptionReasonCode><cac:TaxScheme><cbc:ID>{scheme_id}</cbc:ID><cbc:Name>{scheme_name}</cbc:Name><cbc:TaxTypeCode>{scheme_type}</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>{}</cac:TaxTotal>",
                e(currency),
                money(line_tax_total),
                e(currency),
                money(line_total),
                e(currency),
                money(line_tax),
                money(tax_percent),
                 item_other_taxes
            ),
        )?;
    if line_tag != "InvoiceLine" {
        write_fragment(&mut writer, &item_adjustments)?;
    }
    write_fragment(
            &mut writer,
            &format!(
                 "<cac:Item><cbc:Description>{}</cbc:Description>{}<cac:ClassifiedTaxCategory><cbc:ID>{tax_category_id}</cbc:ID><cbc:Percent>{}</cbc:Percent><cbc:TaxExemptionReasonCode>{tax_exemption_code}</cbc:TaxExemptionReasonCode><cac:TaxScheme><cbc:ID>{scheme_id}</cbc:ID><cbc:Name>{scheme_name}</cbc:Name><cbc:TaxTypeCode>{scheme_type}</cbc:TaxTypeCode></cac:TaxScheme></cac:ClassifiedTaxCategory>{}</cac:Item>",
                e(&i.description),
                product_identification,
                money(tax_percent),
                attributes
            ),
        )?;
    write_fragment(
        &mut writer,
        &format!(
            "<cac:Price><cbc:PriceAmount currencyID=\"{}\">{}</cbc:PriceAmount></cac:Price>",
            e(currency),
            money(if is_free(i.tax_affectation) {
                Decimal::ZERO
            } else {
                i.unit_price
            })
        ),
    )?;
    writer.write_event(Event::End(BytesEnd::new(format!("cac:{line_tag}"))))?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| crate::error::GreenterError::Xml(error.to_string()))
}

fn lines(items: &[Item], line_tag: &str, quantity_tag: &str, currency: &str) -> Result<String> {
    let mut output = String::new();
    for (index, item) in items.iter().enumerate() {
        output.push_str(&line_xml(index, item, line_tag, quantity_tag, currency)?);
    }
    Ok(output)
}
struct HeaderContext<'a> {
    id: &'a str,
    date: &'a str,
    company: &'a crate::model::Company,
    client: &'a crate::model::Client,
    currency: &'a str,
    items: &'a [Item],
    document_type: &'a str,
    operation_type: &'a str,
    issue_time: Option<&'a str>,
    due_date: Option<String>,
    legends: &'a [Legend],
    observation: Option<&'a str>,
    charges: &'a [AllowanceCharge],
    discounts: &'a [AllowanceCharge],
    installments: &'a [PaymentInstallment],
    prepaid: &'a [PrepaidPayment],
    document_references: &'a [DocumentReference],
    order_reference: Option<&'a str>,
    despatches: &'a [DespatchReference],
    payment_means: Option<&'a PaymentMeans>,
    detraccion: Option<&'a Detraccion>,
    perception: Option<&'a InvoicePerception>,
    retention: Option<&'a InvoiceRetention>,
    delivery_address: Option<&'a crate::model::Address>,
    incoterm: Option<&'a str>,
    sales_agent: Option<&'a crate::model::Agent>,
    contract: Option<&'a CollaborationContract>,
    participants: &'a [Client],
    destination_address: Option<&'a Address>,
    extra: &'a str,
}

fn header(context: HeaderContext<'_>) -> Result<String> {
    let HeaderContext {
        id,
        date,
        company,
        client,
        currency,
        items,
        document_type,
        operation_type,
        issue_time,
        due_date,
        legends,
        observation,
        charges,
        discounts,
        installments,
        prepaid,
        document_references,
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
        extra,
    } = context;
    let amounts = sale_totals(items, charges, discounts, prepaid)?;
    let global_other_taxes = global_other_tax_subtotals(items, currency);
    let global_tax = global_tax_subtotals(items, currency, amounts.factor);
    let allowance_total = if amounts.discount_total > Decimal::ZERO {
        format!(
            "<cbc:AllowanceTotalAmount currencyID=\"{}\">{}</cbc:AllowanceTotalAmount>",
            e(currency),
            money(amounts.discount_total)
        )
    } else {
        String::new()
    };
    let charge_total_xml = if amounts.charge_total > Decimal::ZERO {
        format!(
            "<cbc:ChargeTotalAmount currencyID=\"{}\">{}</cbc:ChargeTotalAmount>",
            e(currency),
            money(amounts.charge_total)
        )
    } else {
        String::new()
    };
    let prepaid_total_xml = if amounts.prepaid_total > Decimal::ZERO {
        format!(
            "<cbc:PrepaidAmount currencyID=\"{}\">{}</cbc:PrepaidAmount>",
            e(currency),
            money(amounts.prepaid_total)
        )
    } else {
        String::new()
    };
    let payable_xml = format!(
        "<cbc:PayableAmount currencyID=\"{}\">{}</cbc:PayableAmount>",
        e(currency),
        money(amounts.payable)
    );
    let (root, line_tag, quantity_tag) = match document_type {
        "01" => ("Invoice", "InvoiceLine", "InvoicedQuantity"),
        "07" => ("CreditNote", "CreditNoteLine", "CreditedQuantity"),
        "08" => ("DebitNote", "DebitNoteLine", "DebitedQuantity"),
        _ => ("Invoice", "InvoiceLine", "InvoicedQuantity"),
    };
    let type_code = if document_type == "01" || document_type == "03" {
        format!(
            "<cbc:InvoiceTypeCode listID=\"{}\" listAgencyName=\"PE:SUNAT\" listName=\"Tipo de Documento\">{}</cbc:InvoiceTypeCode>",
            e(operation_type), document_type
        )
    } else {
        String::new()
    };
    let monetary_tag = if document_type == "08" {
        "RequestedMonetaryTotal"
    } else {
        "LegalMonetaryTotal"
    };
    let payment_terms = if installments.is_empty()
        && (document_type == "01" || document_type == "03")
    {
        format!(
            "<cac:PaymentTerms><cbc:ID>FormaPago</cbc:ID><cbc:PaymentMeansID>Contado</cbc:PaymentMeansID><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms>",
            e(currency),
            money(amounts.payable)
        )
    } else {
        payment_terms(installments, currency, amounts.payable)
    };
    let payment_details =
        payment_extras(payment_means, detraccion, perception, retention, currency);
    let delivery_details = delivery_extras(delivery_address, incoterm);
    let payment_and_delivery = format!(
        "{delivery_details}{payment_details}{payment_terms}{}",
        prepaid_payments(prepaid, currency)
    );
    // UBL order: IssueTime and DueDate go before the type code, notes after it.
    let times = format!(
        "{}{}",
        issue_time
            .map(|value| format!("<cbc:IssueTime>{}</cbc:IssueTime>", e(value)))
            .unwrap_or_default(),
        due_date
            .map(|value| format!("<cbc:DueDate>{value}</cbc:DueDate>"))
            .unwrap_or_default()
    );
    let notes = format!(
        "{}{}",
        legends
            .iter()
            .map(|legend| {
                format!(
                    "<cbc:Note languageLocaleID=\"{}\">{}</cbc:Note>",
                    e(&legend.code),
                    e(&legend.value)
                )
            })
            .collect::<String>(),
        observation
            .map(|value| format!("<cbc:Note>{}</cbc:Note>", e(value)))
            .unwrap_or_default()
    );
    let document_extras = format!(
        "{}{}{}",
        advanced_references(order_reference, despatches, contract),
        references(document_references),
        prepaid_references(prepaid, &company.ruc)
    );
    let rendered_lines = lines(items, line_tag, quantity_tag, currency)?;
    let mut writer = Writer::new(Vec::new());
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

    let root_namespace = format!("urn:oasis:names:specification:ubl:schema:xsd:{root}-2");
    let mut root_start = BytesStart::new(root);
    root_start.push_attribute(("xmlns", root_namespace.as_str()));
    root_start.push_attribute((
        "xmlns:cac",
        "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2",
    ));
    root_start.push_attribute((
        "xmlns:cbc",
        "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2",
    ));
    root_start.push_attribute((
        "xmlns:ext",
        "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2",
    ));
    root_start.push_attribute(("xmlns:ds", "http://www.w3.org/2000/09/xmldsig#"));
    writer.write_event(Event::Start(root_start))?;

    write_fragment(
        &mut writer,
        "<ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions>",
    )?;
    write_fragment(
        &mut writer,
        &format!(
            "<cbc:UBLVersionID>2.1</cbc:UBLVersionID><cbc:CustomizationID>2.0</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate>",
            e(id),
            date
        ),
    )?;
    write_fragment(&mut writer, &times)?;
    write_fragment(&mut writer, &type_code)?;
    write_fragment(&mut writer, &notes)?;
    write_fragment(
        &mut writer,
        &format!(
            "<cbc:DocumentCurrencyCode>{}</cbc:DocumentCurrencyCode>",
            e(currency)
        ),
    )?;
    write_fragment(&mut writer, extra)?;
    write_fragment(&mut writer, &document_extras)?;
    write_fragment(
        &mut writer,
        &format!(
            "<cac:AccountingSupplierParty>{}</cac:AccountingSupplierParty>",
            party(company, sales_agent)
        ),
    )?;
    write_fragment(
        &mut writer,
        &client_party(client, destination_address, participants),
    )?;
    write_fragment(&mut writer, &payment_and_delivery)?;
    write_fragment(
        &mut writer,
        &allowance_charges(charges, discounts, currency),
    )?;
    write_fragment(
        &mut writer,
        &format!(
            "<cac:TaxTotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount>{}{}</cac:TaxTotal>",
            e(currency),
            money(amounts.adjusted_tax + amounts.other_taxes),
            global_tax,
            global_other_taxes
        ),
    )?;
    write_fragment(
        &mut writer,
        &format!(
            "<cac:{monetary_tag}><cbc:LineExtensionAmount currencyID=\"{}\">{}</cbc:LineExtensionAmount><cbc:TaxInclusiveAmount currencyID=\"{}\">{}</cbc:TaxInclusiveAmount>{}{}{}{payable_xml}</cac:{monetary_tag}>",
            e(currency),
            money(amounts.line_extension),
            e(currency),
            money(amounts.tax_inclusive),
            allowance_total,
            charge_total_xml,
            prepaid_total_xml
        ),
    )?;
    write_fragment(&mut writer, &rendered_lines)?;
    writer.write_event(Event::End(BytesEnd::new(root)))?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| crate::error::GreenterError::Xml(error.to_string()))
}

impl Document for Invoice {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        format!(
            "{}-{}-{}",
            self.company.ruc,
            self.document_type.code(),
            self.id
        )
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_invoice(self)?;
        let date = self.issue_date.to_string();
        header(HeaderContext {
            id: &self.id,
            date: &date,
            company: &self.company,
            client: &self.client,
            currency: self.currency.code(),
            items: &self.items,
            document_type: self.document_type.code(),
            operation_type: self.operation_type.code(),
            issue_time: self.issue_time.as_deref(),
            due_date: self.due_date.map(|date| date.to_string()),
            legends: &self.legends,
            observation: self.observation.as_deref(),
            charges: &self.charges,
            discounts: &self.discounts,
            installments: &self.installments,
            prepaid: &self.prepaid_payments,
            document_references: &self.references,
            order_reference: self.order_reference.as_deref(),
            despatches: &self.despatches,
            payment_means: self.payment_means.as_ref(),
            detraccion: self.detraccion.as_ref(),
            perception: self.perception.as_ref(),
            retention: self.retention.as_ref(),
            delivery_address: self.delivery_address.as_ref(),
            incoterm: self.incoterm.as_deref(),
            sales_agent: self.sales_agent.as_ref(),
            contract: self.contract.as_ref(),
            participants: &self.participants,
            destination_address: self.destination_address.as_ref(),
            extra: "",
        })
    }
}
impl Document for Note {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        let code = match self.kind {
            crate::model::NoteKind::Credit => "07",
            crate::model::NoteKind::Debit => "08",
        };
        format!("{}-{code}-{}", self.company.ruc, self.id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_note(self)?;
        if self.order_reference.is_some() {
            return Err(crate::error::GreenterError::Validation(
                "OrderReference is not supported by the UBL CreditNote/DebitNote schema".into(),
            ));
        }
        let date = self.issue_date.to_string();
        let code = match self.kind {
            crate::model::NoteKind::Credit => "07",
            crate::model::NoteKind::Debit => "08",
        };
        let extra = format!("<cac:DiscrepancyResponse><cbc:ReferenceID>{}</cbc:ReferenceID><cbc:ResponseCode>{}</cbc:ResponseCode><cbc:Description>{}</cbc:Description></cac:DiscrepancyResponse><cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:InvoiceDocumentReference></cac:BillingReference>",
            e(&self.reference_id), self.reason_code.code(), e(&self.reason), e(&self.reference_id), e(&self.reference_type));
        header(HeaderContext {
            id: &self.id,
            date: &date,
            company: &self.company,
            client: &self.client,
            currency: self.currency.code(),
            items: &self.items,
            document_type: code,
            operation_type: self.operation_type.code(),
            issue_time: self.issue_time.as_deref(),
            due_date: None,
            legends: &self.legends,
            observation: self.observation.as_deref(),
            charges: &self.charges,
            discounts: &self.discounts,
            installments: &self.installments,
            prepaid: &self.prepaid_payments,
            document_references: &self.references,
            order_reference: self.order_reference.as_deref(),
            despatches: &self.despatches,
            payment_means: self.payment_means.as_ref(),
            detraccion: self.detraccion.as_ref(),
            perception: self.perception.as_ref(),
            retention: self.retention.as_ref(),
            delivery_address: self.delivery_address.as_ref(),
            incoterm: self.incoterm.as_deref(),
            sales_agent: self.sales_agent.as_ref(),
            contract: self.contract.as_ref(),
            participants: &self.participants,
            destination_address: None,
            extra: &extra,
        })
    }
}

pub(crate) fn signature_reference(company: &Company) -> String {
    format!(
        "<cac:Signature><cbc:ID>SIGN{}</cbc:ID><cac:SignatoryParty><cac:PartyIdentification><cbc:ID>{}</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>{}</cbc:Name></cac:PartyName></cac:SignatoryParty><cac:DigitalSignatureAttachment><cac:ExternalReference><cbc:URI>#CPEForgeSign</cbc:URI></cac:ExternalReference></cac:DigitalSignatureAttachment></cac:Signature>",
        e(&company.ruc),
        e(&company.ruc),
        e(&company.name)
    )
}

fn postal_address(address: Option<&Address>) -> String {
    let Some(address) = address else {
        return String::new();
    };
    format!(
        "<cac:PostalAddress>{}{}{}{}{}{}<cac:Country><cbc:IdentificationCode>{}</cbc:IdentificationCode></cac:Country></cac:PostalAddress>",
        optional_tag("cbc:ID", address.ubigeo.as_deref()),
        optional_tag("cbc:StreetName", Some(&address.street)),
        optional_tag("cbc:CitySubdivisionName", address.urbanization.as_deref()),
        optional_tag("cbc:CityName", address.city.as_deref()),
        optional_tag("cbc:CountrySubentity", address.country_subdivision.as_deref()),
        optional_tag("cbc:District", address.district.as_deref()),
        e(&address.country)
    )
}

fn party_name(name: Option<&str>) -> String {
    wrapped("cac:PartyName", optional_tag("cbc:Name", name))
}

fn agent_party(company: &Company) -> String {
    format!(
        "<cac:AgentParty><cac:PartyIdentification><cbc:ID schemeID=\"6\">{}</cbc:ID></cac:PartyIdentification>{}{}<cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:AgentParty>",
        e(&company.ruc),
        party_name(company.commercial_name.as_deref()),
        postal_address(company.address.as_ref()),
        e(&company.name)
    )
}

fn receiver_party(client: &Client) -> String {
    format!(
        "<cac:ReceiverParty><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification>{}{}<cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:ReceiverParty>",
        client.document_type.code(),
        e(&client.document_number),
        party_name(client.commercial_name.as_deref()),
        postal_address(client.address.as_ref()),
        e(&client.name)
    )
}

fn payment_xml(payment: &Payment, index: usize) -> String {
    format!(
        "<cac:Payment><cbc:ID>{}</cbc:ID><cbc:PaidAmount currencyID=\"{}\">{}</cbc:PaidAmount><cbc:PaidDate>{}</cbc:PaidDate></cac:Payment>",
        payment.number.unwrap_or(index as u32 + 1),
        e(&payment.currency),
        money(payment.amount),
        payment.date
    )
}

fn exchange_rate_xml(value: &ExchangeRate) -> String {
    format!(
        "<cac:ExchangeRate><cbc:SourceCurrencyCode>{}</cbc:SourceCurrencyCode><cbc:TargetCurrencyCode>{}</cbc:TargetCurrencyCode><cbc:CalculationRate>{:.6}</cbc:CalculationRate><cbc:Date>{}</cbc:Date></cac:ExchangeRate>",
        e(&value.source_currency),
        e(&value.target_currency),
        value.factor,
        value.date
    )
}

fn retention_detail_xml(detail: &RetentionDetail) -> Result<String> {
    let payments = detail
        .payments
        .iter()
        .enumerate()
        .map(|(index, payment)| payment_xml(payment, index))
        .collect::<String>();
    let information = match (
        detail.retention_date,
        detail.retained_amount,
        detail.payable_amount,
    ) {
        (Some(date), Some(retained), Some(payable)) => format!(
            "<sac:SUNATRetentionInformation><sac:SUNATRetentionAmount currencyID=\"PEN\">{}</sac:SUNATRetentionAmount><sac:SUNATRetentionDate>{date}</sac:SUNATRetentionDate><sac:SUNATNetTotalPaid currencyID=\"PEN\">{}</sac:SUNATNetTotalPaid>{}</sac:SUNATRetentionInformation>",
            money(retained),
            money(payable),
            detail.exchange_rate.as_ref().map(exchange_rate_xml).unwrap_or_default()
        ),
        _ => String::new(),
    };
    Ok(format!(
        "<sac:SUNATRetentionDocumentReference><cbc:ID schemeID=\"{}\">{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate><cbc:TotalInvoiceAmount currencyID=\"{}\">{}</cbc:TotalInvoiceAmount>{payments}{information}</sac:SUNATRetentionDocumentReference>",
        e(&detail.document_type),
        e(&detail.document_id),
        detail.issue_date,
        e(&detail.currency),
        money(detail.total_amount)
    ))
}

fn perception_detail_xml(detail: &PerceptionDetail) -> Result<String> {
    let collections = detail
        .collections
        .iter()
        .enumerate()
        .map(|(index, payment)| payment_xml(payment, index))
        .collect::<String>();
    let information = match (
        detail.perception_date,
        detail.perceived_amount,
        detail.collectible_amount,
    ) {
        (Some(date), Some(perceived), Some(collectible)) => format!(
            "<sac:SUNATPerceptionInformation><sac:SUNATPerceptionAmount currencyID=\"PEN\">{}</sac:SUNATPerceptionAmount><sac:SUNATPerceptionDate>{date}</sac:SUNATPerceptionDate><sac:SUNATNetTotalCashed currencyID=\"PEN\">{}</sac:SUNATNetTotalCashed>{}</sac:SUNATPerceptionInformation>",
            money(perceived),
            money(collectible),
            detail.exchange_rate.as_ref().map(exchange_rate_xml).unwrap_or_default()
        ),
        _ => String::new(),
    };
    Ok(format!(
        "<sac:SUNATPerceptionDocumentReference><cbc:ID schemeID=\"{}\">{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate><cbc:TotalInvoiceAmount currencyID=\"{}\">{}</cbc:TotalInvoiceAmount>{collections}{information}</sac:SUNATPerceptionDocumentReference>",
        e(&detail.document_type),
        e(&detail.document_id),
        detail.issue_date,
        e(&detail.currency),
        money(detail.total_amount)
    ))
}

fn voided_documents_xml(
    prefix: &str,
    xml_id: &str,
    generation_date: jiff::civil::Date,
    communication_date: jiff::civil::Date,
    company: &Company,
    details: &[crate::model::VoidedDetail],
) -> Result<String> {
    let details = details.iter().enumerate().map(|(index, detail)| format!(
        "<sac:VoidedDocumentsLine><cbc:LineID>{}</cbc:LineID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><sac:DocumentSerialID>{}</sac:DocumentSerialID><sac:DocumentNumberID>{}</sac:DocumentNumberID><sac:VoidReasonDescription>{}</sac:VoidReasonDescription></sac:VoidedDocumentsLine>",
        index + 1,
        e(detail.document_type.code()),
        e(&detail.serie),
        detail.correlativo,
        e(&detail.reason)
    )).collect::<String>();
    let document_id = format!("{prefix}-{xml_id}");
    let signature = signature_reference(company);
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><VoidedDocuments xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:VoidedDocuments-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1" xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.0</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:ReferenceDate>{}</cbc:ReferenceDate><cbc:IssueDate>{}</cbc:IssueDate>{signature}<cac:AccountingSupplierParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>6</cbc:AdditionalAccountID><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingSupplierParty>{}</VoidedDocuments>"#,
        document_id,
        generation_date,
        communication_date,
        e(&company.ruc),
        e(&company.name),
        details
    ))
}

impl Document for Voided {
    fn id(&self) -> &str {
        &self.xml_id
    }
    fn filename(&self) -> String {
        format!("{}-RA-{}", self.company.ruc, self.xml_id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_voided(self)?;
        voided_documents_xml(
            "RA",
            &self.xml_id,
            self.generation_date,
            self.communication_date,
            &self.company,
            &self.details,
        )
    }
}

impl Document for Reversion {
    fn id(&self) -> &str {
        &self.xml_id
    }
    fn filename(&self) -> String {
        format!("{}-RR-{}", self.company.ruc, self.xml_id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_reversion(self)?;
        voided_documents_xml(
            "RR",
            &self.xml_id,
            self.generation_date,
            self.communication_date,
            &self.company,
            &self.details,
        )
    }
}

impl Document for Retention {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        format!("{}-20-{}", self.company.ruc, self.id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_retention(self)?;
        let details = self
            .details
            .iter()
            .map(retention_detail_xml)
            .collect::<Result<String>>()?;
        let issue_time = self
            .issue_time
            .as_deref()
            .map(|time| format!("<cbc:IssueTime>{}</cbc:IssueTime>", e(time)))
            .unwrap_or_default();
        let observation = self
            .observation
            .as_deref()
            .map(|note| format!("<cbc:Note>{}</cbc:Note>", e(note)))
            .unwrap_or_default();
        let rounding = self
            .rounding
            .map(|amount| {
                format!(
                    "<cbc:PayableRoundingAmount currencyID=\"PEN\">{}</cbc:PayableRoundingAmount>",
                    money(amount)
                )
            })
            .unwrap_or_default();
        let signature = signature_reference(&self.company);
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Retention xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:Retention-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ds="http://www.w3.org/2000/09/xmldsig#" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.0</cbc:CustomizationID>{signature}<cbc:ID>{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate>{issue_time}{}{}<sac:SUNATRetentionSystemCode>{}</sac:SUNATRetentionSystemCode><sac:SUNATRetentionPercent>{}</sac:SUNATRetentionPercent>{observation}<cbc:TotalInvoiceAmount currencyID="PEN">{}</cbc:TotalInvoiceAmount>{rounding}<sac:SUNATTotalPaid currencyID="PEN">{}</sac:SUNATTotalPaid>{details}</Retention>"#,
            e(&self.id),
            self.issue_date,
            agent_party(&self.company),
            receiver_party(&self.provider),
            e(&self.regime),
            money(self.percent),
            money(self.retained_amount),
            money(self.paid_amount)
        ))
    }
}

impl Document for Perception {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        format!("{}-40-{}", self.company.ruc, self.id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_perception(self)?;
        let details = self
            .details
            .iter()
            .map(perception_detail_xml)
            .collect::<Result<String>>()?;
        let issue_time = self
            .issue_time
            .as_deref()
            .map(|time| format!("<cbc:IssueTime>{}</cbc:IssueTime>", e(time)))
            .unwrap_or_default();
        let exceptional = self
            .exceptional_indicator
            .as_deref()
            .map(|value| {
                format!(
                    "<sac:ExceptionalIndicator>{}</sac:ExceptionalIndicator>",
                    e(value)
                )
            })
            .unwrap_or_default();
        let observation = self
            .observation
            .as_deref()
            .map(|note| format!("<cbc:Note>{}</cbc:Note>", e(note)))
            .unwrap_or_default();
        let rounding = self
            .rounding
            .map(|amount| {
                format!(
                    "<cbc:PayableRoundingAmount currencyID=\"PEN\">{}</cbc:PayableRoundingAmount>",
                    money(amount)
                )
            })
            .unwrap_or_default();
        let signature = signature_reference(&self.company);
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Perception xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:Perception-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ds="http://www.w3.org/2000/09/xmldsig#" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.0</cbc:CustomizationID>{signature}<cbc:ID>{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate>{issue_time}{exceptional}{}{}<sac:SUNATPerceptionSystemCode>{}</sac:SUNATPerceptionSystemCode><sac:SUNATPerceptionPercent>{}</sac:SUNATPerceptionPercent>{observation}<cbc:TotalInvoiceAmount currencyID="PEN">{}</cbc:TotalInvoiceAmount>{rounding}<sac:SUNATTotalCashed currencyID="PEN">{}</sac:SUNATTotalCashed>{details}</Perception>"#,
            e(&self.id),
            self.issue_date,
            agent_party(&self.company),
            receiver_party(&self.provider),
            e(&self.regime),
            money(self.percent),
            money(self.perceived_amount),
            money(self.collected_amount)
        ))
    }
}

impl Document for Summary {
    fn id(&self) -> &str {
        &self.xml_id
    }
    fn filename(&self) -> String {
        format!("{}-RC-{}", self.company.ruc, self.xml_id)
    }
    fn xml(&self) -> Result<String> {
        crate::validation::validate_summary_2027(self)?;
        let details = self.details.iter().enumerate().map(|(index, detail)| -> Result<String> {
            let document_type = detail.document_type.code();
            let note = matches!(document_type, "07" | "08");
            if !matches!(document_type, "03" | "07" | "08") {
                return Err(crate::error::GreenterError::Validation(
                    "summary supports only receipts (03) and their notes (07/08)".into(),
                ));
            }
            if !valid_summary_id(&detail.id) {
                return Err(crate::error::GreenterError::Validation(format!(
                    "summary document ID {} must use a four-character B-series and a positive correlative",
                    detail.id
                )));
            }
            if !matches!(detail.status.as_str(), "1" | "2" | "3" | "4") {
                return Err(crate::error::GreenterError::Validation(
                    "summary status must be 1, 2, 3 or 4".into(),
                ));
            }
            if note && detail.reference.is_none() {
                return Err(crate::error::GreenterError::Validation(
                    "summary credit/debit note requires a billing reference".into(),
                ));
            }
            if let Some(reference) = &detail.reference {
                if !note || reference.id.trim().is_empty() || !matches!(reference.document_type.as_str(), "03" | "12") {
                    return Err(crate::error::GreenterError::Validation(
                        "summary billing reference must be a receipt (03) or ticket (12) for a note".into(),
                    ));
                }
            }
            let free = &detail.free;
            if [
                detail.total, detail.taxable, detail.exonerated, detail.unaffected,
                detail.exported, free.combined, free.taxed, free.exonerated,
                free.unaffected, free.exported, free.igv, detail.igv,
                detail.isc, detail.icbper, detail.other_taxes, detail.other_charges,
            ].iter().any(|amount| amount.is_sign_negative()) {
                return Err(crate::error::GreenterError::Validation(
                    "summary amounts cannot be negative".into(),
                ));
            }
            if !free.combined.is_zero() && free.has_breakdown() {
                return Err(crate::error::GreenterError::Validation(
                    "summary free amount must use either legacy code 05 or the 06-09 breakdown, not both".into(),
                ));
            }
            if !free.igv.is_zero() && free.taxed.is_zero() {
                return Err(crate::error::GreenterError::Validation(
                    "summary free IGV requires a free taxed amount".into(),
                ));
            }
            let free_igv = if free.igv.is_zero() && !free.taxed.is_zero() {
                rounded(free.taxed * detail.igv_percent / Decimal::from(100))
            } else {
                free.igv
            };
            let expected_total = rounded(
                detail.taxable
                    + detail.exonerated
                    + detail.unaffected
                    + detail.exported
                    + detail.igv
                    + detail.isc
                    + detail.icbper
                    + detail.other_taxes
                    + detail.other_charges,
            );
            if rounded(detail.total) != expected_total {
                return Err(crate::error::GreenterError::Validation(format!(
                    "summary total {} does not match the sum of its amounts {}",
                    detail.total, expected_total
                )));
            }
            let customer = match (&detail.customer_document_number, &detail.customer_document_type) {
                (Some(number), Some(kind)) => format!("<cac:AccountingCustomerParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>{}</cbc:AdditionalAccountID>{}</cac:AccountingCustomerParty>", e(number), e(kind.code()), detail.customer_name.as_ref().map(|name| format!("<cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party>", e(name))).unwrap_or_default()),
                _ => String::new(),
            };
            let reference = detail.reference.as_ref().map(|r| format!(
                "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:InvoiceDocumentReference></cac:BillingReference>",
                e(&r.id), e(&r.document_type)
            )).unwrap_or_default();
            let currency = e(self.currency.code());
            let mut payments = String::new();
            for (instruction, amount) in [
                (SummaryInstruction::Taxed, detail.taxable),
                (SummaryInstruction::Exonerated, detail.exonerated),
                (SummaryInstruction::Unaffected, detail.unaffected),
                (SummaryInstruction::Exported, detail.exported),
                (SummaryInstruction::Free, free.combined),
                (SummaryInstruction::FreeTaxed, free.taxed),
                (SummaryInstruction::FreeExonerated, free.exonerated),
                (SummaryInstruction::FreeUnaffected, free.unaffected),
                (SummaryInstruction::FreeExported, free.exported),
            ] {
                if instruction == SummaryInstruction::Taxed || !amount.is_zero() {
                    let code = instruction.code();
                    payments.push_str(&format!("<sac:BillingPayment><cbc:PaidAmount currencyID=\"{currency}\">{}</cbc:PaidAmount><cbc:InstructionID>{code}</cbc:InstructionID></sac:BillingPayment>", money(amount)));
                }
            }
            let charges = if detail.other_charges.is_zero() { String::new() } else {
                format!("<cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator><cbc:Amount currencyID=\"{currency}\">{}</cbc:Amount></cac:AllowanceCharge>", money(detail.other_charges))
            };
            let mut taxes = String::new();
            for (amount, code, name, kind) in [
                (detail.igv, "1000", "IGV", "VAT"),
                (detail.isc, "2000", "ISC", "EXC"),
                (detail.icbper, "7152", "ICBPER", "OTH"),
                (detail.other_taxes, "9999", "OTROS", "OTH"),
                (free_igv, "9996", "GRA", "FRE"),
            ] {
                if code == "1000" || !amount.is_zero() {
                    let percent = if matches!(code, "1000" | "9996") { format!("<cbc:Percent>{}</cbc:Percent>", money(detail.igv_percent)) } else { String::new() };
                    taxes.push_str(&format!("<cac:TaxTotal><cbc:TaxAmount currencyID=\"{currency}\">{}</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{currency}\">{}</cbc:TaxAmount><cac:TaxCategory>{percent}<cac:TaxScheme><cbc:ID>{code}</cbc:ID><cbc:Name>{name}</cbc:Name><cbc:TaxTypeCode>{kind}</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>", money(amount), money(amount)));
                }
            }
            Ok(format!("<sac:SummaryDocumentsLine><cbc:LineID>{}</cbc:LineID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><cbc:ID>{}</cbc:ID>{customer}{reference}<cac:Status><cbc:ConditionCode>{}</cbc:ConditionCode></cac:Status><sac:TotalAmount currencyID=\"{currency}\">{}</sac:TotalAmount>{payments}{charges}{taxes}</sac:SummaryDocumentsLine>",
                index + 1, e(document_type), e(&detail.id), e(&detail.status), money(detail.total)))
        }).collect::<Result<String>>()?;
        let document_id = format!("RC-{}", self.xml_id);
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><SummaryDocuments xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:SummaryDocuments-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1" xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.1</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:ReferenceDate>{}</cbc:ReferenceDate><cbc:IssueDate>{}</cbc:IssueDate><cac:AccountingSupplierParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>6</cbc:AdditionalAccountID><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingSupplierParty>{}</SummaryDocuments>"#,
            document_id,
            self.summary_date,
            self.generation_date,
            e(&self.company.ruc),
            e(&self.company.name),
            details
        ))
    }
}
