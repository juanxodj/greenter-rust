# Changelog

Todos los cambios relevantes de `greenter` se documentan en este archivo.

## [Sin publicar]

### Añadido

- Guía de remisión remitente (`09`): modelo `SenderDespatch`, XML UBL 2.1,
  validaciones locales y `parse::sender_despatch`. Transporte público, privado y
  en vehículos M1/L. Aún no se envía a SUNAT desde la crate (requiere la API
  REST) ni admite importación, exportación, mercancía extranjera, contenedores o
  autorizaciones especiales.

## [0.9.0] - 2026-12-29

Paridad con Greenter PHP 5.5.0 y las validaciones SUNAT vigentes desde el
01/01/2027.

### Añadido

- Contrato de colaboración empresarial (`CollaborationContract`, reglas
  3497–3502) y otros participantes, con `contract()` y `participant()` en
  facturas, boletas y notas.
- Motivos de nota de débito `11`, `12` y `13` (`UnaffectedPenalty`), con las
  reglas 3507, 2644 y 3230.
- Tipos de comprobante `25`, `28` y `56`; la baja (`RA`) valida tipo y serie, y
  las notas pueden modificar documentos `28` y `56`.
- Transporte de carga por línea (`CargoTransport`, operación `1004`), dirección
  de destino del cliente y cantidad y periodo en los atributos de producto.
- `urbanization` y `district` en `Address`; `commercial_name` en `Client`.

### Cambiado

- El código de producto SUNAT debe tener 8 dígitos (3496). La pertenencia al
  catálogo 25 no se comprueba localmente.
- Resúmenes generados desde el 01/01/2027: rechazan el código `05` (2256), exigen
  la tasa de IGV (2992, 3504) y validan el nombre del cliente (2022).
- `DebitNoteReason::Other` emite `03`; el código `10` no existe en el catálogo.
- Cada detalle de retención o percepción acepta un solo pago, como el XSD.
- Un HTTP 401 sin sobre SOAP se informa como error `0102`.
- **Incompatible:** los literales de `Address`, `Client`, `Item` y
  `ProductAttribute` necesitan los campos nuevos.

### Corregido

- El resumen diario informa `Percent` también en el tributo gratuito `9996`.
- `IssueTime` y `DueDate` van antes del tipo de comprobante, como exige UBL.
- `listName` del tipo de comprobante, que generaba la observación 4252.
- GTIN con `GTIN-8/12/13/14`, bolsas en `NIU` y detracción siempre en PEN.
- La dirección de entrega admite solo el país y ya no pierde provincia ni
  departamento.
- El emisor de retenciones y percepciones incluye su dirección.

## [0.8.2] - 2026-12-12

- `getStatusCdr` usa `cdr.is_accepted()`: un CDR rechazado ya no se reporta como
  éxito. Test con CDR `2326`.
- PDF: ajuste por palabras, sin partir palabras cuando caben; el índice solo se
  imprime en la primera fila de una descripción multilínea.
- `amount_in_words(&str)` y `legend_1000(&str)` quedan deprecados en favor de
  las variantes con `Currency` y `Result`.
- Publicada en crates.io el 17/12/2026.

## [0.8.1] - 2026-12-12

- PDF con paginación automática en A4, alto dinámico en ticket de 80 mm,
  columnas fijas y descripciones en varias líneas.
- QR dibujado en el PDF a partir de la matriz de `qrcode`.
- `getStatusCdr` considera exitoso el resultado cuando llega el CDR o el código
  es `0`; cubre `0004` y evita falsos negativos.
- Eliminado el debug `GREENTER_DEBUG_SOAP`.
- Añadidos `letters::amount_in_words_currency()` y
  `letters::legend_1000_currency()` con `Currency` y rechazo de montos negativos;
  la API anterior se mantiene.

## [0.8.0] - 2026-12-11

- Nueva feature opcional `pdf` (requiere `report`) con generación de PDF
  mediante `printpdf`, sin dependencias externas.
- `render_pdf_invoice`, `render_pdf_receipt`, `render_pdf_note`,
  `render_pdf_retention`, `render_pdf_perception` y `render_pdf_document`.
- Formatos PDF A4 y ticket de 80 mm; incluye el valor resumen como texto
  cuando se proporciona el `DigestValue`.
- Ejemplo `examples/report.rs` para generar HTML y PDF de muestra en
  `out/reports/`.
- MSRV actualizado a **1.89** por dependencias transitivas de `printpdf`.

## [0.7.0] - 2026-12-11

- Nueva feature opcional `report` con plantillas HTML para factura, boleta,
  notas, retención y percepción.
- `ReportOptions` permite A4 o ticket de 80 mm e incluye el QR SVG cuando se
  proporciona el `DigestValue` firmado.
- `render_document()` renderiza un `ParsedDocument`; los resúmenes y bajas
  devuelven un error explícito por ahora.
- Dependencias opcionales `askama` y `qrcode`.
- Tests de renderizado, QR, escape HTML y formatos.

## [0.6.0] - 2026-12-11

- El parser añade `retention()`, `perception()` y `reversion()`.
- `ParsedDocument` incluye las variantes `Retention`, `Perception` y
  `Reversion`; `document()` detecta RA o RR por el prefijo del ID.
- Tests de ida y vuelta para retención, percepción y reversión.
- La guía de remisión queda pendiente del modelo de Fase 5.

## [0.5.0] - 2026-12-11

- Nuevo módulo `parse` para leer XML SUNAT: `invoice`, `receipt`, `note`,
  `summary`, `voided` y `document`, que devuelve `ParsedDocument`.
- El parser tolera XML firmado (ignora `ext:UBLExtensions`/`ds:Signature`) y
  reconstruye cabecera, líneas, notas, RC y RA.
- Añadidos mapeos inversos `TaxAffectation::from_code`,
  `CreditNoteReason::from_code` y `DebitNoteReason::from_code`.
- Tests de ida y vuelta para factura, boleta, notas, RC, RA, detracción y
  percepción/retención a nivel de factura.
- Nueva dependencia `roxmltree` para el parseo.

## [0.4.0] - 2026-12-11

- **Cambio incompatible**: los tipos de retención/percepción a nivel de factura
  pasan a llamarse `InvoiceRetention` e `InvoicePerception`. Los nuevos
  `Retention` y `Perception` representan los comprobantes `20` y `40`.
- Añadidos modelos y XML de retención (`Retention-1`), percepción
  (`Perception-1`) y resumen de reversiones (`RR`), con validación XSD SUNAT.
- `send_retention()` y `send_perception()` envían por `sendBill` al endpoint
  de retención/percepción, con variantes blocking.
- `send_reversion()` y `get_status_reversion()` usan `sendSummary` y `getStatus`
  en el endpoint de retención/percepción.
- La inserción de la firma distingue `ds:Signature` de `cac:Signature`, y los
  documentos dados de baja incluyen el bloque `cac:Signature` requerido.
- Validado en BETA: retención `R001-47032977`, percepción `P001-47032977` y dos
  reversiones (tickets `1797032995721` y `1797032995958`), todas con estado `0`.

## [0.3.1] - 2026-12-11

- Acepta series numéricas de cuatro dígitos para comprobantes emitidos en
  contingencia.
- El `TaxSubtotal` de ICBPER (`7152`) incluye `BaseUnitMeasure` y
  `PerUnitAmount`, corrigiendo los rechazos `3237` y `2892`.
- Las cuotas emiten también el `PaymentTerms` con `PaymentMeansID=Credito`,
  corrigiendo el rechazo `3252`.
- Validados en BETA exportación, contingencia, ICBPER, detracción y crédito,
  todos con CDR `0`.

## [0.3.0] - 2026-12-11

- `Greenter::signed_document()` devuelve `SignedDocument` con el XML firmado y
  su `ds:DigestValue`; `signed_xml()` se mantiene.
- `Invoice` y `Note` exponen `total()`, `legend_1000()` y `qr_string(hash)`.
  La cadena QR sigue los diez campos oficiales de SUNAT.
- Nuevo módulo `letters` con `amount_in_words()` y `legend_1000()` para la
  leyenda `1000` (importe en letras), con redondeo half-up.
- `get_status_cdr()` async y `get_status_cdr_blocking()` para consultar el CDR
  de facturas, boletas y notas. Solo producción; BETA/homologación devuelven un
  error de validación.
- `SunatEnvironment` expone endpoints por servicio: `bill_service()`,
  `other_cpe_service()` y `consult_service()`.

## [0.2.3] - 2026-12-11

- Los `TaxSubtotal` globales omiten `TaxExemptionReasonCode`; el código de
  afectación queda solo en el nivel de línea. Validado en BETA con
  `F001-47030716` (gratuitos `15`/`37`) y `F001-47030715` (mixto), CDR `0`.
- `build()` y `xml()` rechazan cantidades menores o iguales a 0 y precios
  unitarios negativos.
- La publicación reutiliza la preparación de XSD del CI (UBL 2.1 y SUNAT 2.0)
  y ejecuta los tests de esquema antes de `cargo publish`.
- CI valida también el resumen diario contra el XSD SUNAT 2.0. Los esquemas se
  descargan del release interno `schemas-2022` con checksum fijo, sin
  incluirlos en el repositorio ni en la crate.

## [0.2.2] - 2026-12-11

- Reexporta `Date` y el macro `dec!` para que el ejemplo principal no requiera
  dependencias adicionales.
- El ejemplo del README y el doctest de `lib.rs` compilan en CI; se añadió la
  nota de migración a `0.2`.
- CI verifica el MSRV declarado (`1.88`) y usa `actions/checkout@v5`.

## [0.2.1] - 2026-12-11

- Unifica los subtotales `9996` de operaciones gratuitas para no repetir el
  tributo en el `TaxTotal` global. Validado en BETA con `F001-47028981`
  (gratuitos `15` y `37`), CDR `0`.
- Los importes del resumen diario usan el mismo redondeo half-up que el resto
  de documentos.
- `build()` y `xml()` rechazan cantidades con más de 10 decimales.
- `TaxAffectation::Free` queda deprecada; se eliminará en `0.3.0`.
- Los tests XSD avisan cuando faltan los directorios de esquemas.
- Los scripts BETA se excluyen del paquete publicado.

## [0.2.0] - 2026-12-11

- **Cambio incompatible**: las fechas públicas pasan de `chrono::NaiveDate`
  a `jiff::civil::Date` en `Invoice`, `Note`, `Summary`, `Voided` y sus
  builders. `jiff::civil::date(2026, 12, 11)` construye una fecha.
- Eliminado `chrono`; `RUSTSEC-2026-0543` ya no se ignora en `deny.toml`.

## [0.1.8] - 2026-12-11

- Facturas y notas se validan también en `xml()`, incluso si se modificaron
  sus campos públicos después de construirse; el envío reutiliza esa ruta.
- El umbral de identificación de S/700 para boletas se evalúa solo en PEN;
  otras monedas requieren conversión externa para aplicar un equivalente.

## [0.1.7] - 2026-12-11

- Eliminado el campo sin uso `Item.tax_code`; el código SUNAT se deriva de
  `Item.tax_affectation`.
- `validation::line_total` reutiliza `ubl::line_amounts`, centralizando el
  cálculo de base, IGV y otros tributos.

## [0.1.6] - 2026-12-11

- Los descuentos globales `02`/`04` y cargos `49` ajustan la base imponible,
  el IGV y los totales del comprobante. El anticipo `04` solo reduce la base
  IGV y el IGV, no el valor de venta ni el precio de venta.
- Los anticipos incluyen el RUC del emisor en
  `AdditionalDocumentReference/cac:IssuerParty`.
- `SummaryDetail.free` usa el tipo estructurado `SummaryFree`: `combined`
  conserva el código `05`, las categorías se reportan con `06`–`09` y `igv`
  con el esquema `9996`. Se añadió `SummaryInstruction`.
- `AllowanceCharge.reason_code` usa el catálogo tipado
  `AllowanceChargeReason`.
- El resumen diario valida total, estado, serie y referencia antes de firmar.

## [0.1.5] - 2026-12-11

- Ampliados los catálogos tipados SUNAT para documentos, identificación,
  operaciones, afectaciones tributarias, monedas, medios de pago y motivos de
  notas.
- Corregidos los códigos SUNAT de efectivo y tarjetas en `PaymentMethod`.

## [0.1.4] - 2026-12-11

- Añadida validación XSD opcional mediante `libxml2`.
- Añadidos tests de validación contra esquemas inline.

## [0.1.1] - 2026-12-11

- Añadida retención.
- Añadidos subtotales de ISC, ICBPER y otros tributos por línea.
- Añadidos campos extendidos del emisor, delivery, incoterm y agente de ventas.
- Ampliados los catálogos SUNAT tipados.

## [0.1.0] - 2026-12-11

- Soporte de facturas, boletas, notas, bajas y resúmenes diarios.
- Firma XMLDSig SUNAT y certificados PEM/PFX.
- Cliente SOAP async y blocking.
- Consulta de tickets y procesamiento de CDR.
