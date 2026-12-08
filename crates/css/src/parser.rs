use crate::TextAlign;
use crate::selector::Selector;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Declaration {
    Italic(bool),
    Bold(bool),
    TextAlign(TextAlign),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rule {
    pub(crate) selectors: Vec<Selector>,
    pub(crate) declarations: Vec<Declaration>,
}

const BOLD_WEIGHT_THRESHOLD: f32 = 600.0;

pub(crate) fn parse_rules(css_text: &str) -> Vec<Rule> {
    let text = without_comments(css_text);
    let mut rules = Vec::new();
    let mut rest = text.as_str();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return rules;
        }
        if rest.starts_with('@') {
            rest = after_at_rule(rest);
            continue;
        }
        let Some(block_start) = rest.find('{') else {
            return rules;
        };
        let prelude = &rest[..block_start];
        let after_brace = &rest[block_start + 1..];
        let block_end = after_brace.find('}').unwrap_or(after_brace.len());
        let block = &after_brace[..block_end];
        rest = after_brace.get(block_end + 1..).unwrap_or("");

        let selectors: Vec<Selector> = prelude.split(',').filter_map(Selector::parse).collect();
        let declarations: Vec<Declaration> =
            block.split(';').filter_map(parse_declaration).collect();
        if !selectors.is_empty() && !declarations.is_empty() {
            rules.push(Rule {
                selectors,
                declarations,
            });
        }
    }
}

fn without_comments(css_text: &str) -> String {
    let mut text = String::with_capacity(css_text.len());
    let mut rest = css_text;
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        text.push(' ');
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    text.push_str(rest);
    text
}

fn after_at_rule(text: &str) -> &str {
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            ';' if depth == 0 => return &text[index + 1..],
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &text[index + 1..];
                }
            }
            _ => {}
        }
    }
    ""
}

fn parse_declaration(text: &str) -> Option<Declaration> {
    let (property, value) = text.split_once(':')?;
    let value = value.trim().to_ascii_lowercase();
    let value = value.trim_end_matches("!important").trim_end();
    match property.trim().to_ascii_lowercase().as_str() {
        "font-style" => match value {
            "italic" | "oblique" => Some(Declaration::Italic(true)),
            "normal" => Some(Declaration::Italic(false)),
            _ => None,
        },
        "font-weight" => match value {
            "bold" | "bolder" => Some(Declaration::Bold(true)),
            "normal" | "lighter" => Some(Declaration::Bold(false)),
            number => number
                .parse::<f32>()
                .ok()
                .map(|weight| Declaration::Bold(weight >= BOLD_WEIGHT_THRESHOLD)),
        },
        "text-align" => match value {
            "left" | "justify" | "start" => Some(Declaration::TextAlign(TextAlign::Start)),
            "center" => Some(Declaration::TextAlign(TextAlign::Centre)),
            "right" | "end" => Some(Declaration::TextAlign(TextAlign::End)),
            _ => None,
        },
        _ => None,
    }
}
