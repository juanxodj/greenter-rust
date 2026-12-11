# Changelog

Todos los cambios relevantes de `greenter` se documentan en este archivo.

## [Unreleased]

- Los descuentos globales `02`/`04` y cargos `49` ajustan la base imponible,
  el IGV y los totales del comprobante.
- `SummaryDetail` admite la desagregación de operaciones gratuitas `06`–`09`
  y el IGV referencial `9996`; `free` conserva el código `05`.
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
