use std::sync::LazyLock;

use crate::Element;
use crate::conditions::Screen;
use crate::properties::{
    BOLD_WEIGHT, Declaration, NORMAL_WEIGHT, PROPERTY_COUNT, Property, Specified, declarations_of,
};
use crate::selector::Specificity;
use crate::stylesheet::{Imports, NoImports, Rule, Stylesheet, read_stylesheet};

const DEFAULT_STYLES_OF_HTML: &str = "
    i, cite, em, var, address, dfn { font-style: italic }
    b, strong, h1, h2, h3, h4, h5, h6, th { font-weight: bold }
    center, caption, th { text-align: center }
    rt { text-align: start }
    input, textarea, select, button { font-style: normal; font-weight: normal; text-align: start }
    button { text-align: center }
    head, link, meta, script, style, title, area, base, basefont, datalist, noembed, noframes,
    param, rp, template, [hidden], input[type=hidden], audio:not([controls]), dialog:not([open])
    { display: none }
";
const ELEMENTS_THAT_THE_ALIGN_ATTRIBUTE_ALIGNS: [&str; 14] = [
    "p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "td", "th", "tr", "thead", "tbody", "tfoot",
];
const LEAST_BOLD_WEIGHT: u16 = 600;
const LIGHTEST_NAMED_WEIGHT: u16 = 100;
const HEAVIEST_NAMED_WEIGHT: u16 = 900;
const SCREEN_OF_THE_DEFAULT_STYLES: Screen = Screen {
    width_in_pixels: 0.0,
    text_size_in_pixels: 0.0,
};

static DEFAULT_RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let mut rules = Vec::new();
    read_stylesheet(
        &Stylesheet {
            css_text: DEFAULT_STYLES_OF_HTML.to_string(),
            ..Stylesheet::default()
        },
        SCREEN_OF_THE_DEFAULT_STYLES,
        &NoImports,
        &mut rules,
    );
    rules
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Centre,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub is_italic: bool,
    pub text_align: TextAlign,
    pub is_displayed: bool,
    pub is_visible: bool,
    pub starts_new_page: bool,
    pub ends_its_page: bool,
    pub has_height: bool,
    weight: u16,
}

#[derive(Debug, Clone)]
pub struct Styles {
    screen: Screen,
    book_rules: Vec<Rule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Default,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    OfSelector(Specificity),
    OfStyleAttribute,
}

type Precedence = (bool, Origin, Strength, usize);

#[derive(Default)]
struct Winners {
    by_property: [Option<(Precedence, Specified)>; PROPERTY_COUNT],
}

impl Default for Style {
    fn default() -> Self {
        Style {
            is_italic: false,
            text_align: TextAlign::Start,
            is_displayed: true,
            is_visible: true,
            starts_new_page: false,
            ends_its_page: false,
            has_height: false,
            weight: NORMAL_WEIGHT,
        }
    }
}

impl Style {
    pub fn is_bold(&self) -> bool {
        self.weight >= LEAST_BOLD_WEIGHT
    }
}

impl Winners {
    fn offer(&mut self, precedence: Precedence, declaration: &Declaration) {
        let winner = &mut self.by_property[declaration.property.index()];
        let precedence = (
            declaration.is_important,
            precedence.1,
            precedence.2,
            precedence.3,
        );
        if winner.is_none_or(|(current, _)| precedence >= current) {
            *winner = Some((precedence, declaration.specified));
        }
    }

    fn of(&self, property: Property) -> Option<Specified> {
        self.by_property[property.index()].map(|(_, specified)| specified)
    }
}

impl Styles {
    pub fn for_screen(screen: Screen) -> Styles {
        Styles {
            screen,
            book_rules: Vec::new(),
        }
    }

    pub fn add_stylesheet(&mut self, stylesheet: &Stylesheet, imports: &dyn Imports) {
        read_stylesheet(stylesheet, self.screen, imports, &mut self.book_rules);
    }

    pub fn style_of<E: Element>(&self, element: &E, style_of_parent: &Style) -> Style {
        let winners = self.winners_on(element);
        let parent = style_of_parent;
        Style {
            is_italic: match winners.of(Property::FontStyle) {
                Some(Specified::Italic(is_italic)) => is_italic,
                Some(Specified::Initial) => false,
                _ => parent.is_italic,
            },
            weight: match winners.of(Property::FontWeight) {
                Some(Specified::Weight(weight)) => weight,
                Some(Specified::Bolder) => bolder_than(parent.weight),
                Some(Specified::Lighter) => lighter_than(parent.weight),
                Some(Specified::Initial) => NORMAL_WEIGHT,
                _ => parent.weight,
            },
            text_align: match winners.of(Property::TextAlign) {
                Some(Specified::TextAlign(text_align)) => text_align,
                Some(Specified::Initial) => TextAlign::Start,
                _ => parent.text_align,
            },
            is_displayed: parent.is_displayed
                && !matches!(
                    winners.of(Property::Display),
                    Some(Specified::Displayed(false))
                ),
            is_visible: match winners.of(Property::Visibility) {
                Some(Specified::Visible(is_visible)) => is_visible,
                Some(Specified::Initial) => true,
                _ => parent.is_visible,
            },
            starts_new_page: match winners.of(Property::BreakBefore) {
                Some(Specified::BreaksPage(breaks_page)) => breaks_page,
                Some(Specified::Inherit) => parent.starts_new_page,
                _ => false,
            },
            ends_its_page: match winners.of(Property::BreakAfter) {
                Some(Specified::BreaksPage(breaks_page)) => breaks_page,
                Some(Specified::Inherit) => parent.ends_its_page,
                _ => false,
            },
            has_height: match winners.of(Property::Height) {
                Some(Specified::HasHeight(has_height)) => has_height,
                Some(Specified::Inherit) => parent.has_height,
                _ => false,
            },
        }
    }

    fn winners_on<E: Element>(&self, element: &E) -> Winners {
        let mut winners = Winners::default();
        for (origin, rules) in [
            (Origin::Default, DEFAULT_RULES.as_slice()),
            (Origin::Book, self.book_rules.as_slice()),
        ] {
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
                let precedence = (
                    false,
                    origin,
                    Strength::OfSelector(specificity),
                    position + 1,
                );
                for declaration in &rule.declarations {
                    winners.offer(precedence, declaration);
                }
            }
        }
        if let Some(declaration) = declaration_of_the_align_attribute(element) {
            let weakest_of_the_book = (
                false,
                Origin::Book,
                Strength::OfSelector(Specificity::ZERO),
                0,
            );
            winners.offer(weakest_of_the_book, &declaration);
        }
        if let Some(style_attribute) = element.attribute("style") {
            for (position, declaration) in declarations_of(style_attribute).iter().enumerate() {
                let precedence = (false, Origin::Book, Strength::OfStyleAttribute, position);
                winners.offer(precedence, declaration);
            }
        }
        winners
    }
}

fn declaration_of_the_align_attribute(element: &impl Element) -> Option<Declaration> {
    if !ELEMENTS_THAT_THE_ALIGN_ATTRIBUTE_ALIGNS.contains(&element.name()) {
        return None;
    }
    let text_align = match element.attribute("align")?.to_ascii_lowercase().as_str() {
        "center" | "middle" => TextAlign::Centre,
        "right" => TextAlign::End,
        "left" | "justify" => TextAlign::Start,
        _ => return None,
    };
    Some(Declaration {
        property: Property::TextAlign,
        specified: Specified::TextAlign(text_align),
        is_important: false,
    })
}

fn bolder_than(weight_of_parent: u16) -> u16 {
    match weight_of_parent {
        0..350 => NORMAL_WEIGHT,
        350..550 => BOLD_WEIGHT,
        _ => HEAVIEST_NAMED_WEIGHT,
    }
}

fn lighter_than(weight_of_parent: u16) -> u16 {
    match weight_of_parent {
        0..LIGHTEST_NAMED_WEIGHT => weight_of_parent,
        LIGHTEST_NAMED_WEIGHT..550 => LIGHTEST_NAMED_WEIGHT,
        550..750 => NORMAL_WEIGHT,
        _ => BOLD_WEIGHT,
    }
}

#[cfg(test)]
mod tests;
