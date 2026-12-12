use crate::{
    catalog::DocumentType,
    error::{GreenterError, Result},
    model::{Address, Invoice, Note, NoteKind, Perception, Retention},
    parse::ParsedDocument,
    ubl::{line_amounts, money, sale_totals},
};
use askama::Template;
use qrcode::{render::svg, QrCode};

/// Page format for the printed representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFormat {
    A4,
    Ticket80,
}

/// Options for the HTML report.
#[derive(Debug, Clone)]
pub struct ReportOptions {
    pub format: PageFormat,
    /// `ds:DigestValue` of the signed XML. Required to include the QR code.
    pub digest_value: Option<String>,
}

impl Default for ReportOptions {
    fn default() -> Self {
        Self {
            format: PageFormat::A4,
            digest_value: None,
        }
    }
}

impl ReportOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn format(mut self, value: PageFormat) -> Self {
        self.format = value;
        self
    }

    pub fn digest_value(mut self, value: impl Into<String>) -> Self {
        self.digest_value = Some(value.into());
        self
    }

    fn page_class(&self) -> &'static str {
        match self.format {
            PageFormat::A4 => "a4",
            PageFormat::Ticket80 => "ticket",
        }
    }
}

struct LineView {
    index: usize,
    description: String,
    quantity: String,
    unit_code: String,
    unit_price: String,
    line_total: String,
    igv: String,
}

#[derive(Template)]
#[template(path = "report/sale.html")]
struct SaleTemplate {
    title: String,
    page_class: &'static str,
    document_id: String,
    issue_date: String,
    issue_time: String,
    has_issue_time: bool,
    due_date: String,
    has_due_date: bool,
    currency: String,
    company_name: String,
    company_ruc: String,
    company_address: String,
    has_company_address: bool,
    client_name: String,
    client_document: String,
    client_address: String,
    has_client_address: bool,
    is_note: bool,
    reference: String,
    reason: String,
    lines: Vec<LineView>,
    subtotal: String,
    discount: String,
    has_discount: bool,
    charge: String,
    has_charge: bool,
    igv: String,
    prepaid: String,
    has_prepaid: bool,
    total: String,
    legend: String,
    has_legend: bool,
    observation: String,
    has_observation: bool,
    qr_svg: String,
    has_qr: bool,
}

struct RetentionDetailView {
    document_type: String,
    document_id: String,
    issue_date: String,
    total: String,
    retained: String,
    payable: String,
}

#[derive(Template)]
#[template(path = "report/retention.html")]
struct RetentionTemplate {
    title: String,
    page_class: &'static str,
    document_id: String,
    issue_date: String,
    issue_time: String,
    has_issue_time: bool,
    company_name: String,
    company_ruc: String,
    company_address: String,
    has_company_address: bool,
    provider_name: String,
    provider_document: String,
    provider_address: String,
    has_provider_address: bool,
    regime: String,
    percent: String,
    details: Vec<RetentionDetailView>,
    retained: String,
    has_rounding: bool,
    rounding: String,
    paid: String,
    observation: String,
    has_observation: bool,
}

struct PerceptionDetailView {
    document_type: String,
    document_id: String,
    issue_date: String,
    total: String,
    perceived: String,
    collectible: String,
}

#[derive(Template)]
#[template(path = "report/perception.html")]
struct PerceptionTemplate {
    title: String,
    page_class: &'static str,
    document_id: String,
    issue_date: String,
    issue_time: String,
    has_issue_time: bool,
    company_name: String,
    company_ruc: String,
    company_address: String,
    has_company_address: bool,
    provider_name: String,
    provider_document: String,
    provider_address: String,
    has_provider_address: bool,
    regime: String,
    percent: String,
    details: Vec<PerceptionDetailView>,
    perceived: String,
    has_rounding: bool,
    rounding: String,
    collected: String,
    observation: String,
    has_observation: bool,
}

/// Renders an invoice or receipt as HTML.
pub fn render_invoice(invoice: &Invoice, options: &ReportOptions) -> Result<String> {
    render_sale(invoice, options)
}

/// Renders a receipt (boleta) as HTML.
pub fn render_receipt(invoice: &Invoice, options: &ReportOptions) -> Result<String> {
    render_sale(invoice, options)
}

fn render_sale(invoice: &Invoice, options: &ReportOptions) -> Result<String> {
    let title = match invoice.document_type {
        DocumentType::Invoice => "FACTURA ELECTRÓNICA",
        DocumentType::Receipt => "BOLETA DE VENTA ELECTRÓNICA",
        _ => "COMPROBANTE ELECTRÓNICO",
    };
    let amounts = sale_totals(
        &invoice.items,
        &invoice.charges,
        &invoice.discounts,
        &invoice.prepaid_payments,
    )?;
    let lines = invoice
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let line = line_amounts(item);
            LineView {
                index: index + 1,
                description: item.description.clone(),
                quantity: quantity(item.quantity),
                unit_code: item.unit_code.clone(),
                unit_price: money(item.unit_price),
                line_total: money(line.subtotal),
                igv: money(line.igv),
            }
        })
        .collect();
    let legend = invoice.legend_1000()?.value;
    let qr_svg = match &options.digest_value {
        Some(digest) => qr_svg(&invoice.qr_string(digest)?)?,
        None => String::new(),
    };
    let company_address = format_address(invoice.company.address.as_ref());
    let client_address = format_address(invoice.client.address.as_ref());
    let template = SaleTemplate {
        title: title.into(),
        page_class: options.page_class(),
        document_id: invoice.id.clone(),
        issue_date: invoice.issue_date.to_string(),
        issue_time: invoice.issue_time.clone().unwrap_or_default(),
        has_issue_time: invoice.issue_time.is_some(),
        due_date: invoice
            .due_date
            .map(|value| value.to_string())
            .unwrap_or_default(),
        has_due_date: invoice.due_date.is_some(),
        currency: invoice.currency.code().to_owned(),
        company_name: invoice.company.name.clone(),
        company_ruc: invoice.company.ruc.clone(),
        has_company_address: company_address.is_some(),
        company_address: company_address.unwrap_or_default(),
        client_name: invoice.client.name.clone(),
        client_document: format!(
            "{} {}",
            invoice.client.document_type.code(),
            invoice.client.document_number
        ),
        has_client_address: client_address.is_some(),
        client_address: client_address.unwrap_or_default(),
        is_note: false,
        reference: String::new(),
        reason: String::new(),
        lines,
        subtotal: money(amounts.line_extension),
        discount: money(amounts.discount_total),
        has_discount: !amounts.discount_total.is_zero(),
        charge: money(amounts.charge_total),
        has_charge: !amounts.charge_total.is_zero(),
        igv: money(amounts.adjusted_tax),
        prepaid: money(amounts.prepaid_total),
        has_prepaid: !amounts.prepaid_total.is_zero(),
        total: money(amounts.payable),
        has_legend: !legend.is_empty(),
        legend,
        has_observation: invoice.observation.is_some(),
        observation: invoice.observation.clone().unwrap_or_default(),
        has_qr: !qr_svg.is_empty(),
        qr_svg,
    };
    template
        .render()
        .map_err(|error| GreenterError::Validation(format!("cannot render HTML: {error}")))
}

/// Renders a credit or debit note as HTML.
pub fn render_note(note: &Note, options: &ReportOptions) -> Result<String> {
    let title = match note.kind {
        NoteKind::Credit => "NOTA DE CRÉDITO ELECTRÓNICA",
        NoteKind::Debit => "NOTA DE DÉBITO ELECTRÓNICA",
    };
    let amounts = sale_totals(
        &note.items,
        &note.charges,
        &note.discounts,
        &note.prepaid_payments,
    )?;
    let lines = note
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let line = line_amounts(item);
            LineView {
                index: index + 1,
                description: item.description.clone(),
                quantity: quantity(item.quantity),
                unit_code: item.unit_code.clone(),
                unit_price: money(item.unit_price),
                line_total: money(line.subtotal),
                igv: money(line.igv),
            }
        })
        .collect();
    let legend = note.legend_1000()?.value;
    let qr_svg = match &options.digest_value {
        Some(digest) => qr_svg(&note.qr_string(digest)?)?,
        None => String::new(),
    };
    let company_address = format_address(note.company.address.as_ref());
    let client_address = format_address(note.client.address.as_ref());
    let template = SaleTemplate {
        title: title.into(),
        page_class: options.page_class(),
        document_id: note.id.clone(),
        issue_date: note.issue_date.to_string(),
        issue_time: note.issue_time.clone().unwrap_or_default(),
        has_issue_time: note.issue_time.is_some(),
        due_date: String::new(),
        has_due_date: false,
        currency: note.currency.code().to_owned(),
        company_name: note.company.name.clone(),
        company_ruc: note.company.ruc.clone(),
        has_company_address: company_address.is_some(),
        company_address: company_address.unwrap_or_default(),
        client_name: note.client.name.clone(),
        client_document: format!(
            "{} {}",
            note.client.document_type.code(),
            note.client.document_number
        ),
        has_client_address: client_address.is_some(),
        client_address: client_address.unwrap_or_default(),
        is_note: true,
        reference: note.reference_id.clone(),
        reason: note.reason.clone(),
        lines,
        subtotal: money(amounts.line_extension),
        discount: money(amounts.discount_total),
        has_discount: !amounts.discount_total.is_zero(),
        charge: money(amounts.charge_total),
        has_charge: !amounts.charge_total.is_zero(),
        igv: money(amounts.adjusted_tax),
        prepaid: money(amounts.prepaid_total),
        has_prepaid: !amounts.prepaid_total.is_zero(),
        total: money(amounts.payable),
        has_legend: !legend.is_empty(),
        legend,
        has_observation: note.observation.is_some(),
        observation: note.observation.clone().unwrap_or_default(),
        has_qr: !qr_svg.is_empty(),
        qr_svg,
    };
    template
        .render()
        .map_err(|error| GreenterError::Validation(format!("cannot render HTML: {error}")))
}

/// Renders a withholding receipt as HTML.
pub fn render_retention(retention: &Retention, options: &ReportOptions) -> Result<String> {
    let company_address = format_address(retention.company.address.as_ref());
    let provider_address = format_address(retention.provider.address.as_ref());
    let details = retention
        .details
        .iter()
        .map(|detail| RetentionDetailView {
            document_type: detail.document_type.clone(),
            document_id: detail.document_id.clone(),
            issue_date: detail.issue_date.to_string(),
            total: money(detail.total_amount),
            retained: money(detail.retained_amount.unwrap_or_default()),
            payable: money(detail.payable_amount.unwrap_or_default()),
        })
        .collect();
    RetentionTemplate {
        title: "COMPROBANTE DE RETENCIÓN".into(),
        page_class: options.page_class(),
        document_id: retention.id.clone(),
        issue_date: retention.issue_date.to_string(),
        issue_time: retention.issue_time.clone().unwrap_or_default(),
        has_issue_time: retention.issue_time.is_some(),
        company_name: retention.company.name.clone(),
        company_ruc: retention.company.ruc.clone(),
        has_company_address: company_address.is_some(),
        company_address: company_address.unwrap_or_default(),
        provider_name: retention.provider.name.clone(),
        provider_document: format!(
            "{} {}",
            retention.provider.document_type.code(),
            retention.provider.document_number
        ),
        has_provider_address: provider_address.is_some(),
        provider_address: provider_address.unwrap_or_default(),
        regime: retention.regime.clone(),
        percent: money(retention.percent),
        details,
        retained: money(retention.retained_amount),
        has_rounding: retention.rounding.is_some(),
        rounding: retention.rounding.map(money).unwrap_or_default(),
        paid: money(retention.paid_amount),
        has_observation: retention.observation.is_some(),
        observation: retention.observation.clone().unwrap_or_default(),
    }
    .render()
    .map_err(|error| GreenterError::Validation(format!("cannot render HTML: {error}")))
}

/// Renders a perception receipt as HTML.
pub fn render_perception(perception: &Perception, options: &ReportOptions) -> Result<String> {
    let company_address = format_address(perception.company.address.as_ref());
    let provider_address = format_address(perception.provider.address.as_ref());
    let details = perception
        .details
        .iter()
        .map(|detail| PerceptionDetailView {
            document_type: detail.document_type.clone(),
            document_id: detail.document_id.clone(),
            issue_date: detail.issue_date.to_string(),
            total: money(detail.total_amount),
            perceived: money(detail.perceived_amount.unwrap_or_default()),
            collectible: money(detail.collectible_amount.unwrap_or_default()),
        })
        .collect();
    PerceptionTemplate {
        title: "COMPROBANTE DE PERCEPCIÓN".into(),
        page_class: options.page_class(),
        document_id: perception.id.clone(),
        issue_date: perception.issue_date.to_string(),
        issue_time: perception.issue_time.clone().unwrap_or_default(),
        has_issue_time: perception.issue_time.is_some(),
        company_name: perception.company.name.clone(),
        company_ruc: perception.company.ruc.clone(),
        has_company_address: company_address.is_some(),
        company_address: company_address.unwrap_or_default(),
        provider_name: perception.provider.name.clone(),
        provider_document: format!(
            "{} {}",
            perception.provider.document_type.code(),
            perception.provider.document_number
        ),
        has_provider_address: provider_address.is_some(),
        provider_address: provider_address.unwrap_or_default(),
        regime: perception.regime.clone(),
        percent: money(perception.percent),
        details,
        perceived: money(perception.perceived_amount),
        has_rounding: perception.rounding.is_some(),
        rounding: perception.rounding.map(money).unwrap_or_default(),
        collected: money(perception.collected_amount),
        has_observation: perception.observation.is_some(),
        observation: perception.observation.clone().unwrap_or_default(),
    }
    .render()
    .map_err(|error| GreenterError::Validation(format!("cannot render HTML: {error}")))
}

/// Renders a parsed document as HTML.
pub fn render_document(document: &ParsedDocument, options: &ReportOptions) -> Result<String> {
    match document {
        ParsedDocument::Invoice(invoice) | ParsedDocument::Receipt(invoice) => {
            render_sale(invoice, options)
        }
        ParsedDocument::Note(note) => render_note(note, options),
        ParsedDocument::Retention(retention) => render_retention(retention, options),
        ParsedDocument::Perception(perception) => render_perception(perception, options),
        ParsedDocument::Summary(_) => Err(GreenterError::Validation(
            "HTML report is not available for daily summaries".into(),
        )),
        ParsedDocument::Voided(_) | ParsedDocument::Reversion(_) => Err(GreenterError::Validation(
            "HTML report is not available for voided documents".into(),
        )),
    }
}

fn quantity(value: rust_decimal::Decimal) -> String {
    format!("{:.*}", value.scale().max(2) as usize, value)
}

fn format_address(address: Option<&Address>) -> Option<String> {
    let address = address?;
    let mut parts = Vec::new();
    if let Some(ubigeo) = &address.ubigeo {
        parts.push(ubigeo.as_str());
    }
    if !address.street.is_empty() {
        parts.push(address.street.as_str());
    }
    if let Some(city) = &address.city {
        parts.push(city.as_str());
    }
    if let Some(subdivision) = &address.country_subdivision {
        parts.push(subdivision.as_str());
    }
    if !address.country.is_empty() {
        parts.push(address.country.as_str());
    }
    Some(parts.join(" - "))
}

fn qr_svg(payload: &str) -> Result<String> {
    let code = QrCode::new(payload.as_bytes())
        .map_err(|error| GreenterError::Validation(format!("cannot generate QR: {error}")))?;
    Ok(code.render::<svg::Color>().min_dimensions(160, 160).build())
}
