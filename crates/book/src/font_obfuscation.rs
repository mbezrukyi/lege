use sha1_smol::Sha1;

const OBFUSCATED_LENGTH: usize = 1040;
const WHITE_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

pub(crate) fn read_back(bytes: &mut [u8], unique_identifier: &str) {
    let identifier = unique_identifier.replace(WHITE_SPACE, "");
    let key = Sha1::from(identifier).digest().bytes();
    let obfuscated = bytes.iter_mut().take(OBFUSCATED_LENGTH);
    for (byte, key_byte) in obfuscated.zip(key.iter().cycle()) {
        *byte ^= key_byte;
    }
}

#[cfg(test)]
mod tests;
