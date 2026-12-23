use std::sync::Arc;

use crate::backgrounds::{self, BoxArea, PaintedPosition, PaintedSize, Repeats};
use crate::cascade::{
    BorderStyle, Clear, ContentItem, CounterChange, Direction, Display, Float, ListStylePosition,
    PageBreak, QuotePair, Referrer, TextAlign, UnicodeBidi, Url, VerticalAlign, WhiteSpace,
};
use crate::colour::Colour;
use crate::counter_style::CounterStyle;
use crate::fonts::FontFamilies;
use crate::scanner::{COMMENT_END, COMMENT_START, Scanner};

pub(crate) const NORMAL_WEIGHT: u16 = 400;
pub(crate) const BOLD_WEIGHT: u16 = 700;
const LIGHTEST_WEIGHT: f32 = 1.0;
const HEAVIEST_WEIGHT: f32 = 1000.0;
const IMPORTANT_SIGN: char = '!';
const IMPORTANT_WORD: &str = "important";
const PERCENT_UNIT: &str = "%";
const DECIMAL_POINT: char = '.';
const HTML_WHITE_SPACE: [char; 5] = [' ', '\t', '\n', '\u{c}', '\r'];
const PIXELS_PER_INCH: f32 = 96.0;
const POINTS_PER_INCH: f32 = 72.0;
const PICAS_PER_INCH: f32 = 6.0;
const CENTIMETRES_PER_INCH: f32 = 2.54;
const MILLIMETRES_PER_INCH: f32 = 25.4;
const QUARTER_MILLIMETRES_PER_INCH: f32 = 101.6;
const EMS_PER_LETTER: f32 = 0.5;
const THIN_BORDER: f32 = 1.0;
const MEDIUM_BORDER: f32 = 3.0;
const THICK_BORDER: f32 = 5.0;
const LINE_HEIGHT_SIGN: char = '/';
const URL_START: &str = "url(";
const URL_END: char = ')';
const QUOTES: [char; 2] = ['"', '\''];
pub(crate) const NONE: &str = "none";
const NORMAL: &str = "normal";
const CSS_WIDE_KEYWORDS: [&str; 5] = ["inherit", "initial", "unset", "revert", "default"];
const FUNCTION_END: char = ')';
const ARGUMENT_SEPARATOR: char = ',';
const RESET_VALUE: i64 = 0;
const INCREMENT_VALUE: i64 = 1;

pub(crate) const PROPERTY_COUNT: usize = Property::Clear as usize + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
    FontStyle,
    FontWeight,
    TextAlign,
    Display,
    Visibility,
    BreakBefore,
    BreakAfter,
    BreakInside,
    Orphans,
    Widows,
    Height,
    FontSize,
    LineHeight,
    FontFamily,
    WhiteSpace,
    TextIndent,
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    PaddingLeft,
    BorderTopWidth,
    BorderRightWidth,
    BorderBottomWidth,
    BorderLeftWidth,
    BorderTopStyle,
    BorderRightStyle,
    BorderBottomStyle,
    BorderLeftStyle,
    BorderSpacing,
    BorderCollapse,
    BackgroundColour,
    BackgroundImage,
    BackgroundPosition,
    BackgroundSize,
    BackgroundRepeat,
    BackgroundOrigin,
    BackgroundClip,
    Width,
    MinWidth,
    MaxWidth,
    MinHeight,
    MaxHeight,
    VerticalAlign,
    ListStyleType,
    ListStylePosition,
    ListStyleImage,
    Content,
    CounterReset,
    CounterIncrement,
    Quotes,
    MarginInlineStart,
    MarginInlineEnd,
    PaddingInlineStart,
    PaddingInlineEnd,
    BorderInlineStartWidth,
    BorderInlineEndWidth,
    BorderInlineStartStyle,
    BorderInlineEndStyle,
    Direction,
    UnicodeBidi,
    Float,
    Clear,
}

const PROPERTIES_ALL_SETS: [Property; 56] = [
    Property::FontStyle,
    Property::FontWeight,
    Property::TextAlign,
    Property::Display,
    Property::Visibility,
    Property::BreakBefore,
    Property::BreakAfter,
    Property::BreakInside,
    Property::Orphans,
    Property::Widows,
    Property::Height,
    Property::FontSize,
    Property::LineHeight,
    Property::FontFamily,
    Property::WhiteSpace,
    Property::TextIndent,
    Property::MarginTop,
    Property::MarginRight,
    Property::MarginBottom,
    Property::MarginLeft,
    Property::PaddingTop,
    Property::PaddingRight,
    Property::PaddingBottom,
    Property::PaddingLeft,
    Property::BorderTopWidth,
    Property::BorderRightWidth,
    Property::BorderBottomWidth,
    Property::BorderLeftWidth,
    Property::BorderTopStyle,
    Property::BorderRightStyle,
    Property::BorderBottomStyle,
    Property::BorderLeftStyle,
    Property::BorderSpacing,
    Property::BorderCollapse,
    Property::BackgroundColour,
    Property::BackgroundImage,
    Property::BackgroundPosition,
    Property::BackgroundSize,
    Property::BackgroundRepeat,
    Property::BackgroundOrigin,
    Property::BackgroundClip,
    Property::Width,
    Property::MinWidth,
    Property::MaxWidth,
    Property::MinHeight,
    Property::MaxHeight,
    Property::VerticalAlign,
    Property::ListStyleType,
    Property::ListStylePosition,
    Property::ListStyleImage,
    Property::Content,
    Property::CounterReset,
    Property::CounterIncrement,
    Property::Quotes,
    Property::Float,
    Property::Clear,
];

pub(crate) const FIRST_LETTER_PROPERTIES: [Property; 38] = [
    Property::FontStyle,
    Property::FontWeight,
    Property::FontSize,
    Property::FontFamily,
    Property::LineHeight,
    Property::VerticalAlign,
    Property::Float,
    Property::BackgroundColour,
    Property::BackgroundImage,
    Property::BackgroundPosition,
    Property::BackgroundSize,
    Property::BackgroundRepeat,
    Property::BackgroundOrigin,
    Property::BackgroundClip,
    Property::MarginTop,
    Property::MarginRight,
    Property::MarginBottom,
    Property::MarginLeft,
    Property::MarginInlineStart,
    Property::MarginInlineEnd,
    Property::PaddingTop,
    Property::PaddingRight,
    Property::PaddingBottom,
    Property::PaddingLeft,
    Property::PaddingInlineStart,
    Property::PaddingInlineEnd,
    Property::BorderTopWidth,
    Property::BorderRightWidth,
    Property::BorderBottomWidth,
    Property::BorderLeftWidth,
    Property::BorderInlineStartWidth,
    Property::BorderInlineEndWidth,
    Property::BorderTopStyle,
    Property::BorderRightStyle,
    Property::BorderBottomStyle,
    Property::BorderLeftStyle,
    Property::BorderInlineStartStyle,
    Property::BorderInlineEndStyle,
];

pub(crate) const MARGINS: Sides = Sides {
    top: Property::MarginTop,
    right: Property::MarginRight,
    bottom: Property::MarginBottom,
    left: Property::MarginLeft,
    inline_start: Property::MarginInlineStart,
    inline_end: Property::MarginInlineEnd,
};
pub(crate) const PADDINGS: Sides = Sides {
    top: Property::PaddingTop,
    right: Property::PaddingRight,
    bottom: Property::PaddingBottom,
    left: Property::PaddingLeft,
    inline_start: Property::PaddingInlineStart,
    inline_end: Property::PaddingInlineEnd,
};
pub(crate) const BORDER_WIDTHS: Sides = Sides {
    top: Property::BorderTopWidth,
    right: Property::BorderRightWidth,
    bottom: Property::BorderBottomWidth,
    left: Property::BorderLeftWidth,
    inline_start: Property::BorderInlineStartWidth,
    inline_end: Property::BorderInlineEndWidth,
};
pub(crate) const BORDER_STYLES: Sides = Sides {
    top: Property::BorderTopStyle,
    right: Property::BorderRightStyle,
    bottom: Property::BorderBottomStyle,
    left: Property::BorderLeftStyle,
    inline_start: Property::BorderInlineStartStyle,
    inline_end: Property::BorderInlineEndStyle,
};

const SET_BY_BACKGROUND: [Property; 7] = [
    Property::BackgroundColour,
    Property::BackgroundImage,
    Property::BackgroundPosition,
    Property::BackgroundSize,
    Property::BackgroundRepeat,
    Property::BackgroundOrigin,
    Property::BackgroundClip,
];

const NAMES_ON_SHORT_LIST: [&str; 98] = [
    "font-style",
    "font-weight",
    "font-size",
    "font-family",
    "line-height",
    "font",
    "direction",
    "unicode-bidi",
    "text-align",
    "text-indent",
    "white-space",
    "display",
    "float",
    "clear",
    "visibility",
    "page-break-before",
    "break-before",
    "page-break-after",
    "break-after",
    "page-break-inside",
    "break-inside",
    "orphans",
    "widows",
    "height",
    "width",
    "min-width",
    "max-width",
    "min-height",
    "max-height",
    "inline-size",
    "block-size",
    "min-inline-size",
    "max-inline-size",
    "min-block-size",
    "max-block-size",
    "vertical-align",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "margin-block",
    "margin-block-start",
    "margin-block-end",
    "margin-inline",
    "margin-inline-start",
    "margin-inline-end",
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-block",
    "padding-block-start",
    "padding-block-end",
    "padding-inline",
    "padding-inline-start",
    "padding-inline-end",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-width",
    "border-style",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    "border-top-style",
    "border-right-style",
    "border-bottom-style",
    "border-left-style",
    "border-block",
    "border-block-start",
    "border-block-end",
    "border-inline",
    "border-inline-start",
    "border-inline-end",
    "border-spacing",
    "border-collapse",
    "background",
    "background-color",
    "background-image",
    "background-position",
    "background-size",
    "background-repeat",
    "background-origin",
    "background-clip",
    "list-style",
    "list-style-type",
    "list-style-position",
    "list-style-image",
    "content",
    "counter-reset",
    "counter-increment",
    "quotes",
    "all",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Dimension {
    Pixels(f32),
    Ems(f32),
    Rems(f32),
    Percent(f32),
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FontSizeValue {
    Dimension(Dimension),
    TextSizes(f32),
    Larger,
    Smaller,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LineHeightValue {
    Normal,
    Factor(f32),
    Dimension(Dimension),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SideValue<T> {
    Physical(T),
    InlineStart,
    InlineEnd,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Specified {
    Inherit,
    Initial,
    Italic(bool),
    Weight(u16),
    Bolder,
    Lighter,
    Direction(Direction),
    UnicodeBidi(UnicodeBidi),
    TextAlign(TextAlign),
    MatchParent,
    Display(Option<Display>),
    Float(SideValue<Float>),
    Clear(SideValue<Clear>),
    Visible(bool),
    PageBreak(PageBreak),
    LineCount(usize),
    Dimension(Dimension),
    FontSize(FontSizeValue),
    LineHeight(LineHeightValue),
    FontFamilies(FontFamilies),
    WhiteSpace(WhiteSpace),
    BorderStyle(BorderStyle),
    BorderSpacing {
        horizontal: Dimension,
        vertical: Dimension,
    },
    BordersCollapse(bool),
    BackgroundColour(Colour),
    BackgroundImages(Vec<Option<Url>>),
    BackgroundPositions(Vec<PaintedPosition<Dimension>>),
    BackgroundSizes(Vec<PaintedSize<Dimension>>),
    BackgroundRepeats(Vec<Repeats>),
    BoxAreas(Vec<BoxArea>),
    NoLimit,
    VerticalAlign(VerticalAlign),
    ListStyleType(Option<CounterStyle>),
    ListStylePosition(ListStylePosition),
    ListStyleImage(Option<Url>),
    Content(Option<Vec<ContentItem>>),
    CounterChanges(Vec<CounterChange>),
    Quotes(Arc<[QuotePair]>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Declaration {
    pub(crate) property: Property,
    pub(crate) specified: Specified,
    pub(crate) is_important: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Sides {
    pub(crate) top: Property,
    pub(crate) right: Property,
    pub(crate) bottom: Property,
    pub(crate) left: Property,
    pub(crate) inline_start: Property,
    pub(crate) inline_end: Property,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signs {
    Any,
    NotNegative,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutoValue {
    Allowed,
    Refused,
}

const INLINE_BLOCK_DISPLAY_VALUES: [&str; 2] = ["inline-block", "inline flow-root"];
const INLINE_DISPLAY_VALUES: [&str; 10] = [
    "inline",
    "inline-table",
    "inline-flex",
    "inline-grid",
    "ruby",
    "ruby-text",
    "ruby-base",
    "math",
    "inline flow",
    "inline list-item",
];
const LIST_ITEM_DISPLAY_VALUES: [&str; 2] = ["list-item", "block list-item"];
const BLOCK_DISPLAY_VALUES: [&str; 15] = [
    "block",
    "table",
    "table-row-group",
    "table-row",
    "table-column-group",
    "table-column",
    "table-cell",
    "table-caption",
    "flex",
    "grid",
    "flow-root",
    "flow",
    "block ruby",
    "block flow",
    "block flow-root",
];
const TABLE_HEADER_GROUP_DISPLAY_VALUE: &str = "table-header-group";
const TABLE_FOOTER_GROUP_DISPLAY_VALUE: &str = "table-footer-group";
const CONTENTS_DISPLAY_VALUE: &str = "contents";
const FONT_SIZE_KEYWORDS: [(&str, f32); 8] = [
    ("xx-small", 3.0 / 5.0),
    ("x-small", 3.0 / 4.0),
    ("small", 8.0 / 9.0),
    ("medium", 1.0),
    ("large", 6.0 / 5.0),
    ("x-large", 3.0 / 2.0),
    ("xx-large", 2.0),
    ("xxx-large", 3.0),
];
const RELATIVE_FONT_SIZE_KEYWORDS: [&str; 2] = ["larger", "smaller"];
const SYSTEM_FONTS: [&str; 6] = [
    "caption",
    "icon",
    "menu",
    "message-box",
    "small-caption",
    "status-bar",
];
const BORDER_STYLE_KEYWORDS: [(&str, BorderStyle); 10] = [
    ("none", BorderStyle::None),
    ("hidden", BorderStyle::Hidden),
    ("dotted", BorderStyle::Dotted),
    ("dashed", BorderStyle::Dashed),
    ("solid", BorderStyle::Solid),
    ("double", BorderStyle::Double),
    ("groove", BorderStyle::Groove),
    ("ridge", BorderStyle::Ridge),
    ("inset", BorderStyle::Inset),
    ("outset", BorderStyle::Outset),
];
const BORDER_WIDTH_KEYWORDS: [(&str, f32); 3] = [
    ("thin", THIN_BORDER),
    ("medium", MEDIUM_BORDER),
    ("thick", THICK_BORDER),
];
impl Property {
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn is_inherited(self) -> bool {
        matches!(
            self,
            Property::Direction
                | Property::FontStyle
                | Property::FontWeight
                | Property::TextAlign
                | Property::Visibility
                | Property::FontSize
                | Property::LineHeight
                | Property::FontFamily
                | Property::WhiteSpace
                | Property::TextIndent
                | Property::BorderSpacing
                | Property::BorderCollapse
                | Property::ListStyleType
                | Property::ListStylePosition
                | Property::ListStyleImage
                | Property::Quotes
        )
    }
}

impl Sides {
    fn each(self) -> [Property; 4] {
        [self.top, self.right, self.bottom, self.left]
    }

    fn block(self) -> [Property; 2] {
        [self.top, self.bottom]
    }

    fn inline(self) -> [Property; 2] {
        [self.inline_start, self.inline_end]
    }
}

pub(crate) fn is_on_short_list(property_name: &str) -> bool {
    NAMES_ON_SHORT_LIST.contains(&property_name.trim().to_ascii_lowercase().as_str())
}

pub(crate) struct WrittenValue {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) is_important: bool,
}

pub(crate) fn values_in(block: &str) -> Vec<WrittenValue> {
    let mut scanner = Scanner::new(block);
    let mut values = Vec::new();
    loop {
        scanner.skip_space();
        if scanner.is_at_end() {
            return values;
        }
        let name = scanner.name();
        scanner.skip_space();
        let has_colon = scanner.eat(":");
        let value = scanner.checked_until(&[';']);
        scanner.eat(";");
        let (Some(name), true, Ok(value)) = (name, has_colon, value) else {
            continue;
        };
        let written = without_comments(value);
        let (value, is_important) = match written.trim().rsplit_once(IMPORTANT_SIGN) {
            Some((before, after)) if after.trim().eq_ignore_ascii_case(IMPORTANT_WORD) => {
                (before.trim(), true)
            }
            _ => (written.trim(), false),
        };
        values.push(WrittenValue {
            name: name.to_ascii_lowercase(),
            value: value.to_string(),
            is_important,
        });
    }
}

pub(crate) fn declarations_of(block: &str, referrer: &Referrer) -> Vec<Declaration> {
    values_in(block)
        .iter()
        .flat_map(|written| {
            let lowercase = written.value.to_ascii_lowercase();
            let value = Value {
                lowercase: &lowercase,
                written: &written.value,
                referrer,
            };
            specified_by(&written.name, &value)
                .into_iter()
                .map(|(property, specified)| Declaration {
                    property,
                    specified,
                    is_important: written.is_important,
                })
        })
        .collect()
}

fn without_comments(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find(COMMENT_START) {
        text.push_str(&rest[..start]);
        text.push(' ');
        rest = rest[start..]
            .find(COMMENT_END)
            .map_or("", |end| &rest[start + end + COMMENT_END.len()..]);
    }
    text.push_str(rest);
    text
}

pub(crate) struct Value<'a> {
    pub(crate) lowercase: &'a str,
    pub(crate) written: &'a str,
    pub(crate) referrer: &'a Referrer,
}

fn specified_by(name: &str, written_value: &Value) -> Vec<(Property, Specified)> {
    let value = written_value.lowercase;
    let one = |property: Property, read: fn(&str) -> Option<Specified>| {
        global_keyword(property, value)
            .or_else(|| read(value))
            .map(|specified| (property, specified))
            .into_iter()
            .collect()
    };
    let one_as_written = |property: Property, read: fn(&Value) -> Option<Specified>| {
        global_keyword(property, value)
            .or_else(|| read(written_value))
            .map(|specified| (property, specified))
            .into_iter()
            .collect()
    };
    match name {
        "font-style" => one(Property::FontStyle, font_style),
        "font-weight" => one(Property::FontWeight, font_weight),
        "font-size" => one(Property::FontSize, font_size),
        "font-family" => one_as_written(Property::FontFamily, |value| font_family(value.written)),
        "line-height" => one(Property::LineHeight, line_height),
        "direction" => one(Property::Direction, direction),
        "unicode-bidi" => one(Property::UnicodeBidi, unicode_bidi),
        "text-align" => one(Property::TextAlign, text_align),
        "text-indent" => one(Property::TextIndent, |value| {
            dimension(value, Signs::Any, AutoValue::Refused).map(Specified::Dimension)
        }),
        "white-space" => one(Property::WhiteSpace, white_space),
        "display" => one(Property::Display, display),
        "float" => one(Property::Float, float),
        "clear" => one(Property::Clear, clear),
        "visibility" => one(Property::Visibility, visibility),
        "page-break-before" => one(Property::BreakBefore, page_break),
        "break-before" => one(Property::BreakBefore, fragment_break),
        "page-break-after" => one(Property::BreakAfter, page_break),
        "break-after" => one(Property::BreakAfter, fragment_break),
        "page-break-inside" => one(Property::BreakInside, page_break_inside),
        "break-inside" => one(Property::BreakInside, fragment_break_inside),
        "orphans" => one(Property::Orphans, line_count),
        "widows" => one(Property::Widows, line_count),
        "height" | "block-size" => one(Property::Height, size),
        "width" | "inline-size" => one(Property::Width, size),
        "min-width" | "min-inline-size" => one(Property::MinWidth, size),
        "min-height" | "min-block-size" => one(Property::MinHeight, size),
        "max-width" | "max-inline-size" => one(Property::MaxWidth, maximum_size),
        "max-height" | "max-block-size" => one(Property::MaxHeight, maximum_size),
        "vertical-align" => one(Property::VerticalAlign, vertical_align),
        "margin" => four_sides(MARGINS, value, margin),
        "margin-top" => side(MARGINS.top, value, margin),
        "margin-right" => side(MARGINS.right, value, margin),
        "margin-bottom" => side(MARGINS.bottom, value, margin),
        "margin-left" => side(MARGINS.left, value, margin),
        "margin-block" => two_sides(MARGINS.block(), value, margin),
        "margin-block-start" => side(MARGINS.top, value, margin),
        "margin-block-end" => side(MARGINS.bottom, value, margin),
        "margin-inline" => two_sides(MARGINS.inline(), value, margin),
        "margin-inline-start" => side(MARGINS.inline_start, value, margin),
        "margin-inline-end" => side(MARGINS.inline_end, value, margin),
        "padding" => four_sides(PADDINGS, value, padding),
        "padding-top" => side(PADDINGS.top, value, padding),
        "padding-right" => side(PADDINGS.right, value, padding),
        "padding-bottom" => side(PADDINGS.bottom, value, padding),
        "padding-left" => side(PADDINGS.left, value, padding),
        "padding-block" => two_sides(PADDINGS.block(), value, padding),
        "padding-block-start" => side(PADDINGS.top, value, padding),
        "padding-block-end" => side(PADDINGS.bottom, value, padding),
        "padding-inline" => two_sides(PADDINGS.inline(), value, padding),
        "padding-inline-start" => side(PADDINGS.inline_start, value, padding),
        "padding-inline-end" => side(PADDINGS.inline_end, value, padding),
        "border-width" => four_sides(BORDER_WIDTHS, value, border_width),
        "border-style" => four_sides(BORDER_STYLES, value, border_style),
        "border-top-width" => side(BORDER_WIDTHS.top, value, border_width),
        "border-right-width" => side(BORDER_WIDTHS.right, value, border_width),
        "border-bottom-width" => side(BORDER_WIDTHS.bottom, value, border_width),
        "border-left-width" => side(BORDER_WIDTHS.left, value, border_width),
        "border-top-style" => side(BORDER_STYLES.top, value, border_style),
        "border-right-style" => side(BORDER_STYLES.right, value, border_style),
        "border-bottom-style" => side(BORDER_STYLES.bottom, value, border_style),
        "border-left-style" => side(BORDER_STYLES.left, value, border_style),
        "border" => border_of(&BORDER_WIDTHS.each(), &BORDER_STYLES.each(), value),
        "border-top" | "border-block-start" => {
            border_of(&[BORDER_WIDTHS.top], &[BORDER_STYLES.top], value)
        }
        "border-right" => border_of(&[BORDER_WIDTHS.right], &[BORDER_STYLES.right], value),
        "border-bottom" | "border-block-end" => {
            border_of(&[BORDER_WIDTHS.bottom], &[BORDER_STYLES.bottom], value)
        }
        "border-left" => border_of(&[BORDER_WIDTHS.left], &[BORDER_STYLES.left], value),
        "border-block" => border_of(&BORDER_WIDTHS.block(), &BORDER_STYLES.block(), value),
        "border-inline" => border_of(&BORDER_WIDTHS.inline(), &BORDER_STYLES.inline(), value),
        "border-inline-start" => border_of(
            &[BORDER_WIDTHS.inline_start],
            &[BORDER_STYLES.inline_start],
            value,
        ),
        "border-inline-end" => border_of(
            &[BORDER_WIDTHS.inline_end],
            &[BORDER_STYLES.inline_end],
            value,
        ),
        "border-spacing" => one(Property::BorderSpacing, border_spacing),
        "border-collapse" => one(Property::BorderCollapse, border_collapse),
        "background-color" => one(Property::BackgroundColour, background_colour),
        "background-image" => one_as_written(Property::BackgroundImage, backgrounds::images),
        "background-position" => {
            one_as_written(Property::BackgroundPosition, backgrounds::positions)
        }
        "background-size" => one_as_written(Property::BackgroundSize, backgrounds::sizes),
        "background-repeat" => {
            one_as_written(Property::BackgroundRepeat, backgrounds::repeats_by_layer)
        }
        "background-origin" => one_as_written(Property::BackgroundOrigin, backgrounds::box_areas),
        "background-clip" => one_as_written(Property::BackgroundClip, backgrounds::box_areas),
        "background" => every_side_takes_keyword(&SET_BY_BACKGROUND, value)
            .unwrap_or_else(|| backgrounds::shorthand(written_value)),
        "all" => PROPERTIES_ALL_SETS
            .into_iter()
            .filter_map(|property| {
                global_keyword(property, value).map(|specified| (property, specified))
            })
            .collect(),
        "font" => font_shorthand(written_value),
        "list-style-type" => one(Property::ListStyleType, list_style_type),
        "list-style-position" => one(Property::ListStylePosition, list_style_position),
        "list-style-image" => one_as_written(Property::ListStyleImage, list_style_image),
        "list-style" => list_style_shorthand(written_value),
        "content" => one_as_written(Property::Content, content),
        "counter-reset" => one_as_written(Property::CounterReset, counter_reset),
        "counter-increment" => one_as_written(Property::CounterIncrement, counter_increment),
        "quotes" => one_as_written(Property::Quotes, quotes),
        _ => Vec::new(),
    }
}

fn global_keyword(property: Property, value: &str) -> Option<Specified> {
    match value {
        "inherit" => Some(Specified::Inherit),
        "unset" if property.is_inherited() => Some(Specified::Inherit),
        "initial" | "revert" | "unset" => Some(Specified::Initial),
        _ => None,
    }
}

fn every_side_takes_keyword(
    properties: &[Property],
    value: &str,
) -> Option<Vec<(Property, Specified)>> {
    let first = *properties.first()?;
    global_keyword(first, value).map(|keyword| {
        properties
            .iter()
            .map(|property| (*property, keyword.clone()))
            .collect()
    })
}

fn side(
    property: Property,
    value: &str,
    read: fn(&str) -> Option<Specified>,
) -> Vec<(Property, Specified)> {
    global_keyword(property, value)
        .or_else(|| read(value))
        .map(|specified| (property, specified))
        .into_iter()
        .collect()
}

fn two_sides(
    [start, end]: [Property; 2],
    value: &str,
    read: fn(&str) -> Option<Specified>,
) -> Vec<(Property, Specified)> {
    if let Some(keywords) = every_side_takes_keyword(&[start, end], value) {
        return keywords;
    }
    let values: Option<Vec<Specified>> = value.split_whitespace().map(read).collect();
    match values.as_deref() {
        Some([both]) => vec![(start, both.clone()), (end, both.clone())],
        Some([first, second]) => vec![(start, first.clone()), (end, second.clone())],
        _ => Vec::new(),
    }
}

fn four_sides(
    sides: Sides,
    value: &str,
    read: fn(&str) -> Option<Specified>,
) -> Vec<(Property, Specified)> {
    if let Some(keywords) = every_side_takes_keyword(&sides.each(), value) {
        return keywords;
    }
    let values: Option<Vec<Specified>> = value.split_whitespace().map(read).collect();
    let [top, right, bottom, left] = match values.as_deref() {
        Some([all]) => [all, all, all, all],
        Some([vertical, horizontal]) => [vertical, horizontal, vertical, horizontal],
        Some([top, horizontal, bottom]) => [top, horizontal, bottom, horizontal],
        Some([top, right, bottom, left]) => [top, right, bottom, left],
        _ => return Vec::new(),
    };
    vec![
        (sides.top, top.clone()),
        (sides.right, right.clone()),
        (sides.bottom, bottom.clone()),
        (sides.left, left.clone()),
    ]
}

fn size(value: &str) -> Option<Specified> {
    dimension(value, Signs::NotNegative, AutoValue::Allowed).map(Specified::Dimension)
}

fn maximum_size(value: &str) -> Option<Specified> {
    if value == "none" {
        return Some(Specified::NoLimit);
    }
    dimension(value, Signs::NotNegative, AutoValue::Refused).map(Specified::Dimension)
}

fn vertical_align(value: &str) -> Option<Specified> {
    let vertical_align = match value {
        "baseline" => VerticalAlign::Baseline,
        "sub" => VerticalAlign::Sub,
        "super" => VerticalAlign::Super,
        "text-top" => VerticalAlign::TextTop,
        "text-bottom" => VerticalAlign::TextBottom,
        "middle" => VerticalAlign::Middle,
        "top" => VerticalAlign::Top,
        "bottom" => VerticalAlign::Bottom,
        _ => {
            return dimension(value, Signs::Any, AutoValue::Refused).map(Specified::Dimension);
        }
    };
    Some(Specified::VerticalAlign(vertical_align))
}

fn digit_count(text: &str) -> usize {
    text.find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len())
}

pub(crate) fn attribute_integer(value: &str) -> Option<u32> {
    let value = value.trim_start_matches(HTML_WHITE_SPACE);
    let (digits, is_negative) = match value.strip_prefix('-') {
        Some(digits) => (digits, true),
        None => (value.strip_prefix('+').unwrap_or(value), false),
    };
    digits[..digit_count(digits)]
        .parse()
        .ok()
        .filter(|number| !is_negative || *number == 0)
}

pub(crate) fn attribute_dimension(value: &str) -> Option<Dimension> {
    let value = value.trim_start_matches(HTML_WHITE_SPACE);
    let integer_length = digit_count(value);
    if integer_length == 0 {
        return None;
    }
    let mut number = value[..integer_length].to_string();
    let mut rest = &value[integer_length..];
    if let Some(after_point) = rest.strip_prefix(DECIMAL_POINT) {
        let fraction_length = digit_count(after_point);
        number.push(DECIMAL_POINT);
        number.push_str(&after_point[..fraction_length]);
        rest = &after_point[fraction_length..];
    }
    let number: f32 = number.parse().ok()?;
    Some(match rest.starts_with(PERCENT_UNIT) {
        true => Dimension::Percent(number),
        false => Dimension::Pixels(number),
    })
}

fn margin(value: &str) -> Option<Specified> {
    dimension(value, Signs::Any, AutoValue::Allowed).map(Specified::Dimension)
}

fn padding(value: &str) -> Option<Specified> {
    dimension(value, Signs::NotNegative, AutoValue::Refused).map(Specified::Dimension)
}

fn border_width(value: &str) -> Option<Specified> {
    if let Some((_, pixels)) = BORDER_WIDTH_KEYWORDS
        .iter()
        .find(|(keyword, _)| *keyword == value)
    {
        return Some(Specified::Dimension(Dimension::Pixels(*pixels)));
    }
    length(value).map(Specified::Dimension)
}

fn border_style(value: &str) -> Option<Specified> {
    BORDER_STYLE_KEYWORDS
        .iter()
        .find(|(keyword, _)| *keyword == value)
        .map(|(_, style)| Specified::BorderStyle(*style))
}

fn border_of(widths: &[Property], styles: &[Property], value: &str) -> Vec<(Property, Specified)> {
    if let Some(keyword) = widths
        .first()
        .and_then(|first| global_keyword(*first, value))
    {
        return widths
            .iter()
            .chain(styles)
            .map(|property| (*property, keyword.clone()))
            .collect();
    }
    let mut width = Specified::Dimension(Dimension::Pixels(MEDIUM_BORDER));
    let mut style = Specified::BorderStyle(BorderStyle::None);
    for word in value.split_whitespace() {
        if let Some(read) = border_width(word) {
            width = read;
        } else if let Some(read) = border_style(word) {
            style = read;
        }
    }
    widths
        .iter()
        .map(|property| (*property, width.clone()))
        .chain(styles.iter().map(|property| (*property, style.clone())))
        .collect()
}

fn border_spacing(value: &str) -> Option<Specified> {
    let lengths: Option<Vec<Dimension>> = value.split_whitespace().map(length).collect();
    let (horizontal, vertical) = match lengths?.as_slice() {
        [both] => (*both, *both),
        [horizontal, vertical] => (*horizontal, *vertical),
        _ => return None,
    };
    Some(Specified::BorderSpacing {
        horizontal,
        vertical,
    })
}

fn border_collapse(value: &str) -> Option<Specified> {
    match value {
        "collapse" => Some(Specified::BordersCollapse(true)),
        "separate" => Some(Specified::BordersCollapse(false)),
        _ => None,
    }
}

fn background_colour(value: &str) -> Option<Specified> {
    Colour::written_as(value).map(Specified::BackgroundColour)
}

fn length(value: &str) -> Option<Dimension> {
    dimension(value, Signs::NotNegative, AutoValue::Refused)
        .filter(|length| !matches!(length, Dimension::Percent(_)))
}

pub(crate) fn dimension(value: &str, signs: Signs, auto: AutoValue) -> Option<Dimension> {
    if value == "auto" {
        return (auto == AutoValue::Allowed).then_some(Dimension::Auto);
    }
    let number_length = value
        .char_indices()
        .find(|(index, character)| {
            !(character.is_ascii_digit()
                || *character == '.'
                || (*index == 0 && (*character == '-' || *character == '+')))
        })
        .map_or(value.len(), |(index, _)| index);
    let (number, unit) = value.split_at(number_length);
    let number: f32 = number.parse().ok()?;
    if !number.is_finite() || (signs == Signs::NotNegative && number < 0.0) {
        return None;
    }
    let inches = |per_inch: f32| Some(Dimension::Pixels(number * PIXELS_PER_INCH / per_inch));
    match unit {
        "" if number == 0.0 => Some(Dimension::Pixels(0.0)),
        "px" => Some(Dimension::Pixels(number)),
        "em" => Some(Dimension::Ems(number)),
        "rem" => Some(Dimension::Rems(number)),
        "ex" | "ch" => Some(Dimension::Ems(number * EMS_PER_LETTER)),
        PERCENT_UNIT => Some(Dimension::Percent(number)),
        "in" => inches(1.0),
        "pt" => inches(POINTS_PER_INCH),
        "pc" => inches(PICAS_PER_INCH),
        "cm" => inches(CENTIMETRES_PER_INCH),
        "mm" => inches(MILLIMETRES_PER_INCH),
        "q" => inches(QUARTER_MILLIMETRES_PER_INCH),
        _ => None,
    }
}

pub(crate) fn font_style(value: &str) -> Option<Specified> {
    match value.split_whitespace().next()? {
        "normal" if value == "normal" => Some(Specified::Italic(false)),
        "italic" if value == "italic" => Some(Specified::Italic(true)),
        "oblique" => Some(Specified::Italic(true)),
        _ => None,
    }
}

pub(crate) fn font_weight(value: &str) -> Option<Specified> {
    match value {
        "normal" => Some(Specified::Weight(NORMAL_WEIGHT)),
        "bold" => Some(Specified::Weight(BOLD_WEIGHT)),
        "bolder" => Some(Specified::Bolder),
        "lighter" => Some(Specified::Lighter),
        number => {
            let weight: f32 = number.parse().ok()?;
            (LIGHTEST_WEIGHT..=HEAVIEST_WEIGHT)
                .contains(&weight)
                .then_some(Specified::Weight(weight as u16))
        }
    }
}

fn font_size(value: &str) -> Option<Specified> {
    if let Some((_, text_sizes)) = FONT_SIZE_KEYWORDS
        .iter()
        .find(|(keyword, _)| *keyword == value)
    {
        return Some(Specified::FontSize(FontSizeValue::TextSizes(*text_sizes)));
    }
    match value {
        "larger" => return Some(Specified::FontSize(FontSizeValue::Larger)),
        "smaller" => return Some(Specified::FontSize(FontSizeValue::Smaller)),
        _ => {}
    }
    dimension(value, Signs::NotNegative, AutoValue::Refused)
        .map(|size| Specified::FontSize(FontSizeValue::Dimension(size)))
}

fn font_family(written: &str) -> Option<Specified> {
    FontFamilies::read(written).map(Specified::FontFamilies)
}

fn line_height(value: &str) -> Option<Specified> {
    if value == "normal" {
        return Some(Specified::LineHeight(LineHeightValue::Normal));
    }
    if let Ok(factor) = value.parse::<f32>() {
        return (factor.is_finite() && factor >= 0.0)
            .then_some(Specified::LineHeight(LineHeightValue::Factor(factor)));
    }
    dimension(value, Signs::NotNegative, AutoValue::Refused)
        .map(|height| Specified::LineHeight(LineHeightValue::Dimension(height)))
}

fn direction(value: &str) -> Option<Specified> {
    let direction = match value {
        "ltr" => Direction::LeftToRight,
        "rtl" => Direction::RightToLeft,
        _ => return None,
    };
    Some(Specified::Direction(direction))
}

fn unicode_bidi(value: &str) -> Option<Specified> {
    let unicode_bidi = match value {
        "normal" => UnicodeBidi::Normal,
        "embed" => UnicodeBidi::Embed,
        "isolate" => UnicodeBidi::Isolate,
        "bidi-override" => UnicodeBidi::BidiOverride,
        "isolate-override" => UnicodeBidi::IsolateOverride,
        "plaintext" => UnicodeBidi::Plaintext,
        _ => return None,
    };
    Some(Specified::UnicodeBidi(unicode_bidi))
}

fn text_align(value: &str) -> Option<Specified> {
    let text_align = match value {
        "center" => TextAlign::Centre,
        "left" => TextAlign::Left,
        "right" => TextAlign::Right,
        "start" => TextAlign::Start,
        "end" => TextAlign::End,
        "justify" => TextAlign::Justify,
        "match-parent" => return Some(Specified::MatchParent),
        _ => return None,
    };
    Some(Specified::TextAlign(text_align))
}

fn white_space(value: &str) -> Option<Specified> {
    let white_space = match value {
        "normal" | "nowrap" => WhiteSpace::Collapsed,
        "pre-line" => WhiteSpace::LineBreaksKept,
        "pre" | "pre-wrap" | "break-spaces" => WhiteSpace::Kept,
        _ => return None,
    };
    Some(Specified::WhiteSpace(white_space))
}

fn display(value: &str) -> Option<Specified> {
    if value == "none" {
        Some(Specified::Display(None))
    } else if INLINE_DISPLAY_VALUES.contains(&value) {
        Some(Specified::Display(Some(Display::Inline)))
    } else if INLINE_BLOCK_DISPLAY_VALUES.contains(&value) {
        Some(Specified::Display(Some(Display::InlineBlock)))
    } else if BLOCK_DISPLAY_VALUES.contains(&value) {
        Some(Specified::Display(Some(Display::Block)))
    } else if LIST_ITEM_DISPLAY_VALUES.contains(&value) {
        Some(Specified::Display(Some(Display::ListItem)))
    } else if value == TABLE_HEADER_GROUP_DISPLAY_VALUE {
        Some(Specified::Display(Some(Display::TableHeaderGroup)))
    } else if value == TABLE_FOOTER_GROUP_DISPLAY_VALUE {
        Some(Specified::Display(Some(Display::TableFooterGroup)))
    } else if value == CONTENTS_DISPLAY_VALUE {
        Some(Specified::Display(Some(Display::Contents)))
    } else {
        None
    }
}

fn float(value: &str) -> Option<Specified> {
    let float = match value {
        "none" => SideValue::Physical(Float::None),
        "left" => SideValue::Physical(Float::Left),
        "right" => SideValue::Physical(Float::Right),
        "inline-start" => SideValue::InlineStart,
        "inline-end" => SideValue::InlineEnd,
        _ => return None,
    };
    Some(Specified::Float(float))
}

fn clear(value: &str) -> Option<Specified> {
    let clear = match value {
        "none" => SideValue::Physical(Clear::None),
        "left" => SideValue::Physical(Clear::Left),
        "right" => SideValue::Physical(Clear::Right),
        "both" => SideValue::Physical(Clear::Both),
        "inline-start" => SideValue::InlineStart,
        "inline-end" => SideValue::InlineEnd,
        _ => return None,
    };
    Some(Specified::Clear(clear))
}

fn list_style_type(value: &str) -> Option<Specified> {
    match value {
        NONE => Some(Specified::ListStyleType(None)),
        name if is_identifier(name) && !CSS_WIDE_KEYWORDS.contains(&name) => {
            Some(Specified::ListStyleType(Some(CounterStyle::named(name))))
        }
        _ => None,
    }
}

fn list_style_position(value: &str) -> Option<Specified> {
    match value {
        "outside" => Some(Specified::ListStylePosition(ListStylePosition::Outside)),
        "inside" => Some(Specified::ListStylePosition(ListStylePosition::Inside)),
        _ => None,
    }
}

fn list_style_image(value: &Value) -> Option<Specified> {
    match value.lowercase {
        NONE => Some(Specified::ListStyleImage(None)),
        _ => url_of(value).map(|url| Specified::ListStyleImage(Some(url))),
    }
}

fn list_style_shorthand(value: &Value) -> Vec<(Property, Specified)> {
    const SET_BY_LIST_STYLE: [Property; 3] = [
        Property::ListStyleType,
        Property::ListStylePosition,
        Property::ListStyleImage,
    ];
    if let Some(keywords) = every_side_takes_keyword(&SET_BY_LIST_STYLE, value.lowercase) {
        return keywords;
    }
    let mut counter_style = None;
    let mut position = None;
    let mut image = None;
    let mut none_count = 0;
    for word in words_of(value) {
        let read = if word.lowercase == NONE {
            none_count += 1;
            continue;
        } else if let Some(read) = list_style_position(word.lowercase) {
            position.replace(read)
        } else if word.lowercase.starts_with(URL_START) {
            let Some(read) = list_style_image(&word) else {
                return Vec::new();
            };
            image.replace(read)
        } else if let Some(read) = list_style_type(word.lowercase) {
            counter_style.replace(read)
        } else {
            return Vec::new();
        };
        if read.is_some() {
            return Vec::new();
        }
    }
    let none_type = Specified::ListStyleType(None);
    let none_image = Specified::ListStyleImage(None);
    let (counter_style, image) = match (none_count, counter_style, image) {
        (0, counter_style, image) => (counter_style, image),
        (1, None, image) => (Some(none_type), image),
        (1, Some(counter_style), None) => (Some(counter_style), Some(none_image)),
        (2, None, None) => (Some(none_type), Some(none_image)),
        _ => return Vec::new(),
    };
    vec![
        (
            Property::ListStyleType,
            counter_style.unwrap_or(Specified::Initial),
        ),
        (
            Property::ListStylePosition,
            position.unwrap_or(Specified::Initial),
        ),
        (
            Property::ListStyleImage,
            image.unwrap_or(Specified::Initial),
        ),
    ]
}

fn content(value: &Value) -> Option<Specified> {
    if value.lowercase == NORMAL || value.lowercase == NONE {
        return Some(Specified::Content(None));
    }
    let mut scanner = Scanner::new(value.written);
    let mut items = Vec::new();
    loop {
        scanner.skip_space();
        let Some(next) = scanner.peek() else {
            return Some(Specified::Content(Some(items)));
        };
        if QUOTES.contains(&next) {
            scanner.advance();
            items.push(ContentItem::Text(scanner.string(next).ok()?));
            continue;
        }
        let name = scanner.name()?.to_ascii_lowercase();
        if scanner.eat("(") {
            let arguments = scanner.checked_until(&[FUNCTION_END]).ok()?;
            scanner.eat(")");
            items.extend(function_item(&name, &arguments_of(arguments))?);
        } else {
            items.push(quote_item(&name)?);
        }
    }
}

fn function_item(name: &str, arguments: &[&str]) -> Option<Option<ContentItem>> {
    let item = match (name, arguments) {
        ("counter", [counter]) => ContentItem::Counter {
            name: counter_name(counter)?,
            style: Some(CounterStyle::Decimal),
        },
        ("counter", [counter, style]) => ContentItem::Counter {
            name: counter_name(counter)?,
            style: counter_style_named(style)?,
        },
        ("counters", [counter, separator]) => ContentItem::Counters {
            name: counter_name(counter)?,
            separator: string_in(separator)?,
            style: Some(CounterStyle::Decimal),
        },
        ("counters", [counter, separator, style]) => ContentItem::Counters {
            name: counter_name(counter)?,
            separator: string_in(separator)?,
            style: counter_style_named(style)?,
        },
        ("attr", [attribute]) if is_identifier(attribute) => {
            ContentItem::Attribute(attribute.to_string())
        }
        ("url", _) => return Some(None),
        _ => return None,
    };
    Some(Some(item))
}

fn quote_item(name: &str) -> Option<ContentItem> {
    match name {
        "open-quote" => Some(ContentItem::OpenQuote),
        "close-quote" => Some(ContentItem::CloseQuote),
        "no-open-quote" => Some(ContentItem::NoOpenQuote),
        "no-close-quote" => Some(ContentItem::NoCloseQuote),
        _ => None,
    }
}

pub(crate) fn arguments_of(text: &str) -> Vec<&str> {
    let mut scanner = Scanner::new(text);
    let mut arguments = Vec::new();
    loop {
        arguments.push(scanner.until(&[ARGUMENT_SEPARATOR]).trim());
        if !scanner.eat(",") {
            return arguments;
        }
    }
}

pub(crate) fn string_in(text: &str) -> Option<String> {
    let mut scanner = Scanner::new(text);
    let quote = scanner.advance().filter(|first| QUOTES.contains(first))?;
    let string = scanner.string(quote).ok()?;
    scanner.is_at_end().then_some(string)
}

fn counter_name(name: &str) -> Option<String> {
    let lowercase = name.to_ascii_lowercase();
    let is_keyword = lowercase == NONE || CSS_WIDE_KEYWORDS.contains(&lowercase.as_str());
    (is_identifier(name) && !is_keyword).then(|| name.to_string())
}

fn counter_style_named(name: &str) -> Option<Option<CounterStyle>> {
    match name.to_ascii_lowercase().as_str() {
        NONE => Some(None),
        lowercase if is_identifier(lowercase) => Some(Some(CounterStyle::named(lowercase))),
        _ => None,
    }
}

fn counter_reset(value: &Value) -> Option<Specified> {
    counter_changes(value, RESET_VALUE)
}

fn counter_increment(value: &Value) -> Option<Specified> {
    counter_changes(value, INCREMENT_VALUE)
}

fn counter_changes(value: &Value, value_without_number: i64) -> Option<Specified> {
    if value.lowercase == NONE {
        return Some(Specified::CounterChanges(Vec::new()));
    }
    let mut changes: Vec<CounterChange> = Vec::new();
    let mut can_take_number = false;
    for word in value.written.split_whitespace() {
        match word.parse::<i64>() {
            Ok(number) if can_take_number => {
                changes.last_mut()?.value = number;
                can_take_number = false;
            }
            Ok(_) => return None,
            Err(_) => {
                changes.push(CounterChange {
                    name: counter_name(word)?,
                    value: value_without_number,
                });
                can_take_number = true;
            }
        }
    }
    (!changes.is_empty()).then_some(Specified::CounterChanges(changes))
}

fn quotes(value: &Value) -> Option<Specified> {
    if value.lowercase == NONE {
        return Some(Specified::Quotes(Arc::from([])));
    }
    let mut scanner = Scanner::new(value.written);
    let mut strings = Vec::new();
    loop {
        scanner.skip_space();
        let Some(quote) = scanner.advance() else {
            break;
        };
        if !QUOTES.contains(&quote) {
            return None;
        }
        strings.push(scanner.string(quote).ok()?);
    }
    if strings.is_empty() || strings.len() % 2 != 0 {
        return None;
    }
    let pairs = strings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[open, close]| QuotePair {
            open: open.clone(),
            close: close.clone(),
        })
        .collect();
    Some(Specified::Quotes(pairs))
}

pub(crate) fn words_of<'a>(value: &Value<'a>) -> Vec<Value<'a>> {
    let mut words = Vec::new();
    let mut start = None;
    let mut depth = 0_usize;
    let mut is_after_function = false;
    for (index, character) in value.written.char_indices() {
        let is_next_word = is_after_function && (character.is_alphanumeric() || character == '#');
        if let (Some(word_start), true) = (start, is_next_word) {
            words.push(word_start..index);
            start = Some(index);
        }
        match character {
            '(' => depth += 1,
            URL_END => depth = depth.saturating_sub(1),
            _ => {}
        }
        is_after_function = character == URL_END && depth == 0;
        let is_space = character.is_ascii_whitespace() && depth == 0;
        match (start, is_space) {
            (None, false) => start = Some(index),
            (Some(word_start), true) => {
                words.push(word_start..index);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(word_start) = start {
        words.push(word_start..value.written.len());
    }
    words
        .into_iter()
        .map(|range| Value {
            lowercase: &value.lowercase[range.clone()],
            written: &value.written[range],
            referrer: value.referrer,
        })
        .collect()
}

pub(crate) fn url_of(value: &Value) -> Option<Url> {
    if !value.lowercase.starts_with(URL_START) || !value.lowercase.ends_with(URL_END) {
        return None;
    }
    let inside = value.written[URL_START.len()..value.written.len() - 1].trim();
    let href = match inside.chars().next() {
        Some(quote) if QUOTES.contains(&quote) => {
            inside.strip_prefix(quote)?.strip_suffix(quote)?
        }
        _ => inside,
    };
    Some(Url {
        referrer: value.referrer.clone(),
        href: href.to_string(),
    })
}

fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    let first_is_allowed = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || first == '-');
    first_is_allowed
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
}

fn visibility(value: &str) -> Option<Specified> {
    match value {
        "hidden" | "collapse" => Some(Specified::Visible(false)),
        "visible" => Some(Specified::Visible(true)),
        _ => None,
    }
}

fn page_break(value: &str) -> Option<Specified> {
    match value {
        "always" | "left" | "right" => Some(Specified::PageBreak(PageBreak::Always)),
        _ => page_break_inside(value),
    }
}

fn fragment_break(value: &str) -> Option<Specified> {
    match value {
        "page" | "left" | "right" | "recto" | "verso" => {
            Some(Specified::PageBreak(PageBreak::Always))
        }
        "column" => Some(Specified::PageBreak(PageBreak::Auto)),
        _ => fragment_break_inside(value),
    }
}

fn page_break_inside(value: &str) -> Option<Specified> {
    match value {
        "auto" => Some(Specified::PageBreak(PageBreak::Auto)),
        "avoid" => Some(Specified::PageBreak(PageBreak::Avoid)),
        _ => None,
    }
}

fn fragment_break_inside(value: &str) -> Option<Specified> {
    match value {
        "avoid-page" => Some(Specified::PageBreak(PageBreak::Avoid)),
        "avoid-column" => Some(Specified::PageBreak(PageBreak::Auto)),
        _ => page_break_inside(value),
    }
}

fn line_count(value: &str) -> Option<Specified> {
    let count = value.parse().ok().filter(|count| *count > 0)?;
    Some(Specified::LineCount(count))
}

fn font_shorthand(written_value: &Value) -> Vec<(Property, Specified)> {
    let value = written_value.lowercase;
    const SET_BY_FONT: [Property; 5] = [
        Property::FontStyle,
        Property::FontWeight,
        Property::FontSize,
        Property::LineHeight,
        Property::FontFamily,
    ];
    if let Some(keyword) = global_keyword(Property::FontStyle, value) {
        return SET_BY_FONT
            .into_iter()
            .map(|property| (property, keyword.clone()))
            .collect();
    }
    let mut style = Specified::Italic(false);
    let mut weight = Specified::Weight(NORMAL_WEIGHT);
    if SYSTEM_FONTS.contains(&value) {
        return vec![
            (Property::FontStyle, style),
            (Property::FontWeight, weight),
            (Property::FontSize, Specified::Initial),
            (Property::LineHeight, Specified::Initial),
            (Property::FontFamily, Specified::Initial),
        ];
    }
    let mut rest = value;
    while let Some(word) = rest.split_whitespace().next() {
        let after_word = rest.trim_start()[word.len()..].trim_start();
        let (size, height) = match word.split_once(LINE_HEIGHT_SIGN) {
            Some((size, height)) => (size, Some(height)),
            None => (word, None),
        };
        let is_size = FONT_SIZE_KEYWORDS
            .iter()
            .any(|(keyword, _)| *keyword == size)
            || RELATIVE_FONT_SIZE_KEYWORDS.contains(&size)
            || (size.starts_with(|first: char| first.is_ascii_digit() || first == '.')
                && !size.chars().all(|character| character.is_ascii_digit()));
        if is_size {
            let Some(Specified::FontSize(size)) = font_size(size) else {
                return Vec::new();
            };
            let (height, family) = match (height, after_word.strip_prefix(LINE_HEIGHT_SIGN)) {
                (Some(""), _) | (None, Some(_)) => {
                    let after_sign = after_word.trim_start_matches(LINE_HEIGHT_SIGN).trim_start();
                    let height = after_sign.split_whitespace().next().unwrap_or("");
                    (height, after_sign[height.len()..].trim_start())
                }
                (Some(height), _) => (height, after_word),
                (None, None) => ("normal", after_word),
            };
            let family = &written_value.written[value.len() - family.len()..];
            let (Some(height), Some(family)) = (line_height(height), font_family(family)) else {
                return Vec::new();
            };
            return vec![
                (Property::FontStyle, style),
                (Property::FontWeight, weight),
                (Property::FontSize, Specified::FontSize(size)),
                (Property::LineHeight, height),
                (Property::FontFamily, family),
            ];
        }
        match word {
            "italic" | "oblique" => style = Specified::Italic(true),
            "normal" | "small-caps" => {}
            word => match font_weight(word) {
                Some(read) => weight = read,
                None => return Vec::new(),
            },
        }
        rest = after_word;
    }
    Vec::new()
}
