# greenter

Rust library for electronic invoicing with SUNAT Peru. The current implementation
contains the core invoice/credit-note/debit-note flow:

1. Build a UBL 2.1 document.
2. Sign it with XMLDSig using an RSA private key.
3. Package it as ZIP and send `sendBill` over SOAP.
4. Decode and parse the returned CDR.

The default endpoint is SUNAT **homologación**. Credentials are never stored in
the source code; provide them at runtime.

## Certificate formats

Both PEM (private key and certificate in the same PEM input) and PFX/PKCS#12 are
supported:

```rust
use greenter::{Certificate, Greenter, SunatEnvironment};

let pem = std::fs::read("certificate.pem")?;
let see = Greenter::builder()
    .environment(SunatEnvironment::Homologation)
    .pem(&pem)?
    .clave_sol("20000000001", "MODDATOS", "moddatos")
    .build()?;
```

For PFX:

```rust
let pfx = std::fs::read("certificate.pfx")?;
let see = Greenter::builder()
    .pfx(&pfx, "certificate-password")?
    .clave_sol("20000000001", "MODDATOS", "moddatos")
    .build()?;
```

`send()` is asynchronous. Enable the `blocking` feature and use
`send_blocking()` for synchronous applications.

## Important

The XML signature path is deliberately isolated in `sign`. Before production
use, validate the generated signature and complete XML canonicalization/XSD
conformance tests against SUNAT fixtures and a real homologación certificate.
The service must not be used with production credentials until that validation
has been completed.


## Daily summaries, voided documents and XML validation

`send_summary()` submits a daily summary or voided document and returns a
SUNAT ticket. Use `get_status(ticket)` to retrieve its processing status.

The optional `validate-xml` feature validates XML well-formedness and the
minimum SUNAT UBL structure before signing:

```toml
greenter = { version = "0.1", features = ["validate-xml"] }
```

Development checks:

```text
cargo fmt --all -- --check
cargo check --all-targets --all-features
cargo test --all-features
cargo deny check
```

BETA examples require runtime credentials and certificate variables; no
certificate or production credential is committed to the repository.
