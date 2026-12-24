mod code;
mod paragraph;

use std::ops::Mul;
use std::sync::{Arc, LazyLock};

use crate::backgrounds::{Backgrounds, BoxArea, PaintedPicture};
use crate::colour::Colour;
use crate::counter_style::CounterStyle;
use crate::fonts::{FontFace, FontFamilies};
use crate::properties::{
    self, BOLD_WEIGHT, Declaration, Dimension, FontSizeValue, LineHeightValue, NORMAL_WEIGHT,
    PROPERTY_COUNT, Property, SideValue, Specified, attribute_dimension, declarations_of,
};
use crate::selector::{Selector, Specificity};
use crate::stylesheet::{Imports, NoImports, Rule, Stylesheet, read_stylesheet};
use crate::{Element, table_attributes};
use code::Code;

const HTML_DEFAULT_STYLES: &str = "
    html, body, address, blockquote, dialog, div, figure, figcaption, footer, form, header, hr,
    legend, listing, main, p, plaintext, pre, search, xmp, article, aside, h1, h2, h3, h4, h5,
    h6, hgroup, nav, section, dir, dd, dl, dt, menu, ol, ul, details, summary, fieldset,
    optgroup { display: block }
    li { display: list-item; text-align: match-parent }
    table { display: table }
    caption { display: table-caption }
    colgroup { display: table-column-group }
    col { display: table-column }
    thead { display: table-header-group }
    tbody { display: table-row-group }
    tfoot { display: table-footer-group }
    tr { display: table-row }
    td, th { display: table-cell }
    ruby { display: ruby }
    rt { display: ruby-text }
    [dir]:dir(ltr), bdi:dir(ltr), math { direction: ltr }
    [dir]:dir(rtl), bdi:dir(rtl) { direction: rtl }
    address, blockquote, div, figure, figcaption, footer, form, header, hr, legend, listing,
    main, p, plaintext, pre, summary, xmp, article, aside, h1, h2, h3, h4, h5, h6, hgroup, nav,
    search, section, table, caption, colgroup, col, thead, tbody, tfoot, tr, td, th, dir, dd, dl,
    dt, menu, ol, ul, li, bdi, output, math, [dir=ltr i], [dir=rtl i], [dir=auto i] {
    unicode-bidi: isolate }
    bdo, bdo[dir] { unicode-bidi: isolate-override }
    textarea[dir=auto i], pre[dir=auto i] { unicode-bidi: plaintext }
    i, cite, em, var, address, dfn { font-style: italic }
    b, strong, h1, h2, h3, h4, h5, h6, th { font-weight: bold }
    caption, th { text-align: center }
    thead, tbody, tfoot, table > tr { vertical-align: middle }
    tr, td, th { vertical-align: inherit }
    rt { text-align: start }
    input, textarea, select, button { font-style: normal; font-weight: normal; text-align: start }
    button { text-align: center }
    blockquote, figure, listing, p, plaintext, pre, xmp { margin-top: 1em; margin-bottom: 1em }
    blockquote, figure { margin-left: 40px; margin-right: 40px }
    dir, dl, menu, ol, ul { margin-top: 1em; margin-bottom: 1em }
    dir dir, dir dl, dir menu, dir ol, dir ul, dl dir, dl dl, dl menu, dl ol, dl ul,
    menu dir, menu dl, menu menu, menu ol, menu ul, ol dir, ol dl, ol menu, ol ol, ol ul,
    ul dir, ul dl, ul menu, ul ol, ul ul { margin-top: 0; margin-bottom: 0 }
    dd { margin-inline-start: 40px }
    dir, menu, ol, ul { padding-inline-start: 40px }
    ol { list-style-type: decimal }
    dir, menu, ul { list-style-type: disc }
    h1 { margin-top: 0.67em; margin-bottom: 0.67em; font-size: 2em }
    h2 { margin-top: 0.83em; margin-bottom: 0.83em; font-size: 1.5em }
    h3 { margin-top: 1em; margin-bottom: 1em; font-size: 1.17em }
    h4 { margin-top: 1.33em; margin-bottom: 1.33em; font-size: 1em }
    h5 { margin-top: 1.67em; margin-bottom: 1.67em; font-size: 0.83em }
    h6 { margin-top: 2.33em; margin-bottom: 2.33em; font-size: 0.67em }
    hr { border-style: inset; border-width: 1px; margin: 0.5em auto }
    small, sub, sup { font-size: smaller }
    big { font-size: larger }
    pre, listing, xmp, plaintext, code, kbd, samp, tt { font-family: monospace }
    pre, listing, xmp, plaintext { white-space: pre }
    textarea { white-space: pre-wrap }
    nobr, td[nowrap], th[nowrap] { white-space: nowrap }
    table { border-spacing: 2px; border-collapse: separate; text-indent: initial }
    td, th { padding: 1px }
    q::before { content: open-quote }
    q::after { content: close-quote }
    head, link, meta, script, style, title, area, base, datalist, param, rp, template, [hidden],
    input[type=hidden], audio:not([controls]), dialog:not([open]) { display: none }
";
const LEAST_LINES_AT_PAGE_END: usize = 2;
const NAVIGATION_DOCUMENT_STYLES: &str = "nav li { list-style-type: none }";
const LISTS: [&str; 4] = ["dir", "menu", "ol", "ul"];
const BULLETED_LISTS: [&str; 3] = ["dir", "menu", "ul"];
const NUMBERED_LIST_TYPES: [(&str, CounterStyle); 5] = [
    ("1", CounterStyle::Decimal),
    ("a", CounterStyle::LowerLatin),
    ("A", CounterStyle::UpperLatin),
    ("i", CounterStyle::LowerRoman),
    ("I", CounterStyle::UpperRoman),
];
const BULLETED_LIST_TYPES: [(&str, Option<CounterStyle>); 4] = [
    ("none", None),
    ("disc", Some(CounterStyle::Disc)),
    ("circle", Some(CounterStyle::Circle)),
    ("square", Some(CounterStyle::Square)),
];
const ELEMENTS_WITH_ALIGN_AND_VALIGN_ATTRIBUTES: [&str; 6] =
    ["td", "th", "tr", "thead", "tbody", "tfoot"];
const ELEMENTS_WITH_SIZE_ATTRIBUTES: [&str; 1] = ["img"];
const SIZE_ATTRIBUTES: [(&str, Property); 2] =
    [("width", Property::Width), ("height", Property::Height)];
const LIGHTEST_NAMED_WEIGHT: u16 = 100;
const HEAVIEST_NAMED_WEIGHT: u16 = 900;
const RELATIVE_FONT_SIZE_STEP: f32 = 1.2;
const PERCENT: f32 = 100.0;
const ROOT_FONT_SIZE: Size = Size::TextSizes(1.0);
const MEDIUM_BORDER: f32 = 3.0;
const INITIAL_QUOTE_PAIRS: [(&str, &str); 2] = [("\u{201c}", "\u{201d}"), ("\u{2018}", "\u{2019}")];

static INITIAL_QUOTES: LazyLock<Vec<QuotePair>> = LazyLock::new(|| {
    INITIAL_QUOTE_PAIRS
        .iter()
        .map(|(open, close)| QuotePair {
            open: open.to_string(),
            close: close.to_string(),
        })
        .collect()
});

static HTML_RULES: LazyLock<RuleList> =
    LazyLock::new(|| RuleList::of(&format!("{HTML_DEFAULT_STYLES} {}", nested_list_rules())));
static NAVIGATION_DOCUMENT_RULES: LazyLock<RuleList> = LazyLock::new(|| {
    RuleList::of(&format!(
        "{HTML_DEFAULT_STYLES} {} {NAVIGATION_DOCUMENT_STYLES}",
        nested_list_rules()
    ))
});

fn nested_list_rules() -> String {
    let lists_in_list = |depth: usize| {
        let mut selectors = vec![String::new()];
        for _ in 0..depth {
            selectors = selectors
                .iter()
                .flat_map(|outer| LISTS.iter().map(move |list| format!("{outer}{list} ")))
                .collect();
        }
        selectors
            .iter()
            .flat_map(|outer| {
                BULLETED_LISTS
                    .iter()
                    .map(move |list| format!("{outer}{list}"))
            })
            .collect::<Vec<String>>()
            .join(", ")
    };
    format!(
        "{} {{ list-style-type: circle }} {} {{ list-style-type: square }}",
        lists_in_list(1),
        lists_in_list(2)
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnicodeBidi {
    #[default]
    Normal,
    Embed,
    Isolate,
    BidiOverride,
    IsolateOverride,
    Plaintext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    End,
    Left,
    Right,
    Centre,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Inline,
    InlineBlock,
    Block,
    ListItem,
    TableHeaderGroup,
    TableFooterGroup,
    Contents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoElement {
    Before,
    After,
    FirstLetter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentItem {
    Text(String),
    Counter {
        name: String,
        style: Option<CounterStyle>,
    },
    Counters {
        name: String,
        separator: String,
        style: Option<CounterStyle>,
    },
    Attribute(String),
    OpenQuote,
    CloseQuote,
    NoOpenQuote,
    NoCloseQuote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CounterChange {
    pub name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotePair {
    pub open: String,
    pub close: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Referrer {
    Document,
    Stylesheet(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub referrer: Referrer,
    pub href: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DefaultStyle {
    #[default]
    Html,
    NavigationDocument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageBreak {
    #[default]
    Auto,
    Avoid,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WhiteSpace {
    #[default]
    Collapsed,
    LineBreaksKept,
    Kept,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum VerticalAlign {
    #[default]
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    Raised(Length),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    Pixels(f32),
    TextSizes(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Length {
    Pixels(f32),
    TextSizes(f32),
    Percent(f32),
    #[default]
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Hidden,
    Dotted,
    Dashed,
    Solid,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub width: Size,
    pub style: BorderStyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSpacing {
    pub horizontal: Size,
    pub vertical: Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineHeight {
    #[default]
    Normal,
    Factor(f32),
    Size(Size),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub is_italic: bool,
    pub direction: Direction,
    pub unicode_bidi: UnicodeBidi,
    pub text_align: TextAlign,
    pub is_displayed: bool,
    pub display: Display,
    pub float: Float,
    pub clear: Clear,
    pub is_visible: bool,
    pub break_before: PageBreak,
    pub break_after: PageBreak,
    pub break_inside: PageBreak,
    pub orphans: usize,
    pub widows: usize,
    pub height: Length,
    pub width: Length,
    pub min_width: Length,
    pub max_width: Option<Length>,
    pub min_height: Length,
    pub max_height: Option<Length>,
    pub vertical_align: VerticalAlign,
    pub font_size: Size,
    pub line_height: LineHeight,
    pub font_families: FontFamilies,
    pub white_space: WhiteSpace,
    pub text_indent: Length,
    pub margin: Sides<Length>,
    pub padding: Sides<Length>,
    pub border: Sides<Border>,
    pub border_spacing: BorderSpacing,
    pub borders_collapse: bool,
    pub has_background_colour: bool,
    pub list_style_type: Option<CounterStyle>,
    pub list_style_position: ListStylePosition,
    pub list_style_image: Option<Url>,
    pub content: Option<Vec<ContentItem>>,
    pub counter_reset: Vec<CounterChange>,
    pub counter_increment: Vec<CounterChange>,
    backgrounds: Backgrounds,
    quotes: Option<Arc<[QuotePair]>>,
    code_around: Option<Code>,
    is_in_title_or_cell: bool,
    pub weight: u16,
    root_font_size: Size,
}

#[derive(Debug, Clone, Default)]
pub struct Styles {
    default_style: DefaultStyle,
    book_rules: RuleList,
}

#[derive(Debug, Clone, Default)]
struct RuleList {
    rules: Vec<Rule>,
    font_faces: Vec<FontFace>,
    with_pseudo_elements: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Default,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    Selector(Specificity),
    StyleAttribute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Precedence {
    is_important: bool,
    origin: Origin,
    strength: Strength,
    offers_before: usize,
}

struct Winners {
    by_property: [Option<(Precedence, Specified)>; PROPERTY_COUNT],
    offers: usize,
}

impl Default for Winners {
    fn default() -> Self {
        Winners {
            by_property: std::array::from_fn(|_| None),
            offers: 0,
        }
    }
}

impl Mul<f32> for Size {
    type Output = Size;

    fn mul(self, factor: f32) -> Size {
        match self {
            Size::Pixels(pixels) => Size::Pixels(pixels * factor),
            Size::TextSizes(text_sizes) => Size::TextSizes(text_sizes * factor),
        }
    }
}

impl From<Size> for Length {
    fn from(size: Size) -> Length {
        match size {
            Size::Pixels(pixels) => Length::Pixels(pixels),
            Size::TextSizes(text_sizes) => Length::TextSizes(text_sizes),
        }
    }
}

impl Length {
    pub const ZERO: Length = Length::Pixels(0.0);

    fn is_zero(self) -> bool {
        match self {
            Length::Pixels(amount) | Length::TextSizes(amount) | Length::Percent(amount) => {
                amount == 0.0
            }
            Length::Auto => false,
        }
    }
}

impl Size {
    pub const ZERO: Size = Size::Pixels(0.0);
}

impl Direction {
    fn turned<T>(self, [first, second]: [T; 2]) -> [T; 2] {
        match self {
            Direction::LeftToRight => [first, second],
            Direction::RightToLeft => [second, first],
        }
    }
}

impl TextAlign {
    fn matching_parent(parent: &Style) -> TextAlign {
        let [start, end] = parent.direction.turned([TextAlign::Left, TextAlign::Right]);
        match parent.text_align {
            TextAlign::Start => start,
            TextAlign::End => end,
            text_align => text_align,
        }
    }
}

impl BorderStyle {
    fn is_drawn(self) -> bool {
        !matches!(self, BorderStyle::None | BorderStyle::Hidden)
    }
}

impl Border {
    pub const NONE: Border = Border {
        width: Size::ZERO,
        style: BorderStyle::None,
    };
}

impl BorderSpacing {
    pub const ZERO: BorderSpacing = BorderSpacing {
        horizontal: Size::ZERO,
        vertical: Size::ZERO,
    };
}

impl<T: Copy> Sides<T> {
    pub fn all(value: T) -> Sides<T> {
        Sides {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub fn map<U>(self, change: impl Fn(T) -> U) -> Sides<U> {
        Sides {
            top: change(self.top),
            right: change(self.right),
            bottom: change(self.bottom),
            left: change(self.left),
        }
    }
}

impl Sides<Border> {
    fn of(widths: Sides<Size>, styles: Sides<BorderStyle>) -> Sides<Border> {
        let border = |width: Size, style: BorderStyle| Border {
            width: match style.is_drawn() {
                true => width,
                false => Size::ZERO,
            },
            style,
        };
        Sides {
            top: border(widths.top, styles.top),
            right: border(widths.right, styles.right),
            bottom: border(widths.bottom, styles.bottom),
            left: border(widths.left, styles.left),
        }
    }
}

impl Default for Style {
    fn default() -> Self {
        Style {
            is_italic: false,
            direction: Direction::LeftToRight,
            unicode_bidi: UnicodeBidi::Normal,
            text_align: TextAlign::Start,
            is_displayed: true,
            display: Display::Inline,
            float: Float::None,
            clear: Clear::None,
            is_visible: true,
            break_before: PageBreak::Auto,
            break_after: PageBreak::Auto,
            break_inside: PageBreak::Auto,
            orphans: LEAST_LINES_AT_PAGE_END,
            widows: LEAST_LINES_AT_PAGE_END,
            height: Length::Auto,
            width: Length::Auto,
            min_width: Length::ZERO,
            max_width: None,
            min_height: Length::ZERO,
            max_height: None,
            vertical_align: VerticalAlign::Baseline,
            font_size: ROOT_FONT_SIZE,
            line_height: LineHeight::Normal,
            font_families: FontFamilies::default(),
            white_space: WhiteSpace::Collapsed,
            text_indent: Length::ZERO,
            margin: Sides::all(Length::ZERO),
            padding: Sides::all(Length::ZERO),
            border: Sides::all(Border::NONE),
            border_spacing: BorderSpacing::ZERO,
            borders_collapse: false,
            has_background_colour: false,
            list_style_type: Some(CounterStyle::Disc),
            list_style_position: ListStylePosition::Outside,
            list_style_image: None,
            content: None,
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            backgrounds: Backgrounds::default(),
            quotes: None,
            code_around: None,
            is_in_title_or_cell: false,
            weight: NORMAL_WEIGHT,
            root_font_size: ROOT_FONT_SIZE,
        }
    }
}

impl Style {
    pub fn painted_pictures(&self) -> Vec<PaintedPicture> {
        self.backgrounds.painted_pictures()
    }

    pub fn quote_pairs(&self) -> &[QuotePair] {
        self.quotes.as_deref().unwrap_or(&INITIAL_QUOTES)
    }
}

impl RuleList {
    fn of(css_text: &str) -> RuleList {
        let mut list = RuleList::default();
        list.add(
            &Stylesheet {
                css_text: css_text.to_string(),
                ..Stylesheet::default()
            },
            &NoImports,
        );
        list
    }

    fn add(&mut self, stylesheet: &Stylesheet, imports: &dyn Imports) {
        let first_new = self.rules.len();
        read_stylesheet(stylesheet, imports, &mut self.rules, &mut self.font_faces);
        let with_pseudo_elements: Vec<usize> = self
            .rules
            .iter()
            .enumerate()
            .skip(first_new)
            .filter(|(_, rule)| has_pseudo_element(rule))
            .map(|(position, _)| position)
            .collect();
        self.with_pseudo_elements.extend(with_pseudo_elements);
    }

    fn rules_with_pseudo_elements(&self) -> impl Iterator<Item = &Rule> {
        self.with_pseudo_elements
            .iter()
            .filter_map(|position| self.rules.get(*position))
    }
}

impl Winners {
    fn offer(&mut self, origin: Origin, strength: Strength, declarations: &[Declaration]) {
        for declaration in declarations {
            let precedence = Precedence {
                is_important: declaration.is_important,
                origin,
                strength,
                offers_before: self.offers,
            };
            self.offers += 1;
            if self.precedence_of(declaration.property) < Some(precedence) {
                self.by_property[declaration.property.index()] =
                    Some((precedence, declaration.specified.clone()));
            }
        }
    }

    fn keep_only(&mut self, properties: &[Property]) {
        for (index, winner) in self.by_property.iter_mut().enumerate() {
            if !properties.iter().any(|property| property.index() == index) {
                *winner = None;
            }
        }
    }

    fn of(&self, property: Property) -> Option<Specified> {
        self.by_property[property.index()]
            .as_ref()
            .map(|(_, specified)| specified.clone())
    }

    fn precedence_of(&self, property: Property) -> Option<Precedence> {
        self.by_property[property.index()]
            .as_ref()
            .map(|(precedence, _)| *precedence)
    }
}

struct Computing<'a> {
    winners: &'a Winners,
    direction: Direction,
    parent_direction: Direction,
    font_size: Size,
    root_font_size: Size,
}

impl Computing<'_> {
    fn at_side<T>(&self, value: SideValue<T>, left_and_right: [T; 2]) -> T {
        let [start, end] = self.parent_direction.turned(left_and_right);
        match value {
            SideValue::Physical(value) => value,
            SideValue::InlineStart => start,
            SideValue::InlineEnd => end,
        }
    }

    fn length(&self, dimension: Dimension) -> Length {
        match dimension {
            Dimension::Pixels(pixels) => Length::Pixels(pixels),
            Dimension::Ems(ems) => (self.font_size * ems).into(),
            Dimension::Rems(rems) => (self.root_font_size * rems).into(),
            Dimension::Percent(percent) => Length::Percent(percent),
            Dimension::Auto => Length::Auto,
        }
    }

    fn size(&self, dimension: Dimension) -> Option<Size> {
        match dimension {
            Dimension::Pixels(pixels) => Some(Size::Pixels(pixels)),
            Dimension::Ems(ems) => Some(self.font_size * ems),
            Dimension::Rems(rems) => Some(self.root_font_size * rems),
            Dimension::Percent(percent) => Some(self.font_size * (percent / PERCENT)),
            Dimension::Auto => None,
        }
    }

    fn not_inherited_length(
        &self,
        property: Property,
        initial: Length,
        inherited: Length,
    ) -> Length {
        match self.winners.of(property) {
            Some(Specified::Dimension(dimension)) => self.length(dimension),
            Some(Specified::Inherit) => inherited,
            _ => initial,
        }
    }

    fn page_break(&self, property: Property, inherited: PageBreak) -> PageBreak {
        match self.winners.of(property) {
            Some(Specified::PageBreak(page_break)) => page_break,
            Some(Specified::Inherit) => inherited,
            _ => PageBreak::Auto,
        }
    }

    fn line_count(&self, property: Property, inherited: usize) -> usize {
        match self.winners.of(property) {
            Some(Specified::LineCount(count)) => count,
            Some(Specified::Initial) => LEAST_LINES_AT_PAGE_END,
            _ => inherited,
        }
    }

    fn least_length(&self, property: Property, inherited: Length) -> Length {
        match self.not_inherited_length(property, Length::ZERO, inherited) {
            Length::Auto => Length::ZERO,
            length => length,
        }
    }

    fn largest_length(&self, property: Property, inherited: Option<Length>) -> Option<Length> {
        match self.winners.of(property) {
            Some(Specified::Dimension(dimension)) => Some(self.length(dimension)),
            Some(Specified::Inherit) => inherited,
            _ => None,
        }
    }

    fn vertical_align(&self, inherited: VerticalAlign) -> VerticalAlign {
        match self.winners.of(Property::VerticalAlign) {
            Some(Specified::VerticalAlign(vertical_align)) => vertical_align,
            Some(Specified::Dimension(dimension)) => VerticalAlign::Raised(self.length(dimension)),
            Some(Specified::Inherit) => inherited,
            _ => VerticalAlign::Baseline,
        }
    }

    fn sides<T: Copy>(
        &self,
        properties: &properties::Sides,
        inherited: Sides<T>,
        value_of: impl Fn(Property, T) -> T,
    ) -> Sides<T> {
        let [logical_left, logical_right] = self
            .direction
            .turned([properties.inline_start, properties.inline_end]);
        let inherited_start_and_end = self
            .parent_direction
            .turned([inherited.left, inherited.right]);
        let [inherited_logical_left, inherited_logical_right] =
            self.direction.turned(inherited_start_and_end);
        let stronger = |physical: (Property, T), logical: (Property, T)| {
            let is_logical_stronger =
                self.winners.precedence_of(logical.0) > self.winners.precedence_of(physical.0);
            let (property, inherited) = match is_logical_stronger {
                true => logical,
                false => physical,
            };
            value_of(property, inherited)
        };
        Sides {
            top: value_of(properties.top, inherited.top),
            right: stronger(
                (properties.right, inherited.right),
                (logical_right, inherited_logical_right),
            ),
            bottom: value_of(properties.bottom, inherited.bottom),
            left: stronger(
                (properties.left, inherited.left),
                (logical_left, inherited_logical_left),
            ),
        }
    }

    fn space(&self, properties: &properties::Sides, inherited: Sides<Length>) -> Sides<Length> {
        self.sides(properties, inherited, |property, inherited| {
            self.not_inherited_length(property, Length::ZERO, inherited)
        })
    }

    fn border(&self, inherited: Sides<Border>) -> Sides<Border> {
        let width_of = |property: Property, inherited: Size| match self.winners.of(property) {
            Some(Specified::Dimension(dimension)) => self.size(dimension).unwrap_or(Size::ZERO),
            Some(Specified::Inherit) => inherited,
            _ => Size::Pixels(MEDIUM_BORDER),
        };
        let style_of = |property: Property, inherited: BorderStyle| match self.winners.of(property)
        {
            Some(Specified::BorderStyle(style)) => style,
            Some(Specified::Inherit) => inherited,
            _ => BorderStyle::None,
        };
        let inherited_widths = inherited.map(|border| border.width);
        let inherited_styles = inherited.map(|border| border.style);
        Sides::of(
            self.sides(&properties::BORDER_WIDTHS, inherited_widths, width_of),
            self.sides(&properties::BORDER_STYLES, inherited_styles, style_of),
        )
    }

    fn backgrounds(&self, inherited: &Backgrounds) -> Backgrounds {
        let area_lists = |property: Property, inherited: &[BoxArea]| {
            self.by_layer(property, inherited, |specified| match specified {
                Specified::BoxAreas(areas) => Some(areas),
                _ => None,
            })
        };
        let length = |dimension: Dimension| self.length(dimension);
        Backgrounds {
            images: self.by_layer(Property::BackgroundImage, &inherited.images, |specified| {
                match specified {
                    Specified::BackgroundImages(images) => Some(images),
                    _ => None,
                }
            }),
            positions: self.by_layer(
                Property::BackgroundPosition,
                &inherited.positions,
                |specified| match specified {
                    Specified::BackgroundPositions(positions) => Some(
                        positions
                            .into_iter()
                            .map(|position| position.map(length))
                            .collect(),
                    ),
                    _ => None,
                },
            ),
            sizes: self.by_layer(Property::BackgroundSize, &inherited.sizes, |specified| {
                match specified {
                    Specified::BackgroundSizes(sizes) => {
                        Some(sizes.into_iter().map(|size| size.map(length)).collect())
                    }
                    _ => None,
                }
            }),
            repeats: self.by_layer(
                Property::BackgroundRepeat,
                &inherited.repeats,
                |specified| match specified {
                    Specified::BackgroundRepeats(repeats) => Some(repeats),
                    _ => None,
                },
            ),
            origins: area_lists(Property::BackgroundOrigin, &inherited.origins),
            clips: area_lists(Property::BackgroundClip, &inherited.clips),
        }
    }

    fn by_layer<T: Clone>(
        &self,
        property: Property,
        inherited: &[T],
        read: impl Fn(Specified) -> Option<Vec<T>>,
    ) -> Vec<T> {
        match self.winners.of(property) {
            Some(Specified::Inherit) => inherited.to_vec(),
            Some(specified) => read(specified).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    fn border_spacing(&self, inherited: BorderSpacing) -> BorderSpacing {
        match self.winners.of(Property::BorderSpacing) {
            Some(Specified::BorderSpacing {
                horizontal,
                vertical,
            }) => BorderSpacing {
                horizontal: self.size(horizontal).unwrap_or(Size::ZERO),
                vertical: self.size(vertical).unwrap_or(Size::ZERO),
            },
            Some(Specified::Initial) => BorderSpacing::ZERO,
            _ => inherited,
        }
    }
}

impl Styles {
    pub fn with(default_style: DefaultStyle) -> Styles {
        Styles {
            default_style,
            ..Styles::default()
        }
    }

    pub fn add_stylesheet(&mut self, stylesheet: &Stylesheet, imports: &dyn Imports) {
        self.book_rules.add(stylesheet, imports);
    }

    pub fn font_faces(&self) -> &[FontFace] {
        &self.book_rules.font_faces
    }

    pub fn style_of<E: Element>(&self, element: &E, parent: &Style) -> Style {
        let winners = self.winners_on(element);
        computed_style(&winners, parent, element.parent().is_none())
            .with_code_ground(element.name())
            .with_code_font()
            .with_title_or_cell(element.name())
    }

    pub fn pseudo_element_style_of<E: Element>(
        &self,
        element: &E,
        pseudo_element: PseudoElement,
        parent: &Style,
    ) -> Option<Style> {
        let candidates = || {
            self.default_rules()
                .rules_with_pseudo_elements()
                .map(|rule| (Origin::Default, rule))
                .chain(
                    self.book_rules
                        .rules_with_pseudo_elements()
                        .map(|rule| (Origin::Book, rule)),
                )
        };
        let has_match = candidates().any(|(_, rule)| {
            rule.selectors
                .iter()
                .any(|selector| selector.matches(element, Some(pseudo_element)))
        });
        if !has_match {
            return None;
        }
        let mut winners = Winners::default();
        offer_matching_rules(&mut winners, element, Some(pseudo_element), candidates());
        if pseudo_element == PseudoElement::FirstLetter {
            winners.keep_only(&properties::FIRST_LETTER_PROPERTIES);
        }
        let style = computed_style(&winners, parent, false);
        let is_shown = match pseudo_element {
            PseudoElement::Before | PseudoElement::After => {
                style.is_displayed && style.content.is_some()
            }
            PseudoElement::FirstLetter => true,
        };
        is_shown.then_some(style)
    }

    fn default_rules(&self) -> &'static RuleList {
        match self.default_style {
            DefaultStyle::Html => &HTML_RULES,
            DefaultStyle::NavigationDocument => &NAVIGATION_DOCUMENT_RULES,
        }
    }

    fn winners_on<E: Element>(&self, element: &E) -> Winners {
        let mut winners = Winners::default();
        let default_rules = self.default_rules().rules.iter();
        offer_matching_rules(
            &mut winners,
            element,
            None,
            default_rules.map(|rule| (Origin::Default, rule)),
        );
        winners.offer(
            Origin::Book,
            Strength::Selector(Specificity::ZERO),
            &presentational_hints(element),
        );
        let book_rules = self.book_rules.rules.iter();
        offer_matching_rules(
            &mut winners,
            element,
            None,
            book_rules.map(|rule| (Origin::Book, rule)),
        );
        if let Some(style_attribute) = element.attribute("style") {
            winners.offer(
                Origin::Book,
                Strength::StyleAttribute,
                &declarations_of(style_attribute, &Referrer::Document),
            );
        }
        winners
    }
}

fn offer_matching_rules<'a, E: Element>(
    winners: &mut Winners,
    element: &E,
    pseudo_element: Option<PseudoElement>,
    rules: impl Iterator<Item = (Origin, &'a Rule)>,
) {
    for (origin, rule) in rules {
        let Some(specificity) = rule
            .selectors
            .iter()
            .filter(|selector| selector.matches(element, pseudo_element))
            .map(Selector::specificity)
            .max()
        else {
            continue;
        };
        winners.offer(origin, Strength::Selector(specificity), &rule.declarations);
    }
}

fn has_pseudo_element(rule: &Rule) -> bool {
    rule.selectors
        .iter()
        .any(|selector| selector.pseudo_element().is_some())
}

fn computed_style(winners: &Winners, parent: &Style, is_root: bool) -> Style {
    let parent_root_font_size = if is_root {
        ROOT_FONT_SIZE
    } else {
        parent.root_font_size
    };
    let font_size = match winners.of(Property::FontSize) {
        Some(Specified::FontSize(FontSizeValue::Dimension(dimension))) => match dimension {
            Dimension::Pixels(pixels) => Size::Pixels(pixels),
            Dimension::Ems(ems) => parent.font_size * ems,
            Dimension::Rems(rems) => parent_root_font_size * rems,
            Dimension::Percent(percent) => parent.font_size * (percent / PERCENT),
            Dimension::Auto => parent.font_size,
        },
        Some(Specified::FontSize(FontSizeValue::TextSizes(text_sizes))) => {
            Size::TextSizes(text_sizes)
        }
        Some(Specified::FontSize(FontSizeValue::Larger)) => {
            parent.font_size * RELATIVE_FONT_SIZE_STEP
        }
        Some(Specified::FontSize(FontSizeValue::Smaller)) => {
            parent.font_size * (1.0 / RELATIVE_FONT_SIZE_STEP)
        }
        Some(Specified::Initial) => ROOT_FONT_SIZE,
        _ => parent.font_size,
    };
    let root_font_size = if is_root {
        font_size
    } else {
        parent.root_font_size
    };
    let direction = match winners.of(Property::Direction) {
        Some(Specified::Direction(direction)) => direction,
        Some(Specified::Initial) => Direction::LeftToRight,
        _ => parent.direction,
    };
    let computing = Computing {
        winners,
        direction,
        parent_direction: parent.direction,
        font_size,
        root_font_size,
    };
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
        direction,
        unicode_bidi: match winners.of(Property::UnicodeBidi) {
            Some(Specified::UnicodeBidi(unicode_bidi)) => unicode_bidi,
            Some(Specified::Inherit) => parent.unicode_bidi,
            _ => UnicodeBidi::Normal,
        },
        text_align: match winners.of(Property::TextAlign) {
            Some(Specified::TextAlign(text_align)) => text_align,
            Some(Specified::MatchParent) if !is_root => TextAlign::matching_parent(parent),
            Some(Specified::MatchParent | Specified::Initial) => TextAlign::Start,
            _ => parent.text_align,
        },
        is_displayed: parent.is_displayed
            && !matches!(
                winners.of(Property::Display),
                Some(Specified::Display(None))
            ),
        display: match winners.of(Property::Display) {
            Some(Specified::Display(Some(display))) => display,
            Some(Specified::Inherit) => parent.display,
            _ => Display::Inline,
        },
        float: match winners.of(Property::Float) {
            Some(Specified::Float(float)) => computing.at_side(float, [Float::Left, Float::Right]),
            Some(Specified::Inherit) => parent.float,
            _ => Float::None,
        },
        clear: match winners.of(Property::Clear) {
            Some(Specified::Clear(clear)) => computing.at_side(clear, [Clear::Left, Clear::Right]),
            Some(Specified::Inherit) => parent.clear,
            _ => Clear::None,
        },
        is_visible: match winners.of(Property::Visibility) {
            Some(Specified::Visible(is_visible)) => is_visible,
            Some(Specified::Initial) => true,
            _ => parent.is_visible,
        },
        break_before: computing.page_break(Property::BreakBefore, parent.break_before),
        break_after: computing.page_break(Property::BreakAfter, parent.break_after),
        break_inside: computing.page_break(Property::BreakInside, parent.break_inside),
        orphans: computing.line_count(Property::Orphans, parent.orphans),
        widows: computing.line_count(Property::Widows, parent.widows),
        height: computing.not_inherited_length(Property::Height, Length::Auto, parent.height),
        width: computing.not_inherited_length(Property::Width, Length::Auto, parent.width),
        min_width: computing.least_length(Property::MinWidth, parent.min_width),
        max_width: computing.largest_length(Property::MaxWidth, parent.max_width),
        min_height: computing.least_length(Property::MinHeight, parent.min_height),
        max_height: computing.largest_length(Property::MaxHeight, parent.max_height),
        vertical_align: computing.vertical_align(parent.vertical_align),
        font_size,
        line_height: match winners.of(Property::LineHeight) {
            Some(Specified::LineHeight(LineHeightValue::Normal)) => LineHeight::Normal,
            Some(Specified::LineHeight(LineHeightValue::Factor(factor))) => {
                LineHeight::Factor(factor)
            }
            Some(Specified::LineHeight(LineHeightValue::Dimension(dimension))) => computing
                .size(dimension)
                .map_or(LineHeight::Normal, LineHeight::Size),
            Some(Specified::Initial) => LineHeight::Normal,
            _ => parent.line_height,
        },
        font_families: match winners.of(Property::FontFamily) {
            Some(Specified::FontFamilies(font_families)) => font_families,
            Some(Specified::Initial) => FontFamilies::default(),
            _ => parent.font_families.clone(),
        },
        white_space: match winners.of(Property::WhiteSpace) {
            Some(Specified::WhiteSpace(white_space)) => white_space,
            Some(Specified::Initial) => WhiteSpace::Collapsed,
            _ => parent.white_space,
        },
        text_indent: match winners.of(Property::TextIndent) {
            Some(Specified::Dimension(dimension)) => computing.length(dimension),
            Some(Specified::Initial) => Length::ZERO,
            _ => parent.text_indent,
        },
        margin: computing.space(&properties::MARGINS, parent.margin),
        padding: computing.space(&properties::PADDINGS, parent.padding),
        border: computing.border(parent.border),
        border_spacing: computing.border_spacing(parent.border_spacing),
        borders_collapse: match winners.of(Property::BorderCollapse) {
            Some(Specified::BordersCollapse(borders_collapse)) => borders_collapse,
            Some(Specified::Initial) => false,
            _ => parent.borders_collapse,
        },
        has_background_colour: match winners.of(Property::BackgroundColour) {
            Some(Specified::BackgroundColour(colour)) => colour == Colour::Visible,
            Some(Specified::Inherit) => parent.has_background_colour,
            _ => false,
        },
        backgrounds: computing.backgrounds(&parent.backgrounds),
        list_style_type: match winners.of(Property::ListStyleType) {
            Some(Specified::ListStyleType(counter_style)) => counter_style,
            Some(Specified::Initial) => Some(CounterStyle::Disc),
            _ => parent.list_style_type,
        },
        list_style_position: match winners.of(Property::ListStylePosition) {
            Some(Specified::ListStylePosition(position)) => position,
            Some(Specified::Initial) => ListStylePosition::Outside,
            _ => parent.list_style_position,
        },
        list_style_image: match winners.of(Property::ListStyleImage) {
            Some(Specified::ListStyleImage(image)) => image,
            Some(Specified::Initial) => None,
            _ => parent.list_style_image.clone(),
        },
        content: match winners.of(Property::Content) {
            Some(Specified::Content(content)) => content,
            Some(Specified::Inherit) => parent.content.clone(),
            _ => None,
        },
        counter_reset: match winners.of(Property::CounterReset) {
            Some(Specified::CounterChanges(changes)) => changes,
            Some(Specified::Inherit) => parent.counter_reset.clone(),
            _ => Vec::new(),
        },
        counter_increment: match winners.of(Property::CounterIncrement) {
            Some(Specified::CounterChanges(changes)) => changes,
            Some(Specified::Inherit) => parent.counter_increment.clone(),
            _ => Vec::new(),
        },
        quotes: match winners.of(Property::Quotes) {
            Some(Specified::Quotes(quotes)) => Some(quotes),
            Some(Specified::Initial) => None,
            _ => parent.quotes.clone(),
        },
        code_around: parent.code_around,
        is_in_title_or_cell: parent.is_in_title_or_cell,
        root_font_size,
    }
}

fn presentational_hints(element: &impl Element) -> Vec<Declaration> {
    let mut hints: Vec<Declaration> = align_attribute_declaration(element)
        .into_iter()
        .chain(valign_attribute_declaration(element))
        .chain(type_attribute_declaration(element))
        .chain(table_attributes::declarations_on(element))
        .collect();
    if ELEMENTS_WITH_SIZE_ATTRIBUTES.contains(&element.name()) {
        for (attribute, property) in SIZE_ATTRIBUTES {
            if let Some(dimension) = element.attribute(attribute).and_then(attribute_dimension) {
                hints.push(Declaration {
                    property,
                    specified: Specified::Dimension(dimension),
                    is_important: false,
                });
            }
        }
    }
    hints
}

fn align_attribute_declaration(element: &impl Element) -> Option<Declaration> {
    if !ELEMENTS_WITH_ALIGN_AND_VALIGN_ATTRIBUTES.contains(&element.name()) {
        return None;
    }
    let text_align = match element.attribute("align")?.to_ascii_lowercase().as_str() {
        "center" => TextAlign::Centre,
        "right" => TextAlign::Right,
        "left" => TextAlign::Left,
        "justify" => TextAlign::Justify,
        _ => return None,
    };
    Some(Declaration {
        property: Property::TextAlign,
        specified: Specified::TextAlign(text_align),
        is_important: false,
    })
}

fn valign_attribute_declaration(element: &impl Element) -> Option<Declaration> {
    if !ELEMENTS_WITH_ALIGN_AND_VALIGN_ATTRIBUTES.contains(&element.name()) {
        return None;
    }
    let vertical_align = match element.attribute("valign")?.to_ascii_lowercase().as_str() {
        "top" => VerticalAlign::Top,
        "middle" => VerticalAlign::Middle,
        "bottom" => VerticalAlign::Bottom,
        "baseline" => VerticalAlign::Baseline,
        _ => return None,
    };
    Some(Declaration {
        property: Property::VerticalAlign,
        specified: Specified::VerticalAlign(vertical_align),
        is_important: false,
    })
}

fn type_attribute_declaration(element: &impl Element) -> Option<Declaration> {
    let list_type = element.attribute("type")?;
    let numbered = || {
        NUMBERED_LIST_TYPES
            .iter()
            .find(|(name, _)| *name == list_type)
            .map(|(_, counter_style)| Some(*counter_style))
    };
    let bulleted = || {
        BULLETED_LIST_TYPES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(list_type))
            .map(|(_, counter_style)| *counter_style)
    };
    let counter_style = match element.name() {
        "ol" => numbered(),
        "ul" => bulleted(),
        "li" => numbered().or_else(bulleted),
        _ => None,
    }?;
    Some(Declaration {
        property: Property::ListStyleType,
        specified: Specified::ListStyleType(counter_style),
        is_important: false,
    })
}

fn bolder_than(parent_weight: u16) -> u16 {
    match parent_weight {
        0..350 => NORMAL_WEIGHT,
        350..550 => BOLD_WEIGHT,
        _ => HEAVIEST_NAMED_WEIGHT,
    }
}

fn lighter_than(parent_weight: u16) -> u16 {
    match parent_weight {
        0..LIGHTEST_NAMED_WEIGHT => parent_weight,
        LIGHTEST_NAMED_WEIGHT..550 => LIGHTEST_NAMED_WEIGHT,
        550..750 => NORMAL_WEIGHT,
        _ => BOLD_WEIGHT,
    }
}

#[cfg(test)]
mod tests;
