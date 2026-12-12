use crate::{
    catalog::DocumentType,
    error::{GreenterError, Result},
    model::{Address, Invoice, Note, NoteKind, Perception, Retention},
    parse::ParsedDocument,
    ubl::{line_amounts, money, sale_totals},
};
use askama::Template;
use qrcode::{render::svg, QrCode};

#[cfg(feature = "pdf")]
use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, TextItem,
};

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
    render_template(invoice_view(invoice, options)?)
}

/// Renders a receipt (boleta) as HTML.
pub fn render_receipt(invoice: &Invoice, options: &ReportOptions) -> Result<String> {
    render_template(invoice_view(invoice, options)?)
}

fn invoice_view(invoice: &Invoice, options: &ReportOptions) -> Result<SaleTemplate> {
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
    Ok(template)
}

/// Renders a credit or debit note as HTML.
pub fn render_note(note: &Note, options: &ReportOptions) -> Result<String> {
    render_template(note_view(note, options)?)
}

fn note_view(note: &Note, options: &ReportOptions) -> Result<SaleTemplate> {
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
    Ok(template)
}

/// Renders a withholding receipt as HTML.
pub fn render_retention(retention: &Retention, options: &ReportOptions) -> Result<String> {
    render_template(retention_view(retention, options)?)
}

fn retention_view(retention: &Retention, options: &ReportOptions) -> Result<RetentionTemplate> {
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
    Ok(RetentionTemplate {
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
    })
}

/// Renders a perception receipt as HTML.
pub fn render_perception(perception: &Perception, options: &ReportOptions) -> Result<String> {
    render_template(perception_view(perception, options)?)
}

fn perception_view(perception: &Perception, options: &ReportOptions) -> Result<PerceptionTemplate> {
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
    Ok(PerceptionTemplate {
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
    })
}

fn render_template<T: Template>(template: T) -> Result<String> {
    template
        .render()
        .map_err(|error| GreenterError::Validation(format!("cannot render HTML: {error}")))
}

/// Renders a parsed document as HTML.
pub fn render_document(document: &ParsedDocument, options: &ReportOptions) -> Result<String> {
    match document {
        ParsedDocument::Invoice(invoice) | ParsedDocument::Receipt(invoice) => {
            render_template(invoice_view(invoice, options)?)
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

#[cfg(feature = "pdf")]
struct PdfPainter {
    ops: Vec<Op>,
    y: f32,
    margin: f32,
    width: f32,
    height: f32,
}

#[cfg(feature = "pdf")]
impl PdfPainter {
    fn new(format: PageFormat) -> Self {
        let (width, height, margin) = match format {
            PageFormat::A4 => (210.0, 297.0, 14.0),
            PageFormat::Ticket80 => (80.0, 300.0, 4.0),
        };
        Self {
            ops: vec![Op::StartTextSection],
            y: height - margin,
            margin,
            width,
            height,
        }
    }

    fn line(&mut self, text: &str, size: f32, bold: bool) {
        if self.y < self.margin {
            return;
        }
        let font = if bold {
            BuiltinFont::HelveticaBold
        } else {
            BuiltinFont::Helvetica
        };
        self.ops.push(Op::SetTextCursor {
            pos: Point::new(Mm(self.margin), Mm(self.y)),
        });
        self.ops.push(Op::SetFont {
            font: PdfFontHandle::Builtin(font),
            size: Pt(size),
        });
        self.ops.push(Op::ShowText {
            items: vec![TextItem::Text(self.fit(text, size))],
        });
        self.y -= size * 0.45;
    }

    fn gap(&mut self, millimeters: f32) {
        self.y -= millimeters;
    }

    fn fit(&self, text: &str, size: f32) -> String {
        let max = (((self.width - 2.0 * self.margin) / (size * 0.18)).max(12.0)) as usize;
        let mut output = String::new();
        let mut count = 0;
        for character in text.chars() {
            if character == '\n' {
                output.push(' ');
            } else if count < max {
                output.push(character);
                count += 1;
            } else {
                output.push_str("...");
                break;
            }
        }
        output
    }

    fn finish(mut self, title: &str) -> Vec<u8> {
        self.ops.push(Op::EndTextSection);
        let mut document = PdfDocument::new(title);
        document.with_pages(vec![PdfPage::new(
            Mm(self.width),
            Mm(self.height),
            self.ops,
        )]);
        let mut warnings = Vec::new();
        document.save(&PdfSaveOptions::default(), &mut warnings)
    }
}

#[cfg(feature = "pdf")]
/// Renders an invoice or receipt as PDF.
pub fn render_pdf_invoice(invoice: &Invoice, options: &ReportOptions) -> Result<Vec<u8>> {
    pdf_sale(&invoice_view(invoice, options)?, options)
}

#[cfg(feature = "pdf")]
/// Renders a receipt (boleta) as PDF.
pub fn render_pdf_receipt(invoice: &Invoice, options: &ReportOptions) -> Result<Vec<u8>> {
    pdf_sale(&invoice_view(invoice, options)?, options)
}

#[cfg(feature = "pdf")]
/// Renders a credit or debit note as PDF.
pub fn render_pdf_note(note: &Note, options: &ReportOptions) -> Result<Vec<u8>> {
    pdf_sale(&note_view(note, options)?, options)
}

#[cfg(feature = "pdf")]
/// Renders a withholding receipt as PDF.
pub fn render_pdf_retention(retention: &Retention, options: &ReportOptions) -> Result<Vec<u8>> {
    let view = retention_view(retention, options)?;
    let mut pdf = PdfPainter::new(options.format);
    pdf.line(&view.company_name, 13.0, true);
    pdf.line(&format!("RUC {}", view.company_ruc), 8.0, false);
    if view.has_company_address {
        pdf.line(&view.company_address, 7.0, false);
    }
    pdf.gap(3.0);
    pdf.line(&view.title, 11.0, true);
    pdf.line(
        &format!(
            "{}  Fecha: {}{}",
            view.document_id,
            view.issue_date,
            if view.has_issue_time {
                format!(" {}", view.issue_time)
            } else {
                String::new()
            }
        ),
        8.0,
        false,
    );
    pdf.line(
        &format!("Régimen {} · Tasa {}%", view.regime, view.percent),
        8.0,
        false,
    );
    pdf.gap(2.0);
    pdf.line(&format!("Proveedor: {}", view.provider_name), 8.0, false);
    pdf.line(
        &format!("Documento: {}", view.provider_document),
        8.0,
        false,
    );
    if view.has_provider_address {
        pdf.line(&view.provider_address, 7.0, false);
    }
    pdf.gap(2.0);
    pdf.line(
        "DOCUMENTO        EMISIÓN      TOTAL    RETENIDO      NETO",
        7.0,
        true,
    );
    for detail in &view.details {
        pdf.line(
            &format!(
                "{} {}   {}   {}   {}   {}",
                detail.document_type,
                detail.document_id,
                detail.issue_date,
                detail.total,
                detail.retained,
                detail.payable
            ),
            7.0,
            false,
        );
    }
    pdf.gap(2.0);
    pdf.line(&format!("Total retenido: {}", view.retained), 8.0, false);
    if view.has_rounding {
        pdf.line(&format!("Redondeo: {}", view.rounding), 8.0, false);
    }
    pdf.line(&format!("TOTAL PAGADO: {}", view.paid), 10.0, true);
    if view.has_observation {
        pdf.line(&view.observation, 7.0, false);
    }
    Ok(pdf.finish(&view.title))
}

#[cfg(feature = "pdf")]
/// Renders a perception receipt as PDF.
pub fn render_pdf_perception(perception: &Perception, options: &ReportOptions) -> Result<Vec<u8>> {
    let view = perception_view(perception, options)?;
    let mut pdf = PdfPainter::new(options.format);
    pdf.line(&view.company_name, 13.0, true);
    pdf.line(&format!("RUC {}", view.company_ruc), 8.0, false);
    if view.has_company_address {
        pdf.line(&view.company_address, 7.0, false);
    }
    pdf.gap(3.0);
    pdf.line(&view.title, 11.0, true);
    pdf.line(
        &format!(
            "{}  Fecha: {}{}",
            view.document_id,
            view.issue_date,
            if view.has_issue_time {
                format!(" {}", view.issue_time)
            } else {
                String::new()
            }
        ),
        8.0,
        false,
    );
    pdf.line(
        &format!("Régimen {} · Tasa {}%", view.regime, view.percent),
        8.0,
        false,
    );
    pdf.gap(2.0);
    pdf.line(&format!("Proveedor: {}", view.provider_name), 8.0, false);
    pdf.line(
        &format!("Documento: {}", view.provider_document),
        8.0,
        false,
    );
    if view.has_provider_address {
        pdf.line(&view.provider_address, 7.0, false);
    }
    pdf.gap(2.0);
    pdf.line(
        "DOCUMENTO        EMISIÓN      TOTAL   PERCIBIDO    COBRADO",
        7.0,
        true,
    );
    for detail in &view.details {
        pdf.line(
            &format!(
                "{} {}   {}   {}   {}   {}",
                detail.document_type,
                detail.document_id,
                detail.issue_date,
                detail.total,
                detail.perceived,
                detail.collectible
            ),
            7.0,
            false,
        );
    }
    pdf.gap(2.0);
    pdf.line(&format!("Total percibido: {}", view.perceived), 8.0, false);
    if view.has_rounding {
        pdf.line(&format!("Redondeo: {}", view.rounding), 8.0, false);
    }
    pdf.line(&format!("TOTAL COBRADO: {}", view.collected), 10.0, true);
    if view.has_observation {
        pdf.line(&view.observation, 7.0, false);
    }
    Ok(pdf.finish(&view.title))
}

#[cfg(feature = "pdf")]
/// Renders a parsed document as PDF.
pub fn render_pdf_document(document: &ParsedDocument, options: &ReportOptions) -> Result<Vec<u8>> {
    match document {
        ParsedDocument::Invoice(invoice) | ParsedDocument::Receipt(invoice) => {
            render_pdf_invoice(invoice, options)
        }
        ParsedDocument::Note(note) => render_pdf_note(note, options),
        ParsedDocument::Retention(retention) => render_pdf_retention(retention, options),
        ParsedDocument::Perception(perception) => render_pdf_perception(perception, options),
        ParsedDocument::Summary(_) | ParsedDocument::Voided(_) | ParsedDocument::Reversion(_) => {
            Err(GreenterError::Validation(
                "PDF report is not available for this document".into(),
            ))
        }
    }
}

#[cfg(feature = "pdf")]
fn pdf_sale(view: &SaleTemplate, options: &ReportOptions) -> Result<Vec<u8>> {
    let mut pdf = PdfPainter::new(options.format);
    pdf.line(&view.company_name, 13.0, true);
    pdf.line(&format!("RUC {}", view.company_ruc), 8.0, false);
    if view.has_company_address {
        pdf.line(&view.company_address, 7.0, false);
    }
    pdf.gap(3.0);
    pdf.line(&view.title, 11.0, true);
    pdf.line(
        &format!(
            "{}  Fecha: {}{}",
            view.document_id,
            view.issue_date,
            if view.has_issue_time {
                format!(" {}", view.issue_time)
            } else {
                String::new()
            }
        ),
        8.0,
        false,
    );
    if view.has_due_date {
        pdf.line(&format!("Vencimiento: {}", view.due_date), 8.0, false);
    }
    pdf.line(&format!("Moneda: {}", view.currency), 8.0, false);
    pdf.gap(2.0);
    pdf.line(&format!("Cliente: {}", view.client_name), 8.0, false);
    pdf.line(&format!("Documento: {}", view.client_document), 8.0, false);
    if view.is_note {
        pdf.line(&format!("Referencia: {}", view.reference), 8.0, false);
        pdf.line(&format!("Motivo: {}", view.reason), 8.0, false);
    }
    pdf.gap(2.0);
    pdf.line(
        "#  DESCRIPCIÓN                    CANT.   V.UNIT.   TOTAL   IGV",
        7.0,
        true,
    );
    for line in &view.lines {
        pdf.line(
            &format!(
                "{}  {}  {} {}  {}  {}  {}",
                line.index,
                line.description,
                line.quantity,
                line.unit_code,
                line.unit_price,
                line.line_total,
                line.igv
            ),
            7.0,
            false,
        );
    }
    pdf.gap(2.0);
    pdf.line(&format!("Subtotal: {}", view.subtotal), 8.0, false);
    if view.has_discount {
        pdf.line(&format!("Descuentos: -{}", view.discount), 8.0, false);
    }
    if view.has_charge {
        pdf.line(&format!("Cargos: {}", view.charge), 8.0, false);
    }
    pdf.line(&format!("IGV: {}", view.igv), 8.0, false);
    if view.has_prepaid {
        pdf.line(&format!("Anticipos: -{}", view.prepaid), 8.0, false);
    }
    pdf.line(&format!("TOTAL A PAGAR: {}", view.total), 10.0, true);
    if view.has_legend {
        pdf.line(&view.legend, 7.0, false);
    }
    if view.has_observation {
        pdf.line(&view.observation, 7.0, false);
    }
    if let Some(digest) = &options.digest_value {
        pdf.line(&format!("Valor resumen: {digest}"), 6.0, false);
    }
    Ok(pdf.finish(&view.title))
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
