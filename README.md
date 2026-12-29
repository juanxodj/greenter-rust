# greenter-rust

[![CI](https://github.com/juanxodj/greenter-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/juanxodj/greenter-rust/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/greenter.svg)](https://crates.io/crates/greenter)
[![Documentación](https://docs.rs/greenter/badge.svg)](https://docs.rs/greenter)

Crate de Rust para emisión electrónica hacia SUNAT Perú, inspirada en
[Greenter PHP](https://github.com/thegreenter/greenter).

Soporta:

- Facturas (`01`).
- Boletas (`03`).
- Notas de crédito (`07`).
- Notas de débito (`08`).
- Bajas (`RA`).
- Resúmenes diarios (`RC`).
- Retenciones (`20`), percepciones (`40`) y reversiones.
- Firma XMLDSig SUNAT.
- Certificados PEM y PFX/PKCS#12.
- Envío SOAP async y API blocking.
- Consulta de tickets y procesamiento de CDR.

> El endpoint predeterminado es homologación. Nunca incluyas credenciales SOL,
> certificados ni contraseñas en el código fuente.

## Instalación

Agrega la crate a las dependencias de tu proyecto en `Cargo.toml`:

```toml
[dependencies]
greenter = "0.9.0"
```

Para usar directamente la rama `master` de GitHub:

```toml
[dependencies]
greenter = { git = "https://github.com/juanxodj/greenter-rust.git", branch = "master" }
```

Ejecuta `cargo build` para descargar y compilar las dependencias. Consulta
[`examples/`](examples/) para ver más casos de uso.

## Ejemplo async

```rust
use greenter::{
    dec, Address, Client, Company, Date, Greenter, Invoice, Item, SunatEnvironment,
    TaxAffectation,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pfx = std::fs::read("certificado.pfx")?;

    let documento = Invoice::builder(
        "F001-1",
        Date::constant(2026, 1, 15),
        Company {
            ruc: "20000000001".into(),
            name: "EMPRESA DEMO S.A.C.".into(),
            commercial_name: None,
            telephone: None,
            email: None,
            address: Some(Address {
                ubigeo: Some("150101".into()),
                street: "AV. DEMO 123".into(),
                city: Some("LIMA".into()),
                urbanization: None,
                country_subdivision: Some("LIMA".into()),
                district: None,
                country: "PE".into(),
            }),
        },
        Client {
            document_type: "6".into(),
            document_number: "20000000001".into(),
            name: "CLIENTE DEMO".into(),
            commercial_name: None,
            address: None,
        },
    )
    .add_item(Item {
        description: "Servicio de demostración".into(),
        quantity: dec!(1),
        unit_code: "NIU".into(),
        unit_price: dec!(100),
        tax_percent: dec!(18),
        tax_affectation: TaxAffectation::Taxed,
        product_code: None,
        gtin: None,
        sunat_code: None,
        attributes: vec![],
        charges: vec![],
        discounts: vec![],
        isc_amount: None,
        icbper_amount: None,
        other_tax_amount: None,
        cargo_transport: None,
    })
    .build()?;

    let sunat = Greenter::builder()
        .environment(SunatEnvironment::Beta)
        .pfx(&pfx, "contraseña-del-pfx")?
        .clave_sol("20000000001", "MODDATOS", "moddatos")
        .build()?;

    let resultado = sunat.send(&documento).await?;
    println!("Aceptado: {}", resultado.success);
    Ok(())
}
```

Para usar una boleta:

```rust
let boleta = Invoice::builder(id, fecha, empresa, cliente)
    .boleta()
    .add_item(item)
    .build()?;
```

### Migración a 0.2

- `chrono::NaiveDate` fue reemplazado por `jiff::civil::Date`, reexportado como
  `greenter::Date`. Por ejemplo, `NaiveDate::from_ymd_opt(2026, 1, 15).unwrap()`
  pasa a `Date::constant(2026, 1, 15)` o `jiff::civil::date(2026, 1, 15)`.
- Los importes usan `rust_decimal::Decimal`; el macro `greenter::dec!` está
  reexportado para construir valores como `dec!(18)`.
- `TaxAffectation::Free` está deprecada: usa `TaxAffectation::ExoneratedFree`.
- En `0.4.0`, `Retention` y `Perception` de factura pasaron a
  `InvoiceRetention` e `InvoicePerception`; los nuevos `Retention` y
  `Perception` representan los comprobantes `20` y `40`.

### Hash, QR y leyenda 1000

`Greenter::signed_document()` devuelve el XML firmado y el `DigestValue` que
SUNAT usa como valor resumen:

```rust
let firmado = sunat.signed_document(&documento)?;
println!("Hash: {}", firmado.digest_value);

let qr = documento.qr_string(&firmado.digest_value)?;
println!("QR: {qr}");

let leyenda = documento.legend_1000()?;
```

La cadena del QR respeta el orden oficial:
`RUC|tipo|serie|número|IGV|total|fecha|tipo doc cliente|nro doc cliente|hash`.
Para boletas sin documento de cliente se usa `0` y `-`.

`legend_1000()` genera la leyenda con el importe en letras y la moneda del
comprobante. También está disponible `greenter::letters::amount_in_words()`
para calcularla por separado.

### Descuentos, cargos, cuotas y anticipos

Los comprobantes permiten agregar ajustes globales y condiciones comerciales:

```rust
use greenter::{
    dec, AllowanceCharge, DocumentReference, PaymentInstallment, PrepaidPayment,
};

let documento = Invoice::builder(id, fecha, empresa, cliente)
    .discount(AllowanceCharge {
        reason_code: "00".into(),
        amount: dec!(10),
        base_amount: dec!(100),
        factor: Some(dec!(0.10)),
    })
    .charge(AllowanceCharge {
        reason_code: "50".into(),
        amount: dec!(5),
        base_amount: dec!(100),
        factor: Some(dec!(0.05)),
    })
    .installment(PaymentInstallment {
        amount: dec!(113),
        due_date: Some(fecha),
        currency: None,
    })
    .prepaid_payment(PrepaidPayment {
        document_id: "ANT-1".into(),
        document_type: "02".into(),
        amount: dec!(20),
    })
    .reference(DocumentReference {
        id: "OC-123".into(),
        document_type: "8011".into(),
    })
    .add_item(item)
    .build()?;
```

Los cargos, descuentos y anticipos se reflejan en `AllowanceCharge`,
`PrepaidPayment` y `LegalMonetaryTotal`.

`send()` firma el XML, lo comprime en ZIP, lo codifica en Base64, lo envía por
SOAP y procesa el CDR de SUNAT.

### Contrato de colaboración empresarial

Desde el 01/01/2027 SUNAT valida el contrato (reglas 3497 a 3502). Se informa
igual en facturas, boletas y notas:

```rust
use greenter::{dec, CollaborationContract, ContractKind};

let documento = Invoice::builder("F001-1", fecha, empresa, cliente)
    .contract(CollaborationContract {
        kind: ContractKind::Sales,
        number: "CCE-001".into(),
        description: "Consorcio sin contabilidad independiente".into(),
        participation_percent: dec!(60),
    })
    .add_item(item)
    .build()?;
```

### Consulta de CDR

`get_status_cdr()` consulta el CDR de una factura, boleta o nota ya emitida:

```rust
let estado = sunat.get_status_cdr("20000000001", "01", "F001", 123).await?;
if let Some(cdr) = estado.cdr {
    println!("CDR: {:?} {:?}", cdr.code, cdr.description);
}
```

SUNAT solo expone este servicio en **producción** y para comprobantes de
facturación; en BETA u homologación devuelve un error de validación. Con la
feature `blocking` está disponible `get_status_cdr_blocking()`.

## Retención, percepción y reversiones

Los comprobantes `20` y `40` se envían por el servicio de retención/percepción:

```rust
use greenter::{
    Client, Payment, Retention, RetentionDetail, SunatEnvironment, dec,
};

let retencion = Retention {
    id: "R001-123".into(),
    issue_date: fecha,
    issue_time: Some("10:30:00".into()),
    company: empresa,
    provider: proveedor,
    regime: "01".into(),
    percent: dec!(3),
    retained_amount: dec!(6.30),
    paid_amount: dec!(203.70),
    observation: None,
    rounding: None,
    details: vec![RetentionDetail {
        document_type: "01".into(),
        document_id: "F001-1".into(),
        issue_date: fecha,
        total_amount: dec!(210),
        currency: "PEN".into(),
        payments: vec![Payment {
            number: Some(1),
            currency: "PEN".into(),
            amount: dec!(210),
            date: fecha,
        }],
        retention_date: Some(fecha),
        retained_amount: Some(dec!(6.30)),
        payable_amount: Some(dec!(203.70)),
        exchange_rate: None,
    }],
};

let resultado = sunat.send_retention(&retencion).await?;
```

`send_perception()` hace lo mismo con `Perception`/`PerceptionDetail`. El
resumen de reversiones se envía por `sendSummary`:

```rust
let ticket = sunat.send_reversion(&reversion).await?;
if let Some(ticket) = ticket.ticket {
    let estado = sunat.get_status_reversion(&ticket).await?;
}
```

Con la feature `blocking` existen `send_retention_blocking()`,
`send_perception_blocking()`, `send_reversion_blocking()` y
`get_status_reversion_blocking()`.

## Guía de remisión remitente

Genera, valida y firma la guía `09`. **El envío todavía no está disponible**:
SUNAT recibe las guías por una API REST que se añadirá más adelante.

```rust
use greenter::{
    dec, DespatchItem, DespatchPoint, Driver, SenderDespatch, Shipment, TransferReason, Transport,
    Trip, Vehicle, WeightUnit,
};

let viaje = Trip::new(
    fecha,
    Vehicle::new("ABC123"),
    Driver {
        document_type: "1".into(),
        document_number: "44004477".into(),
        first_name: "JUAN".into(),
        last_name: "PEREZ".into(),
        license: "Q44004477".into(),
    },
);
let envio = Shipment::new(
    TransferReason::Sale,
    dec!(12.5),
    WeightUnit::Kilogram,
    Transport::Private(viaje),
    DespatchPoint::new("150101", "AV. LIMA 123"),
)
.destination(DespatchPoint::new("150203", "AV. ITALIA 456"));

let guia = SenderDespatch::builder("T001-1", fecha, "10:30:00", empresa, destinatario, envio)
    .add_item(DespatchItem::new("PRODUCTO", dec!(2), "NIU").code("P001"))
    .build()?;
let firmada = greenter::sign::sign_document(&guia.xml()?, &certificado)?;
```

`Transport` tiene cuatro variantes: `Private`, `PrivateLight`, `Public` y
`PublicLight` (vehículos de categoría M1 o L). Los motivos `08`, `09` y `19` se
rechazan por ahora. SUNAT comprueba además sus padrones: RUC, DNI, ubigeos,
establecimientos, placas y licencias.

## Leer XML

El módulo `parse` reconstruye los modelos desde XML SUNAT, incluido XML firmado:

```rust
use greenter::{parse, ParsedDocument};

match parse::document(&xml)? {
    ParsedDocument::Invoice(factura) => println!("Factura {}", factura.id),
    ParsedDocument::Receipt(boleta) => println!("Boleta {}", boleta.id),
    ParsedDocument::Note(nota) => println!("Nota {}", nota.id),
    ParsedDocument::Summary(rc) => println!("Resumen {}", rc.xml_id),
    ParsedDocument::Voided(ra) => println!("Baja {}", ra.xml_id),
    ParsedDocument::Retention(retencion) => println!("Retención {}", retencion.id),
    ParsedDocument::Perception(percepcion) => println!("Percepción {}", percepcion.id),
    ParsedDocument::Reversion(rr) => println!("Reversión {}", rr.xml_id),
}
```

También existen funciones específicas: `parse::invoice`, `parse::receipt`,
`parse::note`, `parse::summary`, `parse::voided`, `parse::retention`,
`parse::perception` y `parse::reversion`.

## Representación impresa (feature `report`)

Activa la feature opcional:

```toml
greenter = { version = "0.9.0", features = ["report"] }
```

Genera HTML para factura, boleta, notas, retención y percepción:

```rust
use greenter::report::{self, PageFormat, ReportOptions};

let options = ReportOptions::new()
    .format(PageFormat::A4)
    .digest_value(firmado.digest_value);
let html = report::render_invoice(&documento, &options)?;
```

- `render_note()`, `render_retention()` y `render_perception()` cubren el resto.
- `render_document()` acepta un `ParsedDocument`.
- `PageFormat::Ticket80` genera el formato de 80 mm.
- El QR SVG se incluye solo cuando se proporciona el `digest_value`.

Para PDF, activa también la feature `pdf`:

```toml
greenter = { version = "0.9.0", features = ["pdf"] }
```

```rust
let bytes = greenter::report::render_pdf_invoice(&documento, &options)?;
std::fs::write("factura.pdf", bytes)?;
```

También existen `render_pdf_note`, `render_pdf_retention`,
`render_pdf_perception` y `render_pdf_document`. El PDF pagina automáticamente
en A4, ajusta el alto del ticket, usa columnas fijas e incluye el QR cuando se
proporciona el hash.

Para generar archivos de muestra:

```bash
cargo run --features pdf --example report
open out/reports/factura.html
open out/reports/factura.pdf
```

## Certificados

Se admiten certificados PEM y PFX/PKCS#12:

```rust
let pem = std::fs::read("certificado.pem")?;
let sunat = Greenter::builder()
    .environment(SunatEnvironment::Homologation)
    .pem(&pem)?
    .clave_sol("20000000001", "MODDATOS", "moddatos")
    .build()?;
```

```rust
let pfx = std::fs::read("certificado.pfx")?;
let sunat = Greenter::builder()
    .environment(SunatEnvironment::Homologation)
    .pfx(&pfx, "contraseña")?
    .clave_sol("20000000001", "MODDATOS", "moddatos")
    .build()?;
```

## Bajas y resúmenes diarios

Ambos documentos se envían mediante `send_summary()` y devuelven un ticket:

```rust
let resultado = sunat.send_summary(&documento).await?;

if let Some(ticket) = resultado.ticket {
    let estado = sunat.get_status(&ticket).await?;
    println!("Estado: {:?}", estado.code);
}
```

Consulta los ejemplos completos en `examples/summary.rs` y
`examples/voided.rs`.

Para ejecutarlos contra SUNAT BETA:

```bash
cargo run --example summary
cargo run --example voided
```

Los ejemplos usan el certificado configurado mediante `GREENTER_PFX` y la
contraseña SOL mediante `GREENTER_SOL_PASSWORD`. El resumen y la baja devuelven
un ticket; `get_status()` consulta el resultado de SUNAT.

## API blocking

Activa la feature `blocking`:

```toml
[dependencies]
greenter = {
    git = "https://github.com/juanxodj/greenter-rust.git",
    branch = "master",
    features = ["blocking"]
}
```

La API síncrona está disponible mediante `send_blocking()`,
`send_summary_blocking()` y `get_status_blocking()`.

Los catálogos tipados exportados por la crate incluyen `DocumentIdType`,
`DocumentType`, `OperationType`, `TaxAffectation`, `Currency`,
`PaymentMethod`, `CreditNoteReason` y `DebitNoteReason`. Cada enum expone
`code()` para obtener el código SUNAT correspondiente.

## Validaciones y códigos SUNAT

Los builders y la generación de XML de facturas, boletas y notas verifican
reglas de negocio locales, como la numeración, la identificación, los ítems y
las cuotas de factura. La aceptación definitiva depende de SUNAT y de las
reglas aplicables al comprobante.

La crate no puede comprobar, y tu sistema debe controlar:

- Que el código de producto exista en el catálogo 25 (3496); solo se valida que
  tenga 8 dígitos.
- Que una nota de crédito no supere los importes del comprobante que modifica
  (3286 y 3503), porque no conoce el documento original.
- Que la tasa de IGV del resumen sea la vigente en la fecha (3504).

`sunat_error_description` consulta los errores y las observaciones de la hoja
`CódigosRetorno` de las reglas SUNAT del 25/11/2026. La tabla se genera sin
dependencias de Python externas desde el
[archivo oficial de SUNAT](https://cpe.sunat.gob.pe/sites/default/files/2026-11/AjustesValidacionesCPEv20261125.xlsx):

```bash
python3 scripts/import-sunat-codes.py AjustesValidacionesCPEv20261125.xlsx src/catalog/sunat_codes.rs
```

## Validación XML opcional

Para validar que el XML esté bien formado y tenga la estructura UBL mínima antes
de firmarlo:

```toml
[dependencies]
greenter = {
    git = "https://github.com/juanxodj/greenter-rust.git",
    branch = "master",
    features = ["validate-xml"]
}
```

## Validación XSD opcional

La feature `xsd` usa `libxml2` para validar contra un esquema XSD proporcionado
por la aplicación:

```toml
greenter = { version = "0.9.0", features = ["xsd"] }
```

```rust
#[cfg(feature = "xsd")]
greenter::validation::validate_xsd(&xml, "schemas/Invoice.xsd")?;
```

La aplicación debe proporcionar los esquemas UBL/SUNAT oficiales y sus
dependencias `include/import`. La crate no redistribuye esquemas oficiales ni
los presenta como parte de su API.

Se recomienda conservar el paquete de esquemas en un directorio propio,
manteniendo sus rutas relativas:

```text
schemas/
├── sunat/
│   ├── Invoice.xsd
│   ├── CreditNote.xsd
│   ├── DebitNote.xsd
│   └── common/
└── ubl/
    ├── UBL-Invoice-2.1.xsd
    └── common/
```

El archivo pasado a `validate_xsd` debe ser el esquema raíz correspondiente al
documento. `libxml2` resolverá los `xsd:include` y `xsd:import` usando las rutas
relativas del propio esquema; no se deben renombrar ni separar esos archivos.
Por ejemplo:

```rust
#[cfg(feature = "xsd")]
{
    let schema = match document_type {
        "01" | "03" => "schemas/sunat/Invoice.xsd",
        "07" => "schemas/sunat/CreditNote.xsd",
        "08" => "schemas/sunat/DebitNote.xsd",
        _ => return Err("tipo de documento sin esquema configurado".into()),
    };
    greenter::validation::validate_xsd(&xml, schema)?;
}
```

Descarga siempre los XSD desde las fuentes oficiales de SUNAT y UBL y revisa
que correspondan a la versión de UBL y personalización SUNAT que utiliza tu
integración. Las bajas y resúmenes diarios tienen esquemas raíz distintos de
`Invoice`; deben validarse con sus respectivos archivos cuando se disponga de
ellos.

## Desarrollo

```bash
cargo fmt --all -- --check
cargo check --all-targets --all-features
cargo test --all-features
cargo deny check
```

Los ejemplos BETA requieren certificado y credenciales configurados en tiempo
de ejecución. No se deben usar credenciales reales en tests ni subir
certificados al repositorio.

Las pruebas XSD externas usan los esquemas UBL 2.1 y SUNAT 2.0, que no se
incluyen en la crate. CI los descarga y verifica antes de ejecutar las pruebas.

## Publicación y CI

Cada pull request y push ejecuta formato, compilación, tests y `cargo-deny`
para revisar dependencias, licencias y fuentes. La publicación se realiza desde
GitHub Actions al crear un tag semver:

```bash
git tag v0.9.0
git push origin v0.9.0
```

El repositorio debe tener configurado el secreto
`CARGO_REGISTRY_TOKEN`. El workflow verifica los tests antes de ejecutar
`cargo publish`; el tag debe corresponder a la versión de `Cargo.toml`.
