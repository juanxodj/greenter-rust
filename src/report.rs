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
    BuiltinFont, Color as PdfColor, Mm, Op, PaintMode, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, Rect, Rgb, TextItem, TextMatrix, WindingOrder,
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
    format: PageFormat,
    pages: Vec<Vec<PdfElement>>,
    current: Vec<PdfElement>,
    ty: f32,
    margin: f32,
    width: f32,
    fixed_height: Option<f32>,
    ink: (f32, f32, f32),
}

#[cfg(feature = "pdf")]
const DARK: (f32, f32, f32) = (0.09, 0.13, 0.16);
#[cfg(feature = "pdf")]
const MUTED: (f32, f32, f32) = (0.34, 0.40, 0.45);
#[cfg(feature = "pdf")]
const WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);
#[cfg(feature = "pdf")]
const PALE: (f32, f32, f32) = (0.97, 0.98, 0.98);
#[cfg(feature = "pdf")]
const BORDER: (f32, f32, f32) = (0.84, 0.87, 0.87);

#[cfg(feature = "pdf")]
enum PdfElement {
    Text {
        x: f32,
        ty: f32,
        text: String,
        size: f32,
        bold: bool,
        color: (f32, f32, f32),
    },
    Rect {
        x: f32,
        ty: f32,
        width: f32,
        height: f32,
        color: (f32, f32, f32),
    },
}

#[cfg(feature = "pdf")]
impl PdfPainter {
    fn new(format: PageFormat) -> Self {
        let (width, fixed_height, margin) = match format {
            PageFormat::A4 => (210.0, Some(297.0), 14.0),
            PageFormat::Ticket80 => (80.0, None, 4.0),
        };
        let start = margin;
        Self {
            format,
            pages: Vec::new(),
            current: Vec::new(),
            ty: start,
            margin,
            width,
            fixed_height,
            ink: DARK,
        }
    }

    fn ensure_space(&mut self, needed: f32) {
        let Some(height) = self.fixed_height else {
            return;
        };
        if self.ty + needed > height - self.margin {
            self.pages.push(std::mem::take(&mut self.current));
            self.ty = self.margin;
        }
    }

    fn line(&mut self, text: &str, size: f32, bold: bool) {
        self.ensure_space(size * 0.45);
        let available = self.width - 2.0 * self.margin;
        let max = (available / (size * 0.18)).max(8.0) as usize;
        self.push_text(self.margin, text, size, bold, max);
        self.ty += size * 0.45;
    }

    fn row(&mut self, columns: &[(f32, &str)], size: f32, bold: bool) {
        self.ensure_space(size * 0.45);
        for (x, text) in columns {
            let available = self.width - self.margin - *x;
            let max = (available / (size * 0.18)).max(4.0) as usize;
            self.push_text(*x, text, size, bold, max);
        }
        self.ty += size * 0.45;
    }

    fn wrapped_row(
        &mut self,
        index: usize,
        description: &str,
        quantity: &str,
        unit_price: &str,
        line_total: &str,
        igv: &str,
    ) {
        if self.format == PageFormat::Ticket80 {
            for (position, chunk) in wrap_words(description, 33).iter().enumerate() {
                self.ensure_space(3.4);
                if position == 0 {
                    self.push_text(4.0, &index.to_string(), 7.0, false, 4);
                }
                self.push_text(9.0, chunk, 7.0, false, 33);
                self.ty += 3.4;
            }
            self.line(
                &format!("Cant.: {quantity}   V.Unit.: {unit_price}"),
                6.0,
                false,
            );
            self.line(
                &format!("Valor venta: {line_total}   IGV: {igv}"),
                6.0,
                false,
            );
            self.ensure_space(1.5);
            self.band(self.ty + 0.3, 0.2, BORDER);
            self.gap(1.5);
            return;
        }
        let (index_x, description_x, quantity_x, unit_x, total_x, igv_x) =
            sale_columns(self.format);
        let size = 7.0;
        let description_width = quantity_x - description_x - 1.0;
        let max = (description_width / (size * 0.18)).max(8.0) as usize;
        let chunks = wrap_words(description, max);
        for (position, chunk) in chunks.iter().enumerate() {
            self.ensure_space(size * 0.45);
            if position == 0 {
                self.push_text(index_x, &index.to_string(), size, false, 4);
            }
            self.push_text(description_x, chunk, size, false, max);
            if position == 0 {
                self.push_text(quantity_x, quantity, size, false, 10);
                self.push_text(unit_x, unit_price, size, false, 12);
                self.push_text(total_x, line_total, size, false, 12);
                self.push_text(igv_x, igv, size, false, 8);
            }
            self.ty += size * 0.45;
        }
        self.ensure_space(1.5);
        self.band(self.ty + 0.3, 0.2, BORDER);
        self.gap(1.5);
    }

    fn gap(&mut self, millimeters: f32) {
        self.ty += millimeters;
    }

    fn push_text(&mut self, x: f32, text: &str, size: f32, bold: bool, max: usize) {
        self.current.push(PdfElement::Text {
            x,
            ty: self.ty,
            text: fit(text, max),
            size,
            bold,
            color: self.ink,
        });
    }

    fn band(&mut self, y: f32, height: f32, color: (f32, f32, f32)) {
        self.current.push(PdfElement::Rect {
            x: self.margin,
            ty: y,
            width: self.width - 2.0 * self.margin,
            height,
            color,
        });
    }

    fn rule(&mut self, color: (f32, f32, f32)) {
        self.band(self.ty, 0.4, color);
        self.gap(2.0);
    }

    fn section(&mut self, label: &str) {
        self.gap(3.0);
        self.ensure_space(8.0);
        let top = self.ty - 2.0;
        self.band(top, 8.0, PALE);
        self.ink = MUTED;
        self.line(label, 8.0, true);
        self.ink = DARK;
        self.gap(1.0);
    }

    fn table_header(&mut self, columns: &[(f32, &str)]) {
        self.ensure_space(7.0);
        self.band(self.ty - 2.0, 7.5, DARK);
        self.ink = WHITE;
        self.row(columns, 7.0, true);
        self.ink = DARK;
        self.gap(2.0);
    }

    fn total(&mut self, label: &str) {
        self.ensure_space(11.0);
        self.gap(4.0);
        self.band(self.ty - 2.0, 8.0, DARK);
        self.ink = WHITE;
        self.line(label, 10.0, true);
        self.ink = DARK;
        self.gap(2.0);
    }

    fn qr(&mut self, payload: &str, size: f32) -> Result<()> {
        let code = QrCode::new(payload.as_bytes())
            .map_err(|error| GreenterError::Validation(format!("cannot generate QR: {error}")))?;
        let modules = code.width();
        let module = size / modules as f32;
        self.ensure_space(size + 2.0);
        let x0 = self.margin;
        let y0 = self.ty;
        for (index, color) in code.to_colors().into_iter().enumerate() {
            if color == qrcode::Color::Dark {
                let row = index / modules;
                let column = index % modules;
                self.current.push(PdfElement::Rect {
                    x: x0 + column as f32 * module,
                    ty: y0 + row as f32 * module,
                    width: module,
                    height: module,
                    color: DARK,
                });
            }
        }
        self.ty += size + 2.0;
        Ok(())
    }

    fn finish(mut self, title: &str) -> Vec<u8> {
        self.pages.push(self.current);
        let height = self
            .fixed_height
            .unwrap_or_else(|| (self.ty + self.margin).max(60.0));
        let pages = self
            .pages
            .into_iter()
            .map(|elements| {
                let ops = render_elements(elements, height);
                PdfPage::new(Mm(self.width), Mm(height), ops)
            })
            .collect();
        let mut document = PdfDocument::new(title);
        document.with_pages(pages);
        let mut warnings = Vec::new();
        document.save(&PdfSaveOptions::default(), &mut warnings)
    }
}

#[cfg(feature = "pdf")]
fn sale_columns(format: PageFormat) -> (f32, f32, f32, f32, f32, f32) {
    match format {
        PageFormat::A4 => (14.0, 24.0, 118.0, 138.0, 160.0, 186.0),
        PageFormat::Ticket80 => (4.0, 9.0, 42.0, 50.0, 60.0, 70.0),
    }
}

#[cfg(feature = "pdf")]
fn wrap_words(text: &str, max: usize) -> Vec<String> {
    if text.trim().is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut chunk = String::new();
            for character in word.chars() {
                if chunk.chars().count() >= max {
                    lines.push(std::mem::take(&mut chunk));
                }
                chunk.push(character);
            }
            current = chunk;
            continue;
        }
        let separator = usize::from(!current.is_empty());
        if current.chars().count() + separator + word_len > max {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(feature = "pdf")]
fn fit(text: &str, max: usize) -> String {
    let mut output: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        output.push_str("...");
    }
    output
}

#[cfg(feature = "pdf")]
fn render_elements(elements: Vec<PdfElement>, page_height: f32) -> Vec<Op> {
    let mut ops = Vec::new();
    // Backgrounds and rules must be painted before the text they frame.
    for element in &elements {
        if let PdfElement::Rect {
            x,
            ty,
            width,
            height,
            color,
        } = element
        {
            ops.push(Op::SetFillColor {
                col: PdfColor::Rgb(Rgb::new(color.0, color.1, color.2, None)),
            });
            ops.push(Op::DrawRectangle {
                rectangle: Rect {
                    x: Mm(*x).into(),
                    y: Mm(page_height - *ty - *height).into(),
                    width: Mm(*width).into(),
                    height: Mm(*height).into(),
                    mode: Some(PaintMode::Fill),
                    winding_order: Some(WindingOrder::NonZero),
                },
            });
        }
    }
    ops.push(Op::StartTextSection);
    for element in &elements {
        if let PdfElement::Text {
            x,
            ty,
            text,
            size,
            bold,
            color,
        } = element
        {
            let font = if *bold {
                BuiltinFont::HelveticaBold
            } else {
                BuiltinFont::Helvetica
            };
            let pos = Point::new(Mm(*x), Mm(page_height - *ty - *size * 0.35));
            ops.push(Op::SetTextMatrix {
                matrix: TextMatrix::Translate(pos.x, pos.y),
            });
            ops.push(Op::SetFont {
                font: PdfFontHandle::Builtin(font),
                size: Pt(*size),
            });
            ops.push(Op::SetFillColor {
                col: PdfColor::Rgb(Rgb::new(color.0, color.1, color.2, None)),
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(text.clone())],
            });
        }
    }
    ops.push(Op::EndTextSection);
    ops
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
    pdf.rule(DARK);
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
    pdf.section("PROVEEDOR");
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
    pdf.table_header(&[(
        pdf.margin,
        "DOCUMENTO        EMISIÓN      TOTAL    RETENIDO      NETO",
    )]);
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
    pdf.total(&format!("TOTAL PAGADO: {}", view.paid));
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
    pdf.rule(DARK);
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
    pdf.section("PROVEEDOR");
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
    pdf.table_header(&[(
        pdf.margin,
        "DOCUMENTO        EMISIÓN      TOTAL   PERCIBIDO    COBRADO",
    )]);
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
    pdf.total(&format!("TOTAL COBRADO: {}", view.collected));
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
    pdf.rule(DARK);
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
    pdf.section("CLIENTE");
    pdf.line(&format!("Cliente: {}", view.client_name), 8.0, false);
    pdf.line(&format!("Documento: {}", view.client_document), 8.0, false);
    if view.is_note {
        pdf.line(&format!("Referencia: {}", view.reference), 8.0, false);
        pdf.line(&format!("Motivo: {}", view.reason), 8.0, false);
    }
    pdf.gap(3.0);
    let (index_x, description_x, quantity_x, unit_x, total_x, igv_x) = sale_columns(options.format);
    if options.format == PageFormat::Ticket80 {
        pdf.table_header(&[(index_x, "#"), (description_x, "DESCRIPCIÓN")]);
    } else {
        pdf.table_header(&[
            (index_x, "#"),
            (description_x, "DESCRIPCIÓN"),
            (quantity_x, "CANT."),
            (unit_x, "V.UNIT."),
            (total_x, "TOTAL"),
            (igv_x, "IGV"),
        ]);
    }
    for line in &view.lines {
        pdf.wrapped_row(
            line.index,
            &line.description,
            &format!("{} {}", line.quantity, line.unit_code),
            &line.unit_price,
            &line.line_total,
            &line.igv,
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
    pdf.total(&format!("TOTAL A PAGAR: {}", view.total));
    if view.has_legend {
        pdf.line(&view.legend, 7.0, false);
    }
    if view.has_observation {
        pdf.line(&view.observation, 7.0, false);
    }
    if let Some(digest) = &options.digest_value {
        let size = match options.format {
            PageFormat::A4 => 28.0,
            PageFormat::Ticket80 => 22.0,
        };
        pdf.gap(2.0);
        pdf.qr(digest, size)?;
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

#[cfg(all(test, feature = "pdf"))]
mod pdf_tests {
    use super::{PageFormat, PdfElement, PdfPainter, DARK, WHITE};
    use printpdf::{Op, TextMatrix};

    #[test]
    fn text_positions_are_absolute_on_the_pdf_page() {
        let mut pdf = PdfPainter::new(PageFormat::A4);
        pdf.line("Empresa", 13.0, true);
        pdf.line("RUC 123", 8.0, false);
        pdf.line("TOTAL A PAGAR: 118.00", 10.0, true);
        let ops = super::render_elements(pdf.current, 297.0);
        let positions = ops
            .iter()
            .filter_map(|op| match op {
                Op::SetTextMatrix {
                    matrix: TextMatrix::Translate(x, y),
                } => Some((x.0, y.0)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(positions.len(), 3);
        assert!(positions
            .iter()
            .all(|(x, _)| (*x - positions[0].0).abs() < 0.01));
        assert!(positions.windows(2).all(|pair| pair[0].1 > pair[1].1));
        assert!(!ops.iter().any(|op| matches!(op, Op::SetTextCursor { .. })));
    }

    #[test]
    fn styled_header_and_total_keep_white_text_over_dark_bands() {
        let mut pdf = PdfPainter::new(PageFormat::A4);
        pdf.table_header(&[(14.0, "DESCRIPCIÓN")]);
        pdf.total("TOTAL A PAGAR: 118.00");
        let bands = pdf
            .current
            .iter()
            .filter(|element| matches!(element, PdfElement::Rect { color, .. } if *color == DARK))
            .count();
        let white_labels = pdf
            .current
            .iter()
            .filter(|element| matches!(element, PdfElement::Text { color, .. } if *color == WHITE))
            .count();
        assert_eq!(bands, 2);
        assert_eq!(white_labels, 2);
        let ops = super::render_elements(pdf.current, 297.0);
        let first_text = ops
            .iter()
            .position(|op| matches!(op, Op::StartTextSection))
            .unwrap();
        assert!(ops[..first_text]
            .iter()
            .any(|op| matches!(op, Op::DrawRectangle { .. })));
    }

    #[test]
    fn ticket_prints_amounts_on_separate_lines() {
        let mut pdf = PdfPainter::new(PageFormat::Ticket80);
        pdf.wrapped_row(
            1,
            "Servicio de consultoría",
            "1.00 NIU",
            "100.00",
            "100.00",
            "18.00",
        );
        let text = pdf
            .current
            .iter()
            .filter_map(|element| match element {
                PdfElement::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(text.iter().any(|line| line.contains("V.Unit.: 100.00")));
        assert!(text.iter().any(|line| line.contains("IGV: 18.00")));
    }

    #[test]
    fn a4_layout_paginates() {
        let mut pdf = PdfPainter::new(PageFormat::A4);
        for index in 0..200 {
            pdf.line(&format!("line {index}"), 8.0, false);
        }
        assert!(pdf.pages.len() >= 2);
        assert!(!pdf.current.is_empty());
    }

    #[test]
    fn ticket_uses_dynamic_height() {
        let mut pdf = PdfPainter::new(PageFormat::Ticket80);
        for _ in 0..100 {
            pdf.line("line", 7.0, false);
        }
        let bytes = pdf.finish("ticket");
        assert!(bytes.starts_with(b"%PDF"));
        let text = String::from_utf8_lossy(&bytes);
        let start = text.find("/MediaBox[").expect("MediaBox") + "/MediaBox[".len();
        let end = text[start..].find(']').expect("MediaBox end") + start;
        let values = text[start..end]
            .split_whitespace()
            .filter_map(|value| value.parse::<f32>().ok())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), 4);
        assert!(values[2] > 200.0);
        assert!(values[3] > 120.0);
    }

    #[test]
    fn wrapped_rows_keep_amounts_and_grow_vertically() {
        let mut pdf = PdfPainter::new(PageFormat::A4);
        let start = pdf.ty;
        let description =
            "operación acondicionada para pruebas de impresión con descripciones extensas";
        pdf.wrapped_row(7, description, "1.00 NIU", "10.00", "10.00", "1.80");
        let texts = pdf
            .current
            .iter()
            .filter_map(|element| match element {
                PdfElement::Text { x, text, .. } => Some((*x, text.as_str())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(texts.len() >= 5);
        assert_eq!(
            texts
                .iter()
                .filter(|(x, text)| *x == 14.0 && *text == "7")
                .count(),
            1
        );
        let description_text = texts
            .iter()
            .filter(|(x, _)| *x == 24.0)
            .map(|(_, text)| *text)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(description_text, description);
        assert!(pdf.ty > start + 3.0);
    }

    #[test]
    fn wraps_by_words_and_only_splits_unfit_words() {
        assert_eq!(
            super::wrap_words("operación acondicionada", 14),
            vec!["operación", "acondicionada"]
        );
        assert_eq!(
            super::wrap_words(&"x".repeat(25), 10),
            vec!["xxxxxxxxxx", "xxxxxxxxxx", "xxxxx"]
        );
    }

    #[test]
    fn qr_adds_rectangles() {
        let mut pdf = PdfPainter::new(PageFormat::A4);
        let start = pdf.ty;
        pdf.qr("demo-digest", 24.0).unwrap();
        let rectangles = pdf
            .current
            .iter()
            .filter(|element| matches!(element, PdfElement::Rect { .. }))
            .count();
        assert!(rectangles > 10);
        assert!(pdf.ty > start + 20.0);
    }
}
