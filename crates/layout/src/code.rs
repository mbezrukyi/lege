#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodeLine {
    pub(crate) text: String,
    pub(crate) characters_before: usize,
}

const LINE_BREAK: char = '\n';
const SPACE: char = ' ';

pub(crate) fn wrapped_lines(code: &str, characters_on_a_line: usize) -> Vec<CodeLine> {
    let characters_on_a_line = characters_on_a_line.max(1);
    let mut lines = Vec::new();
    let mut characters_before = 0;
    for line_of_the_book in code.split(LINE_BREAK) {
        let characters: Vec<char> = line_of_the_book.chars().collect();
        let mut rest = characters.as_slice();
        while rest.len() > characters_on_a_line {
            let length = rest[..=characters_on_a_line]
                .iter()
                .rposition(|character| *character == SPACE)
                .filter(|space| rest[..*space].iter().any(|before| *before != SPACE))
                .map_or(characters_on_a_line, |space| space + 1);
            let text: String = rest[..length].iter().collect();
            lines.push(CodeLine {
                text: text.trim_end_matches(SPACE).to_string(),
                characters_before,
            });
            characters_before += length;
            rest = &rest[length..];
        }
        lines.push(CodeLine {
            text: rest.iter().collect(),
            characters_before,
        });
        characters_before += rest.len() + LINE_BREAK.len_utf8();
    }
    lines
}

#[cfg(test)]
mod tests;
