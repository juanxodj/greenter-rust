use crate::{
    error::{GreenterError, Result},
    model::CdrResponse,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use quick_xml::{events::Event, Reader};
use std::io::{Cursor, Read};

pub fn read_cdr_zip(encoded: &str) -> Result<CdrResponse> {
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|e| GreenterError::Cdr(e.to_string()))?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    archive.validate_header_consistency()?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if file.name()?.to_ascii_lowercase().ends_with(".xml") {
            let mut xml = String::new();
            file.read_to_string(&mut xml)?;
            return parse_cdr(&xml);
        }
    }
    Err(GreenterError::Cdr("CDR ZIP does not contain XML".into()))
}

pub fn parse_cdr(xml: &str) -> Result<CdrResponse> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut current = String::new();
    let mut result = CdrResponse {
        id: None,
        code: None,
        description: None,
        notes: vec![],
        reference: None,
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                current = String::from_utf8_lossy(e.local_name().as_ref()).to_string()
            }
            Ok(Event::Text(e)) => {
                let value = String::from_utf8_lossy(e.as_ref()).into_owned();
                match current.as_str() {
                    "ReferenceID" => {
                        if result.id.is_none() {
                            result.id = Some(value);
                        }
                    }
                    "ResponseCode" => result.code = Some(value),
                    "Description" => result.description = Some(value),
                    "Note" => result.notes.push(value),
                    "DocumentDescription" => result.reference = Some(value),
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(GreenterError::Cdr(e.to_string())),
            _ => {}
        }
    }
    Ok(result)
}
