#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) text: String,
    pub(crate) characters_before: usize,
}

const LINE_BREAK: char = '\n';
const SPACE: char = ' ';

pub(crate) fn wrapped_lines(code: &str, characters_per_line: usize) -> Vec<Line> {
    let characters_per_line = characters_per_line.max(1);
    let mut lines = Vec::new();
    let mut characters_before = 0;
    for book_line in code.split(LINE_BREAK) {
        let characters: Vec<char> = book_line.chars().collect();
        let mut rest = characters.as_slice();
        while rest.len() > characters_per_line {
            let length = rest[..=characters_per_line]
                .iter()
                .rposition(|character| *character == SPACE)
                .filter(|space| rest[..*space].iter().any(|before| *before != SPACE))
                .map_or(characters_per_line, |space| space + 1);
            let text: String = rest[..length].iter().collect();
            lines.push(Line {
                text: text.trim_end_matches(SPACE).to_string(),
                characters_before,
            });
            characters_before += length;
            rest = &rest[length..];
        }
        lines.push(Line {
            text: rest.iter().collect(),
            characters_before,
        });
        characters_before += rest.len() + LINE_BREAK.len_utf8();
    }
    lines
}

#[cfg(test)]
mod tests;
