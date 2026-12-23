use super::read_back;

const SHA1_OF_ABC: [u8; 20] = [
    0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50, 0xc2, 0x6c,
    0x9c, 0xd0, 0xd8, 0x9d,
];

#[test]
fn key_is_hash_of_identifier_with_no_white_space_and_covers_first_1040_bytes() {
    let mut bytes = vec![0; 1100];
    read_back(&mut bytes, " a\tb\r\nc ");
    assert_eq!(bytes[..20], SHA1_OF_ABC);
    assert_eq!(bytes[1020..1040], SHA1_OF_ABC);
    assert!(bytes[1040..].iter().all(|byte| *byte == 0));
}

#[test]
fn file_shorter_than_key_is_read_back() {
    let mut bytes = vec![0xa9, 0x99];
    read_back(&mut bytes, "abc");
    assert_eq!(bytes, [0, 0]);
}
