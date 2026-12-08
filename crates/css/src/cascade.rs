use crate::Element;
use crate::parser::{Declaration, Rule, parse_rules};
use crate::selector::Specificity;

const DEFAULT_STYLES_OF_HTML: &str = "
    i, em, cite, dfn, var, address { font-style: italic }
    b, strong, h1, h2, h3, h4, h5, h6, th { font-weight: bold }
    center, th { text-align: center }
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub is_italic: bool,
    pub is_bold: bool,
    pub text_align: TextAlign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Centre,
    End,
}

#[derive(Debug, Clone)]
pub struct Styles {
    default_rules: Vec<Rule>,
    book_rules: Vec<Rule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Default,
    Book,
}

type Precedence = (Origin, Specificity, usize);

#[derive(Default)]
struct Declared {
    italic: Option<(Precedence, bool)>,
    bold: Option<(Precedence, bool)>,
    text_align: Option<(Precedence, TextAlign)>,
}

impl Default for Styles {
    fn default() -> Self {
        Styles {
            default_rules: parse_rules(DEFAULT_STYLES_OF_HTML),
            book_rules: Vec::new(),
        }
    }
}

impl Styles {
    pub fn add_stylesheet(&mut self, css_text: &str) {
        self.book_rules.extend(parse_rules(css_text));
    }

    pub fn style_of<E: Element>(&self, element: &E) -> Style {
        let inherited = element
            .parent()
            .map(|parent| self.style_of(&parent))
            .unwrap_or_default();
        let declared = self.declared_on(element);
        Style {
            is_italic: declared
                .italic
                .map_or(inherited.is_italic, |(_, is_italic)| is_italic),
            is_bold: declared
                .bold
                .map_or(inherited.is_bold, |(_, is_bold)| is_bold),
            text_align: declared
                .text_align
                .map_or(inherited.text_align, |(_, text_align)| text_align),
        }
    }

    fn declared_on(&self, element: &impl Element) -> Declared {
        let mut declared = Declared::default();
        let origins = [
            (Origin::Default, &self.default_rules),
            (Origin::Book, &self.book_rules),
        ];
        for (origin, rules) in origins {
            for (position, rule) in rules.iter().enumerate() {
                let Some(specificity) = rule
                    .selectors
                    .iter()
                    .filter(|selector| selector.matches(element))
                    .map(|selector| selector.specificity())
                    .max()
                else {
                    continue;
                };
                let precedence = (origin, specificity, position);
                for declaration in &rule.declarations {
                    match *declaration {
                        Declaration::Italic(is_italic) => {
                            replace_if_stronger(&mut declared.italic, precedence, is_italic);
                        }
                        Declaration::Bold(is_bold) => {
                            replace_if_stronger(&mut declared.bold, precedence, is_bold);
                        }
                        Declaration::TextAlign(text_align) => {
                            replace_if_stronger(&mut declared.text_align, precedence, text_align);
                        }
                    }
                }
            }
        }
        declared
    }
}

fn replace_if_stronger<Value: Copy>(
    slot: &mut Option<(Precedence, Value)>,
    precedence: Precedence,
    value: Value,
) {
    if slot.is_none_or(|(current, _)| precedence >= current) {
        *slot = Some((precedence, value));
    }
}

#[cfg(test)]
mod tests;
