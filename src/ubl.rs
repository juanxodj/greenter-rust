use crate::{
    error::Result,
    model::{
        AllowanceCharge, DespatchReference, Detraccion, DocumentReference, Invoice, Item, Legend,
        Note, PaymentInstallment, PaymentMeans, Perception, PrepaidPayment, Retention, Summary,
        Voided,
    },
};
use quick_xml::escape::escape;

pub trait Document {
    fn id(&self) -> &str;
    fn filename(&self) -> String;
    fn xml(&self) -> Result<String>;
}

fn e(value: &str) -> String {
    escape(value).into_owned()
}
fn money(v: f64) -> String {
    format!("{v:.2}")
}
fn total(items: &[Item]) -> (f64, f64) {
    let subtotal: f64 = items.iter().map(|i| i.quantity * i.unit_price).sum();
    let tax: f64 = items
        .iter()
        .map(|i| i.quantity * i.unit_price * i.tax_percent / 100.0)
        .sum();
    (subtotal, tax)
}
fn other_tax_total(items: &[Item]) -> f64 {
    items
        .iter()
        .map(|item| {
            item.isc_amount.unwrap_or(0.0)
                + item.icbper_amount.unwrap_or(0.0)
                + item.other_tax_amount.unwrap_or(0.0)
        })
        .sum()
}
fn global_other_tax_subtotals(items: &[Item], currency: &str) -> String {
    let isc = items.iter().filter_map(|item| item.isc_amount).sum::<f64>();
    let icbper = items
        .iter()
        .filter_map(|item| item.icbper_amount)
        .sum::<f64>();
    let other = items
        .iter()
        .filter_map(|item| item.other_tax_amount)
        .sum::<f64>();
    let subtotal = |amount: f64, id: &str, name: &str, code: &str| {
        if amount > 0.0 {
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
fn adjustment_total(values: &[AllowanceCharge]) -> f64 {
    values.iter().map(|value| value.amount).sum()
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
        e(&value.reason_code),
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
fn payment_terms(installments: &[PaymentInstallment], currency: &str) -> String {
    installments.iter().enumerate().map(|(index, installment)| format!(
        "<cac:PaymentTerms><cbc:ID>FormaPago</cbc:ID><cbc:PaymentMeansID>Cuota{:03}</cbc:PaymentMeansID><cbc:Amount currencyID=\"{}\">{}</cbc:Amount>{}</cac:PaymentTerms>",
        index + 1, e(installment.currency.as_deref().unwrap_or(currency)), money(installment.amount),
        installment.due_date.map(|date| format!("<cbc:PaymentDueDate>{date}</cbc:PaymentDueDate>")).unwrap_or_default()
    )).collect()
}
fn prepaid_payments(values: &[PrepaidPayment], currency: &str) -> String {
    values.iter().enumerate().map(|(index, value)| format!(
        "<cac:AdditionalDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><cbc:DocumentStatusCode>{}</cbc:DocumentStatusCode></cac:AdditionalDocumentReference><cac:PrepaidPayment><cbc:ID>{}</cbc:ID><cbc:PaidAmount currencyID=\"{}\">{}</cbc:PaidAmount></cac:PrepaidPayment>",
        e(&value.document_id), e(&value.document_type), index + 1, index + 1, e(currency), money(value.amount)
    )).collect()
}
fn references(values: &[DocumentReference]) -> String {
    values.iter().map(|value| format!(
        "<cac:AdditionalDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:AdditionalDocumentReference>",
        e(&value.id), e(&value.document_type)
    )).collect()
}
fn advanced_references(order: Option<&str>, despatches: &[DespatchReference]) -> String {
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
    format!("{order}{despatches}")
}
fn payment_extras(
    means: Option<&PaymentMeans>,
    detraccion: Option<&Detraccion>,
    perception: Option<&Perception>,
    retention: Option<&Retention>,
    currency: &str,
) -> String {
    let means = means.map(|value| format!(
        "<cac:PaymentMeans><cbc:PaymentMeansCode>{}</cbc:PaymentMeansCode>{}</cac:PaymentMeans>",
        e(&value.code),
        value.authorization.as_ref().map(|id| format!("<cbc:PaymentID>{}</cbc:PaymentID>", e(id))).unwrap_or_default()
    )).unwrap_or_default();
    let detraccion = detraccion.map(|value| format!(
        "<cac:PaymentMeans><cbc:ID>Detraccion</cbc:ID><cbc:PaymentMeansCode>{}</cbc:PaymentMeansCode><cac:PayeeFinancialAccount><cbc:ID>{}</cbc:ID></cac:PayeeFinancialAccount></cac:PaymentMeans><cac:PaymentTerms><cbc:ID>Detraccion</cbc:ID><cbc:PaymentMeansID>{}</cbc:PaymentMeansID><cbc:PaymentPercent>{:.2}</cbc:PaymentPercent><cbc:Amount currencyID=\"{}\">{}</cbc:Amount></cac:PaymentTerms>",
        e(&value.payment_code), e(&value.bank_account), e(&value.good_service_code), value.percent, e(currency), money(value.amount)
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
fn delivery_extras(
    address: Option<&crate::model::Address>,
    incoterm: Option<&str>,
    agent: Option<&crate::model::Agent>,
) -> String {
    let delivery = address.map(|value| format!(
        "<cac:Delivery><cac:DeliveryLocation><cac:Address><cbc:ID>{}</cbc:ID><cac:AddressLine><cbc:Line>{}</cbc:Line></cac:AddressLine><cac:Country><cbc:IdentificationCode>{}</cbc:IdentificationCode></cac:Country></cac:Address></cac:DeliveryLocation></cac:Delivery>",
        e(value.ubigeo.as_deref().unwrap_or("")), e(&value.street), e(&value.country)
    )).unwrap_or_default();
    let incoterm = incoterm
        .map(|value| {
            format!(
                "<cac:DeliveryTerms><cbc:ID>{}</cbc:ID></cac:DeliveryTerms>",
                e(value)
            )
        })
        .unwrap_or_default();
    let agent = agent.map(|value| format!(
        "<cac:AgentParty><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification></cac:AgentParty>",
        e(&value.document_type), e(&value.document_number)
    )).unwrap_or_default();
    format!("{delivery}{incoterm}{agent}")
}
fn party(company: &crate::model::Company) -> String {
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
    format!("<cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"6\">{}</cbc:ID></cac:PartyIdentification>{commercial_name}{address}<cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName><cbc:CompanyID schemeID=\"6\">{}</cbc:CompanyID><cac:RegistrationAddress><cbc:AddressTypeCode listAgencyName=\"PE:SUNAT\" listName=\"Establecimientos anexos\">0000</cbc:AddressTypeCode></cac:RegistrationAddress></cac:PartyLegalEntity>{contact}</cac:Party>",
         e(&company.ruc), e(&company.name), e(&company.ruc))
}
fn client_party(client: &crate::model::Client) -> String {
    format!("<cac:AccountingCustomerParty><cac:Party><cac:PartyIdentification><cbc:ID schemeID=\"{}\">{}</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>{}</cbc:Name></cac:PartyName><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName><cbc:CompanyID schemeID=\"{}\">{}</cbc:CompanyID></cac:PartyLegalEntity></cac:Party></cac:AccountingCustomerParty>",
        e(&client.document_type), e(&client.document_number),
        e(&client.name), e(&client.name), e(&client.document_type), e(&client.document_number))
}
fn lines(items: &[Item], line_tag: &str, quantity_tag: &str, currency: &str) -> String {
    items.iter().enumerate().map(|(n, i)| {
        let line_total = i.quantity * i.unit_price;
        let unit_price_with_tax = i.unit_price * (1.0 + i.tax_percent / 100.0);
        let line_tax = line_total * i.tax_percent / 100.0;
        let product_identification = format!(
            "{}{}{}",
            i.product_code.as_ref().map(|code| format!("<cac:SellersItemIdentification><cbc:ID>{}</cbc:ID></cac:SellersItemIdentification>", e(code))).unwrap_or_default(),
            i.gtin.as_ref().map(|code| format!("<cac:StandardItemIdentification><cbc:ID schemeID=\"GTIN\">{}</cbc:ID></cac:StandardItemIdentification>", e(code))).unwrap_or_default(),
            i.sunat_code.as_ref().map(|code| format!("<cac:CommodityClassification><cbc:ItemClassificationCode>{}</cbc:ItemClassificationCode></cac:CommodityClassification>", e(code))).unwrap_or_default()
        );
        let attributes = i.attributes.iter().map(|attribute| format!(
            "<cac:AdditionalItemProperty><cbc:Name>{}</cbc:Name><cbc:NameCode>{}</cbc:NameCode>{}</cac:AdditionalItemProperty>",
            e(&attribute.name), e(&attribute.code),
            attribute.value.as_ref().map(|value| format!("<cbc:Value>{}</cbc:Value>", e(value))).unwrap_or_default()
        )).collect::<String>();
        let item_adjustments = item_allowance_charges(i, currency);
        let item_other_taxes = format!(
            "{}{}{}",
            i.isc_amount.map(|amount| format!("<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>2000</cbc:ID><cbc:Name>ISC</cbc:Name><cbc:TaxTypeCode>EXC</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>", e(currency), money(amount))).unwrap_or_default(),
            i.icbper_amount.map(|amount| format!("<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>7152</cbc:ID><cbc:Name>ICBPER</cbc:Name><cbc:TaxTypeCode>OTH</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>", e(currency), money(amount))).unwrap_or_default(),
            i.other_tax_amount.map(|amount| format!("<cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cac:TaxScheme><cbc:ID>9999</cbc:ID><cbc:Name>OTROS</cbc:Name><cbc:TaxTypeCode>OTH</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>", e(currency), money(amount))).unwrap_or_default()
        );
        let line = format!("<cac:{line_tag}><cbc:ID>{}</cbc:ID><cbc:{quantity_tag} unitCode=\"{}\">{}</cbc:{quantity_tag}><cbc:LineExtensionAmount currencyID=\"{}\">{}</cbc:LineExtensionAmount><cac:PricingReference><cac:AlternativeConditionPrice><cbc:PriceAmount currencyID=\"{}\">{}</cbc:PriceAmount><cbc:PriceTypeCode>01</cbc:PriceTypeCode></cac:AlternativeConditionPrice></cac:PricingReference>{}<cac:TaxTotal><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID=\"{}\">{}</cbc:TaxableAmount><cbc:TaxAmount currencyID=\"{}\">{}</cbc:TaxAmount><cac:TaxCategory><cbc:ID>{}</cbc:ID><cbc:Percent>{}</cbc:Percent><cbc:TaxExemptionReasonCode>10</cbc:TaxExemptionReasonCode><cac:TaxScheme><cbc:ID>1000</cbc:ID><cbc:Name>IGV</cbc:Name><cbc:TaxTypeCode>VAT</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>{}</cac:TaxTotal><cac:Item><cbc:Description>{}</cbc:Description>{}<cac:ClassifiedTaxCategory><cbc:ID>{}</cbc:ID><cbc:Percent>{}</cbc:Percent><cbc:TaxExemptionReasonCode>10</cbc:TaxExemptionReasonCode><cac:TaxScheme><cbc:ID>1000</cbc:ID><cbc:Name>IGV</cbc:Name><cbc:TaxTypeCode>VAT</cbc:TaxTypeCode></cac:TaxScheme></cac:ClassifiedTaxCategory>{}</cac:Item><cac:Price><cbc:PriceAmount currencyID=\"{}\">{}</cbc:PriceAmount></cac:Price></cac:{line_tag}>",
              n + 1, e(&i.unit_code), money(i.quantity),
             e(currency), money(line_total), e(currency), money(unit_price_with_tax),
             item_adjustments, e(currency), money(line_tax), e(currency), money(line_total),
             e(currency), money(line_tax), e(&i.tax_code), money(i.tax_percent),
             e(&i.description), product_identification, e(&i.tax_code),
              money(i.tax_percent), item_other_taxes, attributes, e(currency), money(i.unit_price));
        line
    }).collect()
}
fn header(
    id: &str,
    date: &str,
    company: &crate::model::Company,
    client: &crate::model::Client,
    currency: &str,
    items: &[Item],
    document_type: &str,
    operation_type: &str,
    issue_time: Option<&str>,
    due_date: Option<String>,
    legends: &[Legend],
    observation: Option<&str>,
    charges: &[AllowanceCharge],
    discounts: &[AllowanceCharge],
    installments: &[PaymentInstallment],
    prepaid: &[PrepaidPayment],
    document_references: &[DocumentReference],
    order_reference: Option<&str>,
    despatches: &[DespatchReference],
    payment_means: Option<&PaymentMeans>,
    detraccion: Option<&Detraccion>,
    perception: Option<&Perception>,
    retention: Option<&Retention>,
    delivery_address: Option<&crate::model::Address>,
    incoterm: Option<&str>,
    sales_agent: Option<&crate::model::Agent>,
    extra: &str,
) -> String {
    let (subtotal, tax) = total(items);
    let other_taxes = other_tax_total(items);
    let charge_total = adjustment_total(charges);
    let discount_total = adjustment_total(discounts);
    let prepaid_total: f64 = prepaid.iter().map(|value| value.amount).sum();
    let payable = subtotal + tax + other_taxes + charge_total - discount_total - prepaid_total;
    let global_other_taxes = global_other_tax_subtotals(items, currency);
    let allowance_total = if discount_total > 0.0 {
        format!(
            "<cbc:AllowanceTotalAmount currencyID=\"{}\">{}</cbc:AllowanceTotalAmount>",
            e(currency),
            money(discount_total)
        )
    } else {
        String::new()
    };
    let charge_total_xml = if charge_total > 0.0 {
        format!(
            "<cbc:ChargeTotalAmount currencyID=\"{}\">{}</cbc:ChargeTotalAmount>",
            e(currency),
            money(charge_total)
        )
    } else {
        String::new()
    };
    let prepaid_total_xml = if prepaid_total > 0.0 {
        format!(
            "<cbc:PrepaidAmount currencyID=\"{}\">{}</cbc:PrepaidAmount>",
            e(currency),
            money(prepaid_total)
        )
    } else {
        String::new()
    };
    let payable_xml = format!(
        "<cbc:PayableAmount currencyID=\"{}\">{}</cbc:PayableAmount>",
        e(currency),
        money(payable)
    );
    let (root, line_tag, quantity_tag) = match document_type {
        "01" => ("Invoice", "InvoiceLine", "InvoicedQuantity"),
        "07" => ("CreditNote", "CreditNoteLine", "CreditedQuantity"),
        "08" => ("DebitNote", "DebitNoteLine", "DebitedQuantity"),
        _ => ("Invoice", "InvoiceLine", "InvoicedQuantity"),
    };
    let type_code = if document_type == "01" || document_type == "03" {
        format!(
            "<cbc:InvoiceTypeCode listID=\"{}\" listAgencyName=\"PE:SUNAT\" listName=\"Tipo de Operacion\">{}</cbc:InvoiceTypeCode>",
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
            money(subtotal + tax)
        )
    } else {
        payment_terms(installments, currency)
    };
    let payment_details =
        payment_extras(payment_means, detraccion, perception, retention, currency);
    let delivery_details = delivery_extras(delivery_address, incoterm, sales_agent);
    let optional = format!(
        "{}{}{}{}",
        issue_time
            .map(|value| format!("<cbc:IssueTime>{}</cbc:IssueTime>", e(value)))
            .unwrap_or_default(),
        due_date
            .map(|value| format!("<cbc:DueDate>{value}</cbc:DueDate>"))
            .unwrap_or_default(),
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
        references(document_references),
        advanced_references(order_reference, despatches),
        prepaid_payments(prepaid, currency)
    );
    let rendered_lines = lines(items, line_tag, quantity_tag, currency);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<{root} xmlns="urn:oasis:names:specification:ubl:schema:xsd:{root}-2" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
 <ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.1</cbc:UBLVersionID><cbc:CustomizationID>2.0</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:IssueDate>{}</cbc:IssueDate>{}{}<cbc:DocumentCurrencyCode>{}</cbc:DocumentCurrencyCode>{}{}<cac:AccountingSupplierParty>{}</cac:AccountingSupplierParty>{}{}{}<cac:TaxTotal><cbc:TaxAmount currencyID="{}">{}</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID="{}">{}</cbc:TaxableAmount><cbc:TaxAmount currencyID="{}">{}</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:TaxExemptionReasonCode>10</cbc:TaxExemptionReasonCode><cac:TaxScheme><cbc:ID>1000</cbc:ID><cbc:Name>IGV</cbc:Name><cbc:TaxTypeCode>VAT</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>{}</cac:TaxTotal><cac:{monetary_tag}><cbc:LineExtensionAmount currencyID="{}">{}</cbc:LineExtensionAmount><cbc:TaxInclusiveAmount currencyID="{}">{}</cbc:TaxInclusiveAmount>{}{}{}{payable_xml}</cac:{monetary_tag}>{rendered_lines}</Invoice>"#,
         e(id),
         date,
         type_code,
         optional,
          e(currency),
          document_extras,
        extra,
        party(company),
        client_party(client),
            format!("{delivery_details}{payment_details}{payment_terms}"),
         allowance_charges(charges, discounts, currency),
        e(currency),
         money(tax + other_taxes),
        e(currency),
        money(subtotal),
         e(currency),
         money(tax),
          global_other_taxes,
          e(currency),
          money(subtotal),
          e(currency),
          money(subtotal + tax),
           allowance_total,
           charge_total_xml,
           prepaid_total_xml,
    )
    .replace("</Invoice>", &format!("</{root}>"))
}

impl Document for Invoice {
    fn id(&self) -> &str {
        &self.id
    }
    fn filename(&self) -> String {
        format!("{}-{}-{}", self.company.ruc, self.document_type, self.id)
    }
    fn xml(&self) -> Result<String> {
        let date = self.issue_date.format("%Y-%m-%d").to_string();
        Ok(header(
            &self.id,
            &date,
            &self.company,
            &self.client,
            &self.currency,
            &self.items,
            &self.document_type,
            &self.operation_type,
            self.issue_time.as_deref(),
            self.due_date
                .map(|date| date.format("%Y-%m-%d").to_string()),
            &self.legends,
            self.observation.as_deref(),
            &self.charges,
            &self.discounts,
            &self.installments,
            &self.prepaid_payments,
            &self.references,
            self.order_reference.as_deref(),
            &self.despatches,
            self.payment_means.as_ref(),
            self.detraccion.as_ref(),
            self.perception.as_ref(),
            self.retention.as_ref(),
            self.delivery_address.as_ref(),
            self.incoterm.as_deref(),
            self.sales_agent.as_ref(),
            "",
        ))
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
        let date = self.issue_date.format("%Y-%m-%d").to_string();
        let code = match self.kind {
            crate::model::NoteKind::Credit => "07",
            crate::model::NoteKind::Debit => "08",
        };
        let extra = format!("<cac:DiscrepancyResponse><cbc:ReferenceID>{}</cbc:ReferenceID><cbc:ResponseCode>01</cbc:ResponseCode><cbc:Description>{}</cbc:Description></cac:DiscrepancyResponse><cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>{}</cbc:ID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode></cac:InvoiceDocumentReference></cac:BillingReference>",
            e(&self.reference_id), e(&self.reason), e(&self.reference_id), e(&self.reference_type));
        Ok(header(
            &self.id,
            &date,
            &self.company,
            &self.client,
            &self.currency,
            &self.items,
            code,
            &self.operation_type,
            self.issue_time.as_deref(),
            None,
            &self.legends,
            self.observation.as_deref(),
            &self.charges,
            &self.discounts,
            &self.installments,
            &self.prepaid_payments,
            &self.references,
            self.order_reference.as_deref(),
            &self.despatches,
            self.payment_means.as_ref(),
            self.detraccion.as_ref(),
            self.perception.as_ref(),
            self.retention.as_ref(),
            self.delivery_address.as_ref(),
            self.incoterm.as_deref(),
            self.sales_agent.as_ref(),
            &extra,
        ))
    }
}

impl Document for Voided {
    fn id(&self) -> &str {
        &self.xml_id
    }
    fn filename(&self) -> String {
        format!("{}-RA-{}", self.company.ruc, self.xml_id)
    }
    fn xml(&self) -> Result<String> {
        let details = self.details.iter().enumerate().map(|(index, detail)| format!(
            "<sac:VoidedDocumentsLine><cbc:LineID>{}</cbc:LineID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><sac:DocumentSerialID>{}</sac:DocumentSerialID><sac:DocumentNumberID>{}</sac:DocumentNumberID><sac:VoidReasonDescription>{}</sac:VoidReasonDescription></sac:VoidedDocumentsLine>",
            index + 1, e(&detail.document_type), e(&detail.serie), detail.correlativo, e(&detail.reason)
        )).collect::<String>();
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><VoidedDocuments xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:VoidedDocuments-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1" xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.0</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:ReferenceDate>{}</cbc:ReferenceDate><cbc:IssueDate>{}</cbc:IssueDate><cac:AccountingSupplierParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>6</cbc:AdditionalAccountID><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingSupplierParty>{}</VoidedDocuments>"#,
            format!("RA-{}", self.xml_id),
            self.generation_date,
            self.communication_date,
            e(&self.company.ruc),
            e(&self.company.name),
            details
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
        let details = self.details.iter().enumerate().map(|(index, detail)| {
            let customer = match (&detail.customer_document_number, &detail.customer_document_type) {
                (Some(number), Some(kind)) => format!("<cac:AccountingCustomerParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>{}</cbc:AdditionalAccountID>{}</cac:AccountingCustomerParty>", e(number), e(kind), detail.customer_name.as_ref().map(|name| format!("<cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party>", e(name))).unwrap_or_default()),
                _ => String::new(),
            };
            format!("<sac:SummaryDocumentsLine><cbc:LineID>{}</cbc:LineID><cbc:DocumentTypeCode>{}</cbc:DocumentTypeCode><cbc:ID>{}</cbc:ID>{}<cac:Status><cbc:ConditionCode>{}</cbc:ConditionCode></cac:Status><sac:TotalAmount currencyID=\"{}\">{:.2}</sac:TotalAmount><sac:BillingPayment><cbc:PaidAmount currencyID=\"{}\">{:.2}</cbc:PaidAmount><cbc:InstructionID>01</cbc:InstructionID></sac:BillingPayment><cac:TaxTotal><cbc:TaxAmount currencyID=\"{}\">{:.2}</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxAmount currencyID=\"{}\">{:.2}</cbc:TaxAmount><cac:TaxCategory><cbc:Percent>{:.2}</cbc:Percent><cac:TaxScheme><cbc:ID>1000</cbc:ID><cbc:Name>IGV</cbc:Name><cbc:TaxTypeCode>VAT</cbc:TaxTypeCode></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal></sac:SummaryDocumentsLine>",
                index + 1, e(&detail.document_type), e(&detail.id), customer, e(&detail.status), e(&self.currency), detail.total, e(&self.currency), detail.taxable, e(&self.currency), detail.igv, e(&self.currency), detail.igv, detail.igv_percent)
        }).collect::<String>();
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><SummaryDocuments xmlns="urn:sunat:names:specification:ubl:peru:schema:xsd:SummaryDocuments-1" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sac="urn:sunat:names:specification:ubl:peru:schema:xsd:SunatAggregateComponents-1" xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:UBLVersionID>2.0</cbc:UBLVersionID><cbc:CustomizationID>1.1</cbc:CustomizationID><cbc:ID>{}</cbc:ID><cbc:ReferenceDate>{}</cbc:ReferenceDate><cbc:IssueDate>{}</cbc:IssueDate><cac:AccountingSupplierParty><cbc:CustomerAssignedAccountID>{}</cbc:CustomerAssignedAccountID><cbc:AdditionalAccountID>6</cbc:AdditionalAccountID><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>{}</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingSupplierParty>{}</SummaryDocuments>"#,
            format!("RC-{}", self.xml_id),
            self.generation_date,
            self.summary_date,
            e(&self.company.ruc),
            e(&self.company.name),
            details
        ))
    }
}
