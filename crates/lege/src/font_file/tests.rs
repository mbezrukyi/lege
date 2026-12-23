use super::{Table, file_of, renamed, tables_in};

const FONT: &[u8] =
    include_bytes!("../../../../tests/books/brought-fonts/EPUB/fonts/harbour-mono.ttf");

fn tables_beside_name(file: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    tables_in(file, 0)
        .unwrap()
        .into_iter()
        .filter(|table| &table.tag != b"name")
        .map(|Table { tag, data, .. }| (tag, data))
        .collect()
}

#[test]
fn renamed_font_changes_only_its_names() {
    let file = renamed(FONT.to_vec(), "Tern").unwrap();
    assert_eq!(tables_beside_name(&file), tables_beside_name(FONT));
}

#[test]
fn file_that_ends_early_is_no_font() {
    for length in [0, 3, 11, 40, FONT.len() / 2] {
        assert!(
            renamed(FONT[..length].to_vec(), "Tern").is_none(),
            "{length}"
        );
    }
    assert!(renamed(b"This file is no font.\n".to_vec(), "Tern").is_none());
    assert!(renamed(b"wOFFwOFFwOFF".to_vec(), "Tern").is_none());
    assert!(renamed(b"wOF2wOF2wOF2".to_vec(), "Tern").is_none());
}

#[test]
fn first_font_of_collection_is_taken() {
    let header = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10";
    let mut tables = tables_in(FONT, 0).unwrap();
    tables.retain(|table| &table.tag != b"name");
    let mut collection = header.to_vec();
    collection.extend(FONT);
    let count = usize::from(u16::from_be_bytes([FONT[4], FONT[5]]));
    for index in 0..count {
        let position = header.len() + 12 + index * 16 + 8;
        let offset = u32::from_be_bytes(collection[position..position + 4].try_into().unwrap());
        let moved = offset + u32::try_from(header.len()).unwrap();
        collection[position..position + 4].copy_from_slice(&moved.to_be_bytes());
    }
    let file = renamed(collection, "Tern").unwrap();
    assert_eq!(tables_beside_name(&file), tables_beside_name(FONT));
    assert!(file_of(&FONT[..4], &tables).is_some());
}

fn with_table_changed(tag: &[u8; 4], change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut tables = tables_in(FONT, 0).unwrap();
    let table = tables.iter_mut().find(|table| &table.tag == tag);
    change(&mut table.unwrap().data);
    file_of(&FONT[..4], &tables).unwrap()
}

#[test]
fn font_that_would_break_text_shaping_is_refused() {
    let damaged = [
        (
            "no units",
            with_table_changed(b"head", |head| head[18..20].fill(0)),
        ),
        (
            "short head",
            with_table_changed(b"head", |head| head.truncate(20)),
        ),
        (
            "short header",
            with_table_changed(b"hhea", |header| header.truncate(30)),
        ),
        (
            "no metrics",
            with_table_changed(b"hhea", |header| header[34..36].fill(0)),
        ),
        (
            "short metrics",
            with_table_changed(b"hmtx", |metrics| metrics.truncate(10)),
        ),
        ("no glyph count", with_table_changed(b"maxp", Vec::clear)),
        (
            "glyph past last",
            with_table_changed(b"cmap", |characters| characters[36..40].fill(255)),
        ),
    ];
    for (damage, file) in damaged {
        assert!(renamed(file, "Tern").is_none(), "{damage}");
    }
    let whole = with_table_changed(b"head", |_| {});
    assert!(renamed(whole, "Tern").is_some());
}
