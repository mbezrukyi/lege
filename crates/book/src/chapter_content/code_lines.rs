use content::{Block, Inline, Inside, Span, Typeface};

pub(super) fn set_code_apart_from_paragraphs(blocks: &mut [Block], code_typefaces: &[Typeface]) {
    for Block { style, inside } in blocks {
        match inside {
            Inside::Blocks(blocks) => set_code_apart_from_paragraphs(blocks, code_typefaces),
            Inside::ListItem(item) => {
                set_code_apart_from_paragraphs(&mut item.blocks, code_typefaces);
            }
            Inside::Lines(inlines) => {
                style.is_paragraph &= !is_code_alone(inlines, code_typefaces);
            }
            Inside::Table(_) | Inside::Picture(_) => {}
        }
    }
}

fn is_code_alone(inlines: &[Inline], code_typefaces: &[Typeface]) -> bool {
    let mut spans = inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::Text(span) => Some(span),
            _ => None,
        })
        .filter(|span| !span.text.trim().is_empty())
        .peekable();
    let is_code = |span: &Span| code_typefaces.contains(&span.font.typeface);
    spans.peek().is_some() && spans.all(is_code)
}
