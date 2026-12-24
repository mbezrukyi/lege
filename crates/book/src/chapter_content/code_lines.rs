use content::{Block, CharacterCount, Inline, Inside, Span, Typeface};

#[derive(Default)]
pub(super) struct LettersByTypeface(Vec<(Typeface, CharacterCount)>);

impl LettersByTypeface {
    pub(super) fn add(&mut self, typeface: Typeface, text: &str) {
        let letters = CharacterCount(
            text.chars()
                .filter(|letter| !letter.is_whitespace())
                .count(),
        );
        match self.0.iter_mut().find(|(known, _)| *known == typeface) {
            Some((_, known_letters)) => *known_letters += letters,
            None => self.0.push((typeface, letters)),
        }
    }

    pub(super) fn usual_typeface(&self) -> Option<Typeface> {
        let (typeface, letters) = self.0.iter().max_by_key(|(_, letters)| *letters)?;
        (*letters > CharacterCount(0)).then_some(*typeface)
    }

    fn holds(&self, typeface: Typeface) -> bool {
        self.0.iter().any(|(known, _)| *known == typeface)
    }
}

pub(super) fn set_code_apart_from_paragraphs(blocks: &mut [Block], code: &LettersByTypeface) {
    for Block { style, inside } in blocks {
        match inside {
            Inside::Blocks(blocks) => set_code_apart_from_paragraphs(blocks, code),
            Inside::ListItem(item) => {
                set_code_apart_from_paragraphs(&mut item.blocks, code);
            }
            Inside::Lines(inlines) => {
                style.is_paragraph &= !is_code_alone(inlines, code);
            }
            Inside::Table(_) | Inside::Picture(_) => {}
        }
    }
}

fn is_code_alone(inlines: &[Inline], code: &LettersByTypeface) -> bool {
    let mut spans = inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::Text(span) => Some(span),
            _ => None,
        })
        .filter(|span| !span.text.trim().is_empty())
        .peekable();
    let is_code = |span: &Span| code.holds(span.font.typeface);
    spans.peek().is_some() && spans.all(is_code)
}
