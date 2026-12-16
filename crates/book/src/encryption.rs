use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const METHODS_OF_FONT_OBFUSCATION: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];
const ELEMENT_OF_ONE_ENCRYPTED_FILE: &str = "EncryptedData";
const ELEMENT_OF_THE_METHOD: &str = "EncryptionMethod";
const ATTRIBUTE_OF_THE_METHOD: &str = "Algorithm";
const ELEMENT_OF_THE_FILE: &str = "CipherReference";
const ATTRIBUTE_OF_THE_FILE: &str = "URI";
const START_OF_A_PERCENT_ENCODED_BYTE: u8 = b'%';
const DIGITS_OF_A_PERCENT_ENCODED_BYTE: usize = 2;
const BASE_OF_A_PERCENT_ENCODED_BYTE: u32 = 16;

pub(crate) fn hrefs_locked_by_drm(encryption_xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(encryption_xml);
    let mut locked_hrefs = Vec::new();
    let mut is_method_font_obfuscation = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                match element.local_name().as_ref() {
                    ELEMENT_OF_ONE_ENCRYPTED_FILE => is_method_font_obfuscation = false,
                    ELEMENT_OF_THE_METHOD => {
                        is_method_font_obfuscation = attribute(&element, ATTRIBUTE_OF_THE_METHOD)
                            .is_some_and(|method| {
                                METHODS_OF_FONT_OBFUSCATION.contains(&method.as_str())
                            });
                    }
                    ELEMENT_OF_THE_FILE if !is_method_font_obfuscation => {
                        if let Some(uri) = attribute(&element, ATTRIBUTE_OF_THE_FILE) {
                            locked_hrefs.push(href_from_the_archive_root(&uri));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => return locked_hrefs,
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

pub(crate) fn href_from_the_archive_root(uri: &str) -> String {
    let uri = uri.as_bytes();
    let mut bytes = vec![b'/'];
    let mut index = usize::from(uri.first() == Some(&b'/'));
    while let Some(&byte) = uri.get(index) {
        let digits = uri.get(index + 1..index + 1 + DIGITS_OF_A_PERCENT_ENCODED_BYTE);
        let encoded_byte = digits
            .filter(|_| byte == START_OF_A_PERCENT_ENCODED_BYTE)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, BASE_OF_A_PERCENT_ENCODED_BYTE).ok());
        match encoded_byte {
            Some(encoded_byte) => {
                bytes.push(encoded_byte);
                index += 1 + DIGITS_OF_A_PERCENT_ENCODED_BYTE;
            }
            None => {
                bytes.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests;
