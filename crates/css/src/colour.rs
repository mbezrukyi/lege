const NAMES: &str = "
    aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
    brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan
    darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta
    darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen darkslateblue
    darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey
    dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray
    green greenyellow grey honeydew hotpink indianred indigo ivory khaki lavender lavenderblush
    lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen
    lightgrey lightpink lightsalmon lightseagreen lightskyblue lightslategray lightslategrey
    lightsteelblue lightyellow lime limegreen linen magenta maroon mediumaquamarine mediumblue
    mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen mediumturquoise
    mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy oldlace olive
    olivedrab orange orangered orchid palegoldenrod palegreen paleturquoise palevioletred
    papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red rosybrown royalblue
    saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue slateblue slategray
    slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet wheat white
    whitesmoke yellow yellowgreen
";
const SYSTEM_COLOURS: &str = "
    accentcolor accentcolortext activeborder activecaption activetext appworkspace background
    buttonborder buttonface buttonhighlight buttonshadow buttontext canvas canvastext captiontext
    field fieldtext graytext highlight highlighttext inactiveborder inactivecaption
    inactivecaptiontext infobackground infotext linktext mark marktext menu menutext scrollbar
    selecteditem selecteditemtext threeddarkshadow threedface threedhighlight threedlightshadow
    threedshadow visitedtext window windowframe windowtext
";
const FUNCTIONS: [&str; 10] = [
    "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color",
];
const TRANSPARENT: &str = "transparent";
const TEXT_COLOUR: &str = "currentcolor";
const HEX_SIGN: char = '#';
const ALPHA_SIGN: char = '/';
const ARGUMENT_SEPARATOR: char = ',';
const ARGUMENTS_BEFORE_ALPHA: usize = 3;
const PERCENT_SIGN: char = '%';
const NO_ALPHA: &str = "none";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Colour {
    Visible,
    Transparent,
}

impl Colour {
    pub(crate) fn written_as(word: &str) -> Option<Colour> {
        if let Some(digits) = word.strip_prefix(HEX_SIGN) {
            return from_hex_digits(digits);
        }
        if let Some((function, arguments)) = word
            .strip_suffix(')')
            .and_then(|start| start.split_once('('))
        {
            return FUNCTIONS
                .contains(&function)
                .then(|| with_alpha(alpha_among(arguments)));
        }
        if word == TRANSPARENT {
            return Some(Colour::Transparent);
        }
        let is_name = word == TEXT_COLOUR
            || [NAMES, SYSTEM_COLOURS]
                .iter()
                .any(|names| names.split_whitespace().any(|name| name == word));
        is_name.then_some(Colour::Visible)
    }
}

fn from_hex_digits(digits: &str) -> Option<Colour> {
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let alpha_digits = match digits.len() {
        3 | 6 => return Some(Colour::Visible),
        4 => &digits[3..],
        8 => &digits[6..],
        _ => return None,
    };
    Some(if alpha_digits.chars().all(|digit| digit == '0') {
        Colour::Transparent
    } else {
        Colour::Visible
    })
}

fn alpha_among(arguments: &str) -> Option<&str> {
    match arguments.split_once(ALPHA_SIGN) {
        Some((_, alpha)) => Some(alpha),
        None => arguments
            .split(ARGUMENT_SEPARATOR)
            .nth(ARGUMENTS_BEFORE_ALPHA),
    }
}

fn with_alpha(alpha: Option<&str>) -> Colour {
    let Some(alpha) = alpha.map(str::trim) else {
        return Colour::Visible;
    };
    let number = alpha.trim_end_matches(PERCENT_SIGN).parse::<f32>();
    if alpha == NO_ALPHA || number.is_ok_and(|number| number <= 0.0) {
        Colour::Transparent
    } else {
        Colour::Visible
    }
}

#[cfg(test)]
mod tests {
    use super::Colour;

    #[test]
    fn colour_is_known_in_every_way_css_writes_it() {
        for word in [
            "white",
            "rebeccapurple",
            "windowtext",
            "currentcolor",
            "#bbb",
            "#d1d3d4",
            "#d1d3d4ff",
            "rgb(209, 211, 212)",
            "rgb(82% 83% 83%)",
            "rgba(0, 0, 0, 0.1)",
            "hsl(200deg 3% 82% / 50%)",
            "oklch(0.8 0.01 230)",
        ] {
            assert_eq!(Colour::written_as(word), Some(Colour::Visible), "{word}");
        }
    }

    #[test]
    fn colour_with_no_opacity_is_transparent() {
        for word in [
            "transparent",
            "#fff0",
            "#d1d3d400",
            "rgba(255, 255, 255, 0)",
            "rgb(255 255 255 / 0%)",
            "hsl(0 0% 0% / none)",
        ] {
            assert_eq!(
                Colour::written_as(word),
                Some(Colour::Transparent),
                "{word}"
            );
        }
    }

    #[test]
    fn word_that_css_does_not_know_is_no_colour() {
        for word in [
            "none",
            "0",
            "",
            "#12",
            "#d1d3d",
            "#gggggg",
            "greyish",
            "url(paper.png)",
            "linear-gradient(red, blue)",
        ] {
            assert_eq!(Colour::written_as(word), None, "{word}");
        }
    }
}
