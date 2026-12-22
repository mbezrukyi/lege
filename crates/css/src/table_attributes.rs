use crate::Element;
use crate::cascade::Referrer;
use crate::properties::{Declaration, declarations_of, not_negative_integer_of_attribute};

const BORDER_WIDTH_OF_UNREADABLE_ATTRIBUTE: u32 = 1;
const FRAME_STYLES: [(&str, &str); 9] = [
    ("void", "hidden"),
    ("above", "outset hidden hidden hidden"),
    ("below", "hidden hidden outset hidden"),
    ("hsides", "outset hidden outset hidden"),
    ("lhs", "hidden hidden hidden outset"),
    ("rhs", "hidden outset hidden hidden"),
    ("vsides", "hidden outset"),
    ("box", "outset"),
    ("border", "outset"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rules {
    None,
    Groups,
    Rows,
    Columns,
    All,
}

impl Rules {
    fn of(table: &impl Element) -> Option<Rules> {
        match table.attribute("rules")?.to_ascii_lowercase().as_str() {
            "none" => Some(Rules::None),
            "groups" => Some(Rules::Groups),
            "rows" => Some(Rules::Rows),
            "cols" => Some(Rules::Columns),
            "all" => Some(Rules::All),
            _ => None,
        }
    }

    fn cell_styles(self) -> &'static str {
        match self {
            Rules::None | Rules::Groups | Rules::Rows => "none",
            Rules::Columns => "none solid",
            Rules::All => "solid",
        }
    }
}

pub(crate) fn declarations_on(element: &impl Element) -> Vec<Declaration> {
    let css_text = if element.name() == "table" {
        css_text_on_table(element)
    } else {
        table_around(element).map_or(String::new(), |table| match element.name() {
            "td" | "th" => css_text_on_cell(&table),
            "tr" if Rules::of(&table) == Some(Rules::Rows) => "border-block: 1px solid".to_string(),
            "thead" | "tbody" | "tfoot" if Rules::of(&table) == Some(Rules::Groups) => {
                "border-block: 1px solid".to_string()
            }
            "colgroup" if Rules::of(&table) == Some(Rules::Groups) => {
                "border-inline: 1px solid".to_string()
            }
            _ => String::new(),
        })
    };
    declarations_of(&css_text, &Referrer::Document)
}

fn css_text_on_table(table: &impl Element) -> String {
    let mut css_text = String::new();
    if let Some(spacing) = pixels_of_attribute(table, "cellspacing") {
        css_text += &format!("border-spacing: {spacing}px;");
    }
    if let Some(width) = border_width_of(table) {
        css_text += &format!("border-width: {width}px;");
    }
    if Rules::of(table).is_some() {
        css_text += "border-style: hidden; border-collapse: collapse;";
    }
    if has_border(table) {
        css_text += "border-style: outset;";
    }
    let frame = table.attribute("frame").unwrap_or_default();
    if let Some((_, styles)) = FRAME_STYLES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(frame))
    {
        css_text += &format!("border-style: {styles};");
    }
    css_text
}

fn css_text_on_cell(table: &impl Element) -> String {
    let mut css_text = String::new();
    if let Some(padding) = pixels_of_attribute(table, "cellpadding") {
        css_text += &format!("padding: {padding}px;");
    }
    if has_border(table) {
        css_text += "border: 1px inset;";
    }
    if let Some(rules) = Rules::of(table) {
        css_text += &format!("border-width: 1px; border-style: {};", rules.cell_styles());
    }
    css_text
}

fn table_around<E: Element>(element: &E) -> Option<E> {
    let parent = element.parent()?;
    match (element.name(), parent.name()) {
        ("tr" | "thead" | "tbody" | "tfoot" | "colgroup", "table") => Some(parent),
        ("td" | "th", "tr") | ("tr", "thead" | "tbody" | "tfoot") => table_around(&parent),
        _ => None,
    }
}

fn pixels_of_attribute(table: &impl Element, name: &str) -> Option<u32> {
    not_negative_integer_of_attribute(table.attribute(name)?)
}

fn border_width_of(table: &impl Element) -> Option<u32> {
    let written = table.attribute("border")?;
    Some(not_negative_integer_of_attribute(written).unwrap_or(BORDER_WIDTH_OF_UNREADABLE_ATTRIBUTE))
}

fn has_border(table: &impl Element) -> bool {
    border_width_of(table).is_some_and(|width| width > 0)
}
