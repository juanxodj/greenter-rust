# TASK — Migración Greenter PHP → Rust

> **Publicación:** `0.8.2` se publicó el 17/12/2026 y `0.9.0` se autorizó el
> 29/12/2026. El tag `v0.8.1` no se moverá. Publicar nuevas versiones solo
> cuando el usuario lo indique.

## Alcance funcional obligatorio

- [x] Facturas (`01`).
- [x] Boletas (`03`).
- [x] Notas de crédito (`07`).
- [x] Notas de débito (`08`).
- [x] Bajas (`RA`).
- [x] Resúmenes diarios (`RC`).

La implementación debe basarse en los templates y modelos equivalentes de
Greenter PHP, no en XML construido por ensayo y error.

## Completado

- [x] Crear crate Rust `greenter` en el directorio del proyecto.
- [x] Configurar features `async` (predeterminada) y `blocking`.
- [x] Definir errores unificados con `thiserror`.
- [x] Modelar empresa, cliente, ítems, factura, nota de crédito/débito y CDR.
- [x] Generar XML UBL inicial para factura y notas.
- [x] Añadir soporte de certificados PEM.
- [x] Añadir soporte de certificados PFX/PKCS#12 con contraseña.
- [x] Crear cliente SOAP `sendBill` con WS-Security UsernameToken.
- [x] Añadir endpoints Beta, homologación y producción.
- [x] Empaquetar XML en ZIP y codificarlo en Base64.
- [x] Descomprimir y parsear CDR.
- [x] Añadir API async y API blocking.
- [x] Completar API blocking para resúmenes, bajas y consulta de tickets.
- [x] Parsear SOAP por nombres locales XML, independiente de prefijos.
- [x] Añadir `send_summary()` y resultado de ticket.
- [x] Añadir modelos iniciales `Summary` y `Voided` basados en templates PHP.
- [x] Enviar resumen diario a BETA y obtener ticket.
- [x] Consultar ticket de resumen con `get_status`, código `0`.
- [x] Enviar baja a BETA y consultar ticket, código `0`.
- [x] Añadir README y pruebas iniciales.
- [x] Verificar el PFX demo de `LLAMA.PE`:
  `LLAMA-PE-CERTIFICADO-DEMO-10703410001.pfx`.
- [x] Confirmar credenciales de pruebas previstas:
  usuario `10703410001MODDATOS`, clave `moddatos`.

## En progreso

- [x] Reemplazar la firma provisional por XMLDSig SUNAT validado:
  canonicalización C14N compatible con el perfil SUNAT, digest del documento sin `Signature`,
  canonicalización de `SignedInfo` y verificación de la firma.
- [x] Emitir en UBL los campos opcionales de modelo:
  `operation_type`, `issue_time`, `due_date`, `legends` y `observation`.
- [x] Emitir descuentos y cargos globales (`AllowanceCharge`).
- [x] Emitir cuotas (`PaymentTerms`) y anticipos (`PrepaidPayment`).
- [x] Emitir referencias documentales adicionales.
- [x] Emitir orden de compra, guías, medios de pago, detracción y percepción.
- [x] Emitir ajustes por línea y códigos/atributos de producto.
- [x] Validar en SUNAT BETA una factura con campos avanzados:
  `10703410001-01-F001-2`, CDR `0`, aceptada.
- [x] Añadir catálogos tipados para comprobantes, operaciones y afectación IGV.
- [x] Añadir retención y subtotales de ISC, ICBPER y otros tributos por línea.
- [x] Incluir ISC, ICBPER y otros tributos en el `TaxTotal` global.
- [x] Añadir datos extendidos del emisor, delivery, incoterm y agente de ventas.
- [x] Ampliar catálogos tipados con monedas, medios de pago y motivos de nota de crédito.
- [x] Añadir changelog, badges y workflow de publicación por tags.
- [x] Preparar metadatos y empaquetado para crates.io.
- [x] Diferenciar `Invoice`, `CreditNote` y `DebitNote` en raíz, líneas,
  cantidades y total monetario.
- [x] Crear ejemplo ejecutable `examples/credit_note.rs`.
- [x] Enviar nota de crédito a BETA:
  `10703410001-07-FC01-1`, CDR `0`, aceptada.
- [x] Enviar boleta a BETA:
  `10703410001-03-B001-1`, CDR `0`, aceptada.
- [x] Enviar nota de débito a BETA:
  `10703410001-08-FD01-1`, CDR `0`, aceptada.
- [x] Alinear el orden UBL de notas con `notacr.xml.twig` de Greenter PHP.
- [x] Validar XML bien formado y estructura UBL mínima antes de firmar mediante la feature opcional `validate-xml`.
- [x] Añadir fixtures XML/CDR estructurales y tests de firma.
- [x] Ejecutar test de firma real con el certificado demo PFX.

## Pendiente

- [x] Ejecutar prueba real contra BETA de SUNAT:
  `10703410001-01-F001-1`, CDR `0`, aceptada.
- [x] Ubicar `ds:Signature` dentro de `ext:UBLExtensions`, como exige UBL.
- [x] Añadir código de establecimiento anexo `0000` para pruebas.
- [x] Añadir `cac:AlternativeConditionPrice` y `cbc:PriceTypeCode` por línea.
- [x] Añadir `cac:TaxTotal`/`cac:TaxSubtotal` por línea.
- [x] Añadir afectación IGV gravada `TaxExemptionReasonCode=10`.
- [x] Añadir desglose global `cac:TaxSubtotal`.
- [x] Añadir tipo de operación `listID=0101` (venta interna).
- [x] Añadir condiciones de pago `FormaPago=Contado`.
- [x] Corregir nombre ZIP/XML al formato SUNAT
  `{RUC}-{tipo}-{serie}-{correlativo}.zip`.
- [x] Crear ejemplo ejecutable local `examples/demo.rs` con verificación de firma.
- [x] Manejar respuestas SOAP con namespaces y Faults de forma robusta.
- [x] Añadir catálogo inicial de códigos de error SUNAT y resumen legible.
- [x] Implementar `get_status(ticket)` para consulta de tickets.
- [x] Validar en BETA la nota de débito.
- [x] Validar `Summary` y `Voided` en BETA, incluyendo consulta de ticket.
- [x] Añadir consulta de estado/ticket (`getStatus`).
- [x] Añadir resúmenes diarios y bajas.
- [x] Añadir validación XSD opcional mediante `libxml2` y feature `xsd`.
- [x] Documentar uso de esquemas oficiales externos y resolución de imports.
- [x] Añadir CI, configuración de `cargo-deny` y documentación de seguridad.
- [x] Ejecutar `cargo-deny` en CI y documentar publicación semver y docs.rs.
- [x] Ampliar catálogos tipados SUNAT para identificación, documentos, tributos,
  monedas, medios de pago y motivos de notas.

## Validaciones ejecutadas

```text
cargo check
cargo check --features blocking
cargo test --all-features
```

Estado actual: todas pasan. El envío a producción no está habilitado por
defecto; la prueba de red debe hacerse contra BETA y nunca con credenciales
reales incluidas en el código.

## Resultado de prueba BETA

```text
SUNAT success: true
CDR 0: La Factura numero F001-1, ha sido aceptada
```

## Backlog de mejoras (análisis 2026-12-11)

Ordenado por prioridad. Cada ítem debe cerrarse con test y, si afecta el XML,
con una prueba en BETA.

### P1 — Correcciones funcionales (afectan la aceptación en SUNAT)

- [x] **Afectación IGV por ítem**: `TaxExemptionReasonCode` está fijo en `10` y la
  categoría global en `S`/`1000 IGV` (`src/ubl.rs`, `lines` y `header`). Integrar
  `TaxAffectation` en `Item` y emitir la categoría y el tributo correctos
  (gravado 10, exonerado 20/`9997`, inafecto 30/`9998`, exportación 40/`9995`,
  gratuito/`9996`), con un `TaxSubtotal` global por cada tipo de tributo.
- [x] **Motivo de nota de crédito/débito**: `DiscrepancyResponse/ResponseCode` está
  fijo en `01`. Usar `CreditNoteReason` / `DebitNoteReason` en `Note`.
- [x] **Montos con `Decimal`**: migrar de `f64` a `rust_decimal`, redondear por línea
  antes de sumar y evitar descuadres de céntimos entre líneas y totales.
- [x] **Coherencia de totales**:
  - La cuota `FormaPago=Contado` usa `subtotal + tax`; debe coincidir con
    `PayableAmount` (ISC, ICBPER, cargos, descuentos y anticipos).
  - `TaxTotal/TaxAmount` de cada línea debe incluir ISC, ICBPER y otros tributos,
    no solo el IGV.
- [x] **Comportamiento igual en async y blocking**: si llega un HTTP 200 con fault y
  sin `applicationResponse`, `send_blocking` devuelve `Err(Cdr)` mientras que
  `send` devuelve `BillResult { error }`. Alinear y añadir un test.
- [x] **Posible panic con la feature `blocking`**: `Greenter` crea siempre un
  `reqwest::blocking::Client`; si se construye o destruye dentro de tokio, puede
  hacer panic. Crearlo en perezoso o separar los clientes async y blocking.

### P2 — Refactor y deuda técnica

- [x] Unificar la interpretación de respuestas de `send`, `send_summary` y
  `get_status` (async y blocking) en helpers compartidos.
- [x] Reemplazar `header()` (27 argumentos) por un struct de contexto.
- [x] Eliminar `.replace("</Invoice>", …)` y generar el cierre según la raíz UBL.
- [x] Estructurar con `quick_xml::Writer` el ensamblado de la raíz y del
  encabezado UBL.
- [x] Estructurar con `quick_xml::Writer` el ensamblado de las líneas UBL.
- [x] Centralizar los fragmentos auxiliares mediante `write_fragment()` y
  ensamblarlos con `quick_xml::Writer`.
- [x] Insertar la firma en `ext:ExtensionContent` sin búsquedas de texto
  (`src/sign.rs`).
- [x] Eliminar el `DeflateEncoder` muerto de `zip_xml` (`src/client.rs`).
- [x] Eliminar el stub `_document_types` de `src/client.rs`.
- [x] Eliminar `cdr_service()`, que devolvía una URL de producción incorrecta y no
  se utilizaba.
- [x] Usar los catálogos tipados (`DocumentType`, `DocumentIdType`, `Currency`,
  `OperationType`, `PaymentMethod`) en los modelos principales.
- [x] Resolver los avisos de clippy (`format!` dentro de `format!`,
  `too_many_arguments`).
- [x] Añadir `cargo clippy -D warnings` al CI.
- [x] Actualizar `zip` a una versión corregida (`9.2.3`) y validar la
  consistencia entre cabeceras locales y el directorio central al leer CDR.
- [x] Migrar `chrono` a `jiff`: los modelos públicos usan
  `jiff::civil::Date`; `RUSTSEC-2026-0543` ya no se ignora en `deny.toml`.

### P3 — Validación de negocio

- [x] RUC del emisor: 11 dígitos y dígito verificador.
- [x] Formato de serie-correlativo (`F001-1`, `B001-1`, etc.) y coherencia entre la
  serie y el tipo de documento (F → factura, B → boleta).
- [x] Boleta de más de S/700: exigir que el cliente esté identificado.
- [x] Notas: validar que el tipo y la serie de `reference_id` sean coherentes.
- [x] Ampliar `sunat_error_description` con los principales códigos oficiales
  de autenticación, archivos, XML, pruebas y validación UBL.

### P4 — Tests

- [x] Snapshots del XML generado para factura, boleta, NC, ND, resumen y baja.
- [x] Tests de totales con descuentos, cargos, anticipos, ISC, ICBPER y
  afectaciones mixtas.
- [x] Tests de `Summary` y `Voided`.
- [x] Tests de parseo de faults SOAP y de las respuestas de `getStatus` (98, 99, 0).

### P5 — Housekeeping

- [x] Añadir el archivo `LICENSE` (MIT, declarado en `Cargo.toml`).
- [x] Escribir los XML firmados de ejemplo en el directorio ignorado `out/`.
- [x] Documentar el entorno por defecto (`Homologation`).
- [x] Corregir la ruta antigua `/Volumes/HDD/...` en la sección "Completado".

## Backlog de revisión (segunda revisión 2026-12-11)

Hallazgos de la revisión del backlog anterior. Los puntos fiscales deben
validarse en BETA con ítems no gravados, gratuitos y notas sobre boletas.

### R1 — Críticos (SUNAT puede rechazar el documento)

- [x] **`TaxScheme` según afectación**: hoy siempre es `1000 / IGV / VAT` por línea
  y en el global (`src/ubl.rs`, `line_xml` y `global_tax_subtotals`). Emitir
  exonerado `9997 EXO VAT`, inafecto `9998 INA FRE`, exportación `9995 EXP FRE` y
  gratuito `9996 GRA FRE`. Ampliar el test
  `emits_tax_affectation_per_line_and_global_subtotals` para que verifique el
  `TaxScheme`.
- [x] **Operaciones gratuitas**:
  - `TaxAffectation::Free` emite `TaxExemptionReasonCode=9996`, que es un código de
    tributo (catálogo 05), no de afectación (catálogo 07). Usar `21`.
  - Las gratuitas gravadas (11–16) e inafectas (31–36) no deben sumar IGV al
    `TaxTotal` cobrable ni al `PayableAmount`.
  - Los ítems gratuitos no deben sumar a `LineExtensionAmount` global ni a
    `PayableAmount`; su `PriceAmount` es 0 y el valor referencial va con
    `PriceTypeCode 02`.
  - Añadir los códigos 17 (IVAP) y 37 al catálogo.
- [x] **Validación de series de notas** (`validate_note_id`, `src/validation.rs`):
  - No exigir `FC`/`FD`: la serie es `F` o `B` seguida de 3 alfanuméricos
    (`F001`, `FC01`, `B001` y `BC01` son válidas).
  - La primera letra debe coincidir con el documento referenciado: `F` para
    factura (01) y `B` para boleta (03).
  - Aplicar el mismo criterio a las series de factura y boleta: letra + 3
    alfanuméricos, no solo dígitos.
- [x] **Orden de elementos según el XSD UBL 2.1**:
  - Invoice: `OrderReference` → `BillingReference` → `DespatchDocumentReference`
    → `AdditionalDocumentReference`.
  - `PrepaidPayment` debe ir después de `PaymentTerms`, no antes de
    `AccountingSupplierParty`.
  - Notas: `DiscrepancyResponse` y `BillingReference` antes de las demás
    referencias.
  - Revisar la posición de `AgentParty`, `Delivery` y `DeliveryTerms`.
  - Añadir un test con la feature `xsd` contra los esquemas oficiales.
- [x] Enviar exonerado, inafecto, gratuito y nota sobre boleta a BETA
  (CDR `0` en los cuatro casos, usando el certificado demo).
  El gratuito necesitó una base y un tributo **referenciales** en su
  `TaxSubtotal` global sin incluirlos en el impuesto ni total cobrable.
- [x] Validar con `Archivos XSD (1).zip` proporcionado localmente por el usuario
  (SHA-256 `5cac9d9353521340fbc15d23f465a4946b004535b9ff411541c87da01694dbd5`):
  el test `xsd` pasó para factura avanzada, exonerada, inafecta, gratuita,
  factura con cantidad fraccionaria y notas de crédito/débito. Sus 78 esquemas
  UBL 2.1 son idénticos byte por byte a OASIS; CI usa el paquete normativo
  OASIS porque la descarga directa de SUNAT responde HTTP 403.
  El ZIP XSL del 17/11/2026 incluye reglas adicionales con dependencias
  `local:///` de SUNAT y no se ejecutó como prueba local autónoma.

### R2 — Medios

- [x] **Decimales de la cantidad**: `money(i.quantity)` redondea a 2 decimales
  (1.125 → `1.12`) mientras que el total de la línea usa el valor completo.
  Emitir la cantidad sin redondear (SUNAT admite hasta 10 decimales).
- [x] **Redondeo half-up**: `Decimal::round_dp` usa redondeo bancario
  (0.125 → 0.12). Usar
  `round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)`, como
  Greenter PHP.
- [x] **Descuentos y cargos globales que afectan la base**: los descuentos
  `02`/`04` y cargos `49` ajustan la base y el IGV; `AllowanceTotalAmount`
  y `ChargeTotalAmount` solo recogen los ajustes que no afectan la base.
  El `04` se resta de la base IGV y del IGV, pero no de
  `LineExtensionAmount` ni de `TaxInclusiveAmount`; `PayableAmount` resta
  el anticipo pagado con IGV. Validado en BETA con `F001-47025624`
  (descuento `02`), `F001-47025628` (cargo `49`), `F001-47026228`
  (mixto gravado/exonerado) y `F001-47026350` (anticipo `04`), todos con
  CDR `0`. También se emite el RUC del emisor del anticipo en
  `AdditionalDocumentReference/cac:IssuerParty`. XSD UBL 2.1 en los tests.
- [ ] **Resumen diario (RC) completo**: soportar montos exonerados (02), inafectos (03), de
  exportación (04) y gratuitos (05); ISC, ICBPER y otros tributos; y la
  `BillingReference` obligatoria para las notas 07/08 dentro del resumen.
  Implementado y validado con XSD SUNAT 2.0. Caso mixto sin gratuitas y
  nota vinculada: BETA `RC-20261211-92`, ticket `1797025119007`, CDR `0`.
  Se añadió la desagregación gratuita `06`–`09` y el IGV referencial
  `9996`, además de validaciones de total, estado, serie y referencia.
  La actualización de reglas de julio de 2026 programa la desactivación
  de `05` y el uso de `06`–`09` para el 01/01/2027. En BETA (11/12/2026)
  el servicio rechazó `05` por la regla XSL (ticket `1797025657917`) y
  `06`–`09` porque su catálogo 11 aún no los contiene (tickets
  `1797026372541`, `1797026368495`, `1797026375245` y `1797026377783`).
  No marcar completo hasta obtener un CDR `0` para gratuitas con el
  catálogo definitivo. Reproducir con `scripts/beta-r2.sh` a partir del
  01/01/2027. La estructura del RC se valida en CI contra el XSD SUNAT 2.0
  descargado del release `schemas-2022`.

### R3 — Menores

- [x] **Una sola fuente de verdad**:
  - Eliminado `Item.tax_code: String`, que quedó sin uso y duplicaba a
    `tax_affectation`.
  - `validation::line_total` reutiliza `ubl::line_amounts`, sin duplicar el
    cálculo ni la lista de afectaciones gravadas.
- [x] **Validación no evitable**: `Invoice::xml()` y `Note::xml()` vuelven a
  validar los campos públicos antes de serializar; `signed_xml()` y los
  envíos async/blocking pasan por `xml()`. Tests mutan documentos después
  de `build()` para comprobar que se rechazan.
- [x] **Tope de S/700 por moneda**: se compara el total con 700 solo para
  boletas en PEN. No se aplica el umbral en otras monedas sin un tipo de
  cambio; tests cubren PEN (700 y 700.01), USD y EUR.
- [x] **Migrar de `chrono` a `jiff`**: `NaiveDate` se sustituyó por
  `jiff::civil::Date` en los modelos públicos y `RUSTSEC-2026-0543` se
  eliminó de `deny.toml`.

## Backlog de revisión (tercera revisión 2026-12-11, v0.2.0)

### T1 — Importante

- [x] **Tributo 9996 repetido en el `TaxTotal` global**: `global_tax_subtotals`
  (`src/ubl.rs`) agrupa por `scheme_id` y emite un único subtotal `9996` con
  la base y el IGV referencial sumados. Test con gratuitos gravados (`15`) e
  inafectos (`37`) en `tests/core.rs`. Validado en BETA con
  `F001-47028981`, CDR `0`.

### T2 — Menores

- [x] **Tests XSD que pasan en silencio**: al faltar `GREENTER_UBL_XSD_DIR` o
  `GREENTER_SUNAT_20_XSD_DIR` se imprime un aviso; siguen ejecutándose en CI.
- [x] **Variante duplicada `TaxAffectation::Free`**: marcada `#[deprecated]`
  con eliminación prevista para `0.3.0`.
- [x] **Redondeo del resumen diario**: los importes del RC usan `money()`
  (half-up), incluido el porcentaje de IGV.
- [x] **Escala de la cantidad**: `build()` y `xml()` rechazan cantidades con
  más de 10 decimales.
- [x] **Scripts BETA en el paquete**: `examples/beta_r1.rs` y
  `examples/beta_r2.rs` se excluyen de `cargo package`.

## Backlog de revisión (cuarta revisión 2026-12-11, v0.2.2)

Observaciones menores; ninguna afecta a la aceptación actual en SUNAT BETA.

- [x] **`TaxExemptionReasonCode` en el subtotal global**: los
  `TaxSubtotal` globales omiten `TaxExemptionReasonCode`; el código queda solo
  en el nivel de línea. Snapshots y tests actualizados. Validado en BETA con
  `F001-47030716` (gratuitos `15`/`37`) y `F001-47030715` (mixto), CDR `0`.
- [x] **Cantidad y precio válidos**: `build()` y `xml()` rechazan cantidades
  menores o iguales a 0 y precios unitarios negativos. Tests cubren facturas
  y notas.
- [x] **XSD al publicar**: `publish.yml` reutiliza la composite action
  `.github/actions/prepare-xsd`, que descarga UBL 2.1 y SUNAT 2.0 con checksum
  antes de ejecutar los tests.

## Backlog de revisión (quinta revisión 2026-12-11, v0.8.0)

### Q1 — Importantes

- [x] **Paginación del PDF**: `PdfPainter` pagina en A4 y calcula el alto
  dinámico del ticket. Tests con 200 líneas A4 y ticket largo.
- [x] **Columnas fijas y descripciones en varias líneas**: las líneas usan
  posiciones X fijas y la descripción se reparte en varias filas; los importes
  quedan en la primera. Test con descripción de 200 caracteres.
- [x] **Éxito de `getStatusCdr`**: `success` se basa en que llegue el CDR o en
  `statusCode = 0`. Tests con `0004` con contenido, `0004` sin contenido y `0`.
- [ ] Verificar `getStatusCdr` con una consulta real en producción; requiere un
  comprobante válido ya emitido.

### Q2 — Menores

- [x] **QR en el PDF**: se dibuja la matriz de `qrcode` como rectángulos.
- [x] **Columnas alineadas en el PDF**: resuelto con las columnas fijas de Q1.
- [x] **Código de depuración en `send_to`**: eliminado `GREENTER_DEBUG_SOAP`.
- [x] **API de `amount_in_words`**: se añadió `amount_in_words_currency()` y
  `legend_1000_currency()` con `Currency` y error para montos negativos; se
  mantiene la API anterior.
- [x] **Releases**: Q1/Q2 se agrupan en `0.8.1` en lugar de varias versiones.

## Backlog de revisión (sexta revisión 2026-12-11, v0.8.1)

Hallazgos menores; ninguno afecta el XML ni el envío a SUNAT.

- [x] **Semántica de `success` en `getStatusCdr`**: `success` usa
  `cdr.is_accepted()`; un CDR rechazado (`2xxx`) devuelve `false`. Test con CDR
  `2326` empaquetado en ZIP.
- [x] **Líneas partidas en el PDF**: el índice solo aparece en la primera fila,
  `wrap_words()` corta por palabras y solo divide una palabra si no cabe sola.
  Test con descripción larga y palabra que excede la columna.
- [x] **Marcar la API anterior como obsoleta**: `amount_in_words(&str)` y
  `legend_1000(&str)` están `#[deprecated]` desde `0.8.2`; se mantienen por
  compatibilidad.
- [x] **Tag `v0.8.1` fuera de `master`**: no se mueve el tag. La próxima
  publicación será `0.8.2` desde `master` cuando se reanude crates.io.

## Roadmap de paridad con Greenter PHP (2026-12-11)

Comparación con https://github.com/thegreenter/greenter y https://greenter.dev.
Cada fase debe cerrarse con tests, snapshots y, cuando aplique, validación XSD
y una prueba en BETA.

### Fase 1 — Hash, QR y consulta de CDR (poco esfuerzo, mucho valor)

- [x] Extraer el `DigestValue` (hash) del XML firmado y exponerlo en la API
  mediante `Greenter::signed_document()` → `SignedDocument { xml, digest_value }`.
- [x] Generar la cadena del QR de la representación impresa con
  `Invoice::qr_string()` y `Note::qr_string()`, siguiendo los diez campos de
  SUNAT. No se generó la imagen; queda como extensión opcional.
- [x] Implementar `getStatusCdr` async y blocking contra
  `billConsultService`, con `StatusCdrResult`. Solo producción y comprobantes
  de facturación; cubierto con pruebas SOAP simuladas.
- [x] Ampliar `SunatEnvironment` con `bill_service()`, `other_cpe_service()` y
  `consult_service()`. Retención/percepción existen en Beta y producción;
  consulta CDR solo en producción.
- [x] Añadir un helper para la leyenda `1000`: `letters::amount_in_words()`,
  `letters::legend_1000()`, `Invoice::legend_1000()` y `Note::legend_1000()`.

### Fase 2 — Retención, percepción y resumen de reversiones

- [x] Modelo y XML de **Retención (20)** con namespaces SUNAT
  (`Retention-1`), validado contra XSD 2.0 y en BETA (`R001-47032977`, CDR `0`).
- [x] Modelo y XML de **Percepción (40)** (`Perception-1`), validado contra
  XSD 2.0 y en BETA (`P001-47032977`, CDR `0`).
- [x] Envío por `sendBill` con `send_retention()`/`send_perception()` al
  endpoint `ol-ti-itemision-otroscpe-gem` (Beta y producción), incluyendo
  variantes blocking.
- [x] **Resumen de reversiones (RR)**: modelo, XML y envío con
  `send_reversion()` por `sendSummary` al endpoint de retención/percepción;
  `get_status_reversion()` consulta el ticket. BETA: tickets
  `1797032995721` y `1797032995958`, estado `0`.
- [x] Validaciones de negocio, snapshots, XSD SUNAT y pruebas en BETA con
  `examples/beta_r4.rs`.

### Fase 3 — Parser de XML

- [x] Parsear XML UBL 2.1 a los modelos de Rust: factura, boleta, notas, RC,
  RA, retención, percepción y reversión mediante `greenter::parse`.
- [x] Test de ida y vuelta: generar → parsear → regenerar, y comparar. Incluye
  factura con extras, boleta, notas, RC, RA, retención, percepción, reversión,
  detracción y percepción/retención a nivel de factura.
- [x] Caso de uso: leer comprobantes recibidos y reprocesar documentos guardados
  con `parse::document()`.

### Fase 4 — Representación impresa (feature opcional `report`)

- [x] Plantillas HTML (`askama`) para factura, boleta, notas, retención y
  percepción, con QR SVG cuando se proporciona el hash firmado.
- [ ] Plantilla HTML de guía de remisión (requiere el modelo de Fase 5).
- [x] Generación de PDF sin wkhtmltopdf (`printpdf`) para factura, boleta,
  notas, retención y percepción.
- [x] Formatos PDF A4 y ticket de 80 mm.
- [x] Ejemplo `examples/report.rs` que escribe HTML y PDF en `out/reports/`.

### Transversal

- [x] Completar `sunat_error_description` con los 2.077 códigos de error y
  observación de `CódigosRetorno` (SUNAT, 25/11/2026). Conserva los mismos
  códigos de agosto y actualiza los mensajes `2993` y `3462`. Incluye todo el
  catálogo comparado de Greenter `xcodes`; la tabla se puede regenerar con
  `scripts/import-sunat-codes.py`.
- [x] Incorporar reglas locales de SUNAT para factura, boleta y notas en
  `validation.rs`: numeración, identificación, ítems, tributos, motivo de
  notas, ajustes por línea y cuotas de factura. Incluye tasa uniforme de IGV
  (`3462`), con la excepción NRUS de la boleta `0113`. Cubiertas con tests y XSD.
- [ ] Verificar en BETA las reglas que dependen de padrones, tasas vigentes
  o del comprobante referenciado. El archivo del 25/11/2026 programa para el
  01/01/2027 el contraste de la tasa de IGV/IVAP vigente (`2993`) y cambios en
  los subtotales; la validación local comprueba la tasa positiva y su coherencia,
  sin confirmar la tasa vigente para cada régimen.
- [x] Replicar en BETA los ejemplos de Greenter que aún no se han probado:
  exportación, contingencia, ICBPER, detracción y forma de pago a crédito.
  Validado con `examples/beta_r3.rs`: `F001-47032260`, `0001-47032261`,
  `F001-47032262`, `F001-47032263` y `F001-47032264`, todos con CDR `0`.
- [ ] Evaluar una API de consulta de validez de comprobantes (REST SUNAT con
  OAuth) para validar comprobantes de proveedores.

### Fase 5 — Guía de remisión electrónica (GRE) por la API REST de SUNAT

Reglas de referencia: Excel "Validaciones GRE" de SUNAT del 06/11/2026.

- [x] **5.1 Guía remitente (`09`) básica**: `SenderDespatch`, XML, validaciones,
  parser, snapshot y XSD. Diez casos aceptados (código `0`) el 29/12/2026 en
  `gre-test.nubefact.com`, servidor de pruebas de un tercero; no se ha probado
  contra SUNAT, y no se encontró un entorno BETA oficial para la API REST.
- [ ] **5.2 Cliente REST** (`GreClient`): token OAuth2 con renovación, envío del
  ZIP con SHA-256, consulta del ticket y CDR, async y blocking. Añadir los 59
  códigos de retorno propios de la GRE.
- [ ] **5.3 Casos especiales de la `09`**: motivos `08`, `09` y `19`,
  contenedores, puertos y aeropuertos, y autorizaciones especiales.
- [ ] **5.4 Guía transportista (`31`)**: la plantilla de Greenter 5.5.0 no incluye
  remitente, subcontratador ni pagador del flete; partir de las reglas de SUNAT.
- [ ] **5.5 Representación impresa** con el QR que devuelve el CDR.
- Fuera de alcance: guía por evento (la regla 3374 rechaza ese campo).
- `ParsedDocument` no incluye la guía para no romper `match` exhaustivos en 0.9;
  añadirla en la próxima versión incompatible.

## Paridad con Greenter PHP 5.5.0 (29/12/2026)

- [x] Reglas SUNAT vigentes desde el 01/01/2027 y novedades de 5.4 y 5.5; el
  detalle está en `CHANGELOG.md` y los casos en `tests/sunat_2027.rs`.
- [x] Validar los XML con los XSD oficiales y con las XSL de SUNAT simulando el
  02/01/2027 (plantillas comunes recreadas, no las originales).
- [ ] Obtener CDR `0` en BETA desde el 01/01/2027: contrato, nota de débito `13`,
  resumen con `06`–`09` (`scripts/beta-r2.sh`) y baja `25`/`28`/`56`.
- [ ] Percepción e IVAP (`1016`) en el resumen diario: brecha previa.
