use crate::error::{GreenterError, Result};
use quick_xml::{events::Event, Reader};

/// Validates XML well-formedness and the minimum UBL envelope required by SUNAT.
pub fn validate_document(xml: &str) -> Result<()> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut root = None;
    let mut has_extensions = false;
    let mut has_id = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                let name = String::from_utf8_lossy(tag.local_name().as_ref()).into_owned();
                if root.is_none() {
                    root = Some(name.clone());
                }
                has_extensions |= name == "UBLExtensions";
                has_id |= name == "ID";
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(GreenterError::Xml(error.to_string())),
        }
    }
    let valid_root = matches!(
        root.as_deref(),
        Some("Invoice")
            | Some("CreditNote")
            | Some("DebitNote")
            | Some("SummaryDocuments")
            | Some("VoidedDocuments")
    );
    if !valid_root {
        return Err(GreenterError::Validation(
            "document root is not a supported SUNAT UBL document".into(),
        ));
    }
    if !has_extensions || !has_id {
        return Err(GreenterError::Validation(
            "document must contain UBLExtensions and cbc:ID".into(),
        ));
    }
    Ok(())
}

#[cfg(feature = "xsd")]
/// Validates an XML document against an XSD schema using libxml2.
pub fn validate_xsd(xml: &str, schema: &str) -> Result<()> {
    use libxml::{
        parser::Parser,
        schemas::{SchemaParserContext, SchemaValidationContext},
    };

    let parser = Parser::default();
    let document = parser
        .parse_string(xml)
        .map_err(|error| GreenterError::Xml(error.to_string()))?;
    let mut schema_parser = if schema.trim_start().starts_with('<') {
        SchemaParserContext::try_from_buffer(schema.as_bytes())
            .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?
    } else {
        SchemaParserContext::try_from_file(schema)
            .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?
    };
    let mut context = SchemaValidationContext::from_parser(&mut schema_parser)
        .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))?;
    context
        .validate_document(&document)
        .map_err(|errors| GreenterError::Validation(format!("{errors:?}")))
}

#[cfg(test)]
mod tests {
    use super::validate_document;
    #[test]
    fn rejects_malformed_xml() {
        assert!(validate_document("<Invoice>").is_err());
    }

    #[cfg(feature = "xsd")]
    #[test]
    fn validates_xml_against_inline_xsd() {
        let schema = r#"
            <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
              <xs:element name="Invoice">
                <xs:complexType>
                  <xs:sequence>
                    <xs:element name="ID" type="xs:string"/>
                  </xs:sequence>
                </xs:complexType>
              </xs:element>
            </xs:schema>
        "#;
        assert!(super::validate_xsd("<Invoice><ID>F001-1</ID></Invoice>", schema).is_ok());
        assert!(super::validate_xsd("<Invoice/>", schema).is_err());
    }
}
