# TASK — Migración Greenter PHP → Rust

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

- [x] Crear crate Rust `greenter` en `/Volumes/HDD/Projects/greenter`.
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
