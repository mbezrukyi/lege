use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const FONT_OBFUSCATION_ALGORITHM: &str = "http://www.idpf.org/2008/embedding";
const ADOBE_FONT_OBFUSCATION_ALGORITHM: &str = "http://ns.adobe.com/pdf/enc#RC";
const ENCRYPTED_FILE_ELEMENT: &str = "EncryptedData";
const METHOD_ELEMENT: &str = "EncryptionMethod";
const METHOD_ATTRIBUTE: &str = "Algorithm";
const FILE_ELEMENT: &str = "CipherReference";
const FILE_ATTRIBUTE: &str = "URI";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    FontObfuscation,
    AdobeFontObfuscation,
    Drm,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EncryptedFile {
    pub(crate) href: String,
    pub(crate) method: Method,
}

pub(crate) fn encrypted_files(encryption_xml: &str) -> Vec<EncryptedFile> {
    let mut reader = Reader::from_str(encryption_xml);
    let mut files = Vec::new();
    let mut method = Method::Drm;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                match element.local_name().as_ref() {
                    ENCRYPTED_FILE_ELEMENT => method = Method::Drm,
                    METHOD_ELEMENT => {
                        method = match attribute(&element, METHOD_ATTRIBUTE).as_deref() {
                            Some(FONT_OBFUSCATION_ALGORITHM) => Method::FontObfuscation,
                            Some(ADOBE_FONT_OBFUSCATION_ALGORITHM) => Method::AdobeFontObfuscation,
                            _ => Method::Drm,
                        };
                    }
                    FILE_ELEMENT => {
                        if let Some(href) = attribute(&element, FILE_ATTRIBUTE) {
                            files.push(EncryptedFile { href, method });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => return files,
            Ok(_) => {}
        }
    }
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    element
        .attributes()
        .filter_map(Result::ok)
        .find(|attribute| attribute.key.local_name().as_ref() == name)
        .map(|attribute| attribute.value.to_string())
}

#[cfg(test)]
mod tests;
