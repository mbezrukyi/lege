use std::ops::{Range, RangeInclusive};

const WOFF_SIGNATURE: &[u8] = b"wOFF";
const WOFF2_SIGNATURE: &[u8] = b"wOF2";
const COLLECTION_SIGNATURE: &[u8] = b"ttcf";
const FIRST_FONT_IN_COLLECTION: usize = 12;
const SIGNATURE_LENGTH: usize = 4;
const HEADER_LENGTH: usize = 12;
const TABLE_RECORD_LENGTH: usize = 16;
const TABLE_ALIGNMENT: usize = 4;
const NAME_TABLE: [u8; 4] = *b"name";
const NAME_TABLE_HEADER_LENGTH: u16 = 6;
const NAME_RECORD_LENGTH: u16 = 12;
const WINDOWS_PLATFORM: u16 = 3;
const UNICODE_ENCODING: u16 = 1;
const ENGLISH: u16 = 0x409;
const HEAD_TABLE: [u8; 4] = *b"head";
const HORIZONTAL_HEADER_TABLE: [u8; 4] = *b"hhea";
const HORIZONTAL_METRICS_TABLE: [u8; 4] = *b"hmtx";
const GLYPH_COUNT_TABLE: [u8; 4] = *b"maxp";
const CHARACTER_TABLE: [u8; 4] = *b"cmap";
const HEAD_LENGTH: usize = 54;
const UNITS_PER_EM_POSITION: usize = 18;
const ALLOWED_UNITS_PER_EM: RangeInclusive<usize> = 16..=16384;
const METRIC_COUNT_POSITION: usize = 34;
const GLYPH_COUNT_POSITION: usize = 4;
const METRIC_LENGTH: usize = 4;
const SIDE_BEARING_LENGTH: usize = 2;
const CHARACTER_TABLE_HEADER_LENGTH: usize = 4;
const ENCODING_RECORD_LENGTH: usize = 8;
const GROUPED_FORMATS: [usize; 2] = [12, 13];
const GROUPS_START: usize = 16;
const GROUP_LENGTH: usize = 12;
const FAMILY_NAME: u16 = 1;
const POSTSCRIPT_NAME: u16 = 6;
const POSTSCRIPT_NAME_THAT_GPUI_LOADS_WITHOUT_LETTER_M: &str = "SegoeFluentIcons";

struct Table {
    tag: [u8; 4],
    checksum: [u8; 4],
    data: Vec<u8>,
}

pub(crate) fn renamed(file: Vec<u8>, family: &str) -> Option<Vec<u8>> {
    let file = match file.get(..SIGNATURE_LENGTH)? {
        WOFF_SIGNATURE => wuff::decompress_woff1(&file).ok()?,
        WOFF2_SIGNATURE => wuff::decompress_woff2(&file).ok()?,
        _ => file,
    };
    let start = match file.get(..SIGNATURE_LENGTH)? {
        COLLECTION_SIGNATURE => number_at(&file, FIRST_FONT_IN_COLLECTION)?,
        _ => 0,
    };
    let signature = file.get(start..start + SIGNATURE_LENGTH)?;
    let mut tables = tables_in(&file, start)?;
    if !can_be_shown(&tables)? {
        return None;
    }
    tables.retain(|table| table.tag != NAME_TABLE);
    tables.push(Table {
        tag: NAME_TABLE,
        checksum: [0; 4],
        data: name_table(family)?,
    });
    tables.sort_by_key(|table| table.tag);
    file_of(signature, &tables)
}

fn tables_in(file: &[u8], start: usize) -> Option<Vec<Table>> {
    let count = short_number_at(file, start + SIGNATURE_LENGTH)?;
    (0..count)
        .map(|index| {
            let record = start + HEADER_LENGTH + index * TABLE_RECORD_LENGTH;
            let data = range_of(number_at(file, record + 8)?, number_at(file, record + 12)?)?;
            Some(Table {
                tag: file.get(record..record + 4)?.try_into().ok()?,
                checksum: file.get(record + 4..record + 8)?.try_into().ok()?,
                data: file.get(data)?.to_vec(),
            })
        })
        .collect()
}

fn range_of(start: usize, length: usize) -> Option<Range<usize>> {
    Some(start..start.checked_add(length)?)
}

fn can_be_shown(tables: &[Table]) -> Option<bool> {
    let data_of = |tag: [u8; 4]| {
        let table = tables.iter().find(|table| table.tag == tag)?;
        Some(table.data.as_slice())
    };
    let head = data_of(HEAD_TABLE)?;
    let units_per_em = short_number_at(head, UNITS_PER_EM_POSITION)?;
    let glyph_count = short_number_at(data_of(GLYPH_COUNT_TABLE)?, GLYPH_COUNT_POSITION)?;
    let metric_count = short_number_at(data_of(HORIZONTAL_HEADER_TABLE)?, METRIC_COUNT_POSITION)?;
    let bearing_count = glyph_count.checked_sub(metric_count)?;
    let metrics_length = metric_count * METRIC_LENGTH + bearing_count * SIDE_BEARING_LENGTH;
    Some(
        head.len() >= HEAD_LENGTH
            && ALLOWED_UNITS_PER_EM.contains(&units_per_em)
            && metric_count > 0
            && data_of(HORIZONTAL_METRICS_TABLE)?.len() >= metrics_length
            && last_grouped_glyph(data_of(CHARACTER_TABLE)?)? < glyph_count,
    )
}

fn last_grouped_glyph(characters: &[u8]) -> Option<usize> {
    let mut last_glyph = 0;
    for index in 0..short_number_at(characters, 2)? {
        let record = CHARACTER_TABLE_HEADER_LENGTH + index * ENCODING_RECORD_LENGTH;
        let encoding = characters.get(number_at(characters, record + 4)?..)?;
        let format = short_number_at(encoding, 0)?;
        if !GROUPED_FORMATS.contains(&format) {
            continue;
        }
        let group_count = number_at(encoding, GROUPS_START - 4)?;
        let (groups, _) = encoding.get(GROUPS_START..)?.as_chunks::<GROUP_LENGTH>();
        if groups.len() < group_count {
            return None;
        }
        for group in groups.iter().take(group_count) {
            let first_glyph = number_at(group, 8)?;
            let span = match format == GROUPED_FORMATS[0] {
                true => number_at(group, 4)?.checked_sub(number_at(group, 0)?)?,
                false => 0,
            };
            last_glyph = last_glyph.max(first_glyph.checked_add(span)?);
        }
    }
    Some(last_glyph)
}

fn short_number_at(file: &[u8], position: usize) -> Option<usize> {
    let bytes = file.get(range_of(position, 2)?)?;
    Some(usize::from(u16::from_be_bytes(bytes.try_into().ok()?)))
}

fn number_at(file: &[u8], position: usize) -> Option<usize> {
    let bytes = file.get(range_of(position, 4)?)?;
    usize::try_from(u32::from_be_bytes(bytes.try_into().ok()?)).ok()
}

fn name_table(family: &str) -> Option<Vec<u8>> {
    let names = [
        (FAMILY_NAME, family),
        (
            POSTSCRIPT_NAME,
            POSTSCRIPT_NAME_THAT_GPUI_LOADS_WITHOUT_LETTER_M,
        ),
    ];
    let count = names.len() as u16;
    let mut letters: Vec<u8> = Vec::new();
    let mut table: Vec<u8> = [
        0,
        count,
        NAME_TABLE_HEADER_LENGTH + count * NAME_RECORD_LENGTH,
    ]
    .into_iter()
    .flat_map(u16::to_be_bytes)
    .collect();
    for (kind, name) in names {
        let encoded: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let record = [
            WINDOWS_PLATFORM,
            UNICODE_ENCODING,
            ENGLISH,
            kind,
            u16::try_from(encoded.len()).ok()?,
            u16::try_from(letters.len()).ok()?,
        ];
        table.extend(record.into_iter().flat_map(u16::to_be_bytes));
        letters.extend(encoded);
    }
    table.extend(letters);
    Some(table)
}

fn file_of(signature: &[u8], tables: &[Table]) -> Option<Vec<u8>> {
    let count = u16::try_from(tables.len()).ok()?;
    let largest_power = count.checked_ilog2()?;
    let search_range = (TABLE_RECORD_LENGTH as u16).checked_mul(1 << largest_power)?;
    let range_shift = (TABLE_RECORD_LENGTH as u16)
        .checked_mul(count)?
        .checked_sub(search_range)?;
    let mut file = signature.to_vec();
    file.extend(
        [count, search_range, largest_power as u16, range_shift]
            .into_iter()
            .flat_map(u16::to_be_bytes),
    );
    let mut data_start = HEADER_LENGTH + tables.len() * TABLE_RECORD_LENGTH;
    for table in tables {
        file.extend(table.tag);
        file.extend(table.checksum);
        file.extend(u32::try_from(data_start).ok()?.to_be_bytes());
        file.extend(u32::try_from(table.data.len()).ok()?.to_be_bytes());
        data_start += table.data.len().next_multiple_of(TABLE_ALIGNMENT);
    }
    for table in tables {
        file.extend(&table.data);
        file.resize(file.len().next_multiple_of(TABLE_ALIGNMENT), 0);
    }
    Some(file)
}

#[cfg(test)]
mod tests;
