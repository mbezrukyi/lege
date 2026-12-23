use super::{Length, Sides, Style, style_of};

const INLINE_PADDING: Sides<Length> = Sides {
    top: Length::TextSizes(0.0),
    right: Length::TextSizes(0.2),
    bottom: Length::TextSizes(0.0),
    left: Length::TextSizes(0.2),
};
const BLOCK_PADDING: Sides<Length> = Sides {
    top: Length::TextSizes(0.6),
    right: Length::TextSizes(0.8),
    bottom: Length::TextSizes(0.6),
    left: Length::TextSizes(0.8),
};

fn has_no_ground(style: &Style) -> bool {
    !style.has_background_colour && style.padding == Sides::all(Length::ZERO)
}

#[test]
fn inline_code_has_ground_with_space_beside_it() {
    for tag in ["code", "kbd", "samp", "tt"] {
        let style = style_of("", &format!("<p><{tag} ask></{tag}></p>"));
        assert!(style.has_background_colour, "{tag}");
        assert_eq!(style.padding, INLINE_PADDING, "{tag}");
    }
}

#[test]
fn code_block_has_ground_with_space_on_every_side() {
    let style = style_of("", "<body><pre ask></pre></body>");
    assert!(style.has_background_colour);
    assert_eq!(style.padding, BLOCK_PADDING);
}

#[test]
fn code_shown_as_block_has_space_around_code_block() {
    let style = style_of("code { display: block }", "<body><code ask></code></body>");
    assert!(style.has_background_colour);
    assert_eq!(style.padding, BLOCK_PADDING);
}

#[test]
fn text_that_is_no_code_has_no_ground() {
    assert!(has_no_ground(&style_of("", "<p ask></p>")));
    assert!(has_no_ground(&style_of(
        "",
        "<p><code><b ask></b></code></p>"
    )));
}

#[test]
fn code_on_ground_around_it_gets_no_second_one() {
    for markup in [
        "<pre><code ask></code></pre>",
        "<pre><b><code ask></code></b></pre>",
        "<p><code><kbd ask></kbd></code></p>",
    ] {
        assert!(has_no_ground(&style_of("", markup)), "{markup}");
    }
}

#[test]
fn code_block_in_inline_code_keeps_its_ground() {
    let style = style_of("", "<body><code><pre ask></pre></code></body>");
    assert!(style.has_background_colour);
    assert_eq!(style.padding, BLOCK_PADDING);
}

#[test]
fn code_keeps_its_ground_when_book_clears_backgrounds() {
    let css_text = "pre, code { background: transparent; padding: 0 }";
    let block = style_of(css_text, "<body><pre ask></pre></body>");
    let inline = style_of(css_text, "<p><code ask></code></p>");
    assert!(block.has_background_colour && inline.has_background_colour);
    assert_eq!(block.padding, BLOCK_PADDING);
    assert_eq!(inline.padding, INLINE_PADDING);
}

#[test]
fn space_that_book_gives_code_stays() {
    let style = style_of(
        "pre { padding: 5px 0 5px 15px }",
        "<body><pre ask></pre></body>",
    );
    assert_eq!(
        style.padding,
        Sides {
            top: Length::Pixels(5.0),
            right: Length::TextSizes(0.8),
            bottom: Length::Pixels(5.0),
            left: Length::Pixels(15.0),
        }
    );
}

#[test]
fn preformatted_text_in_proportional_font_has_no_ground() {
    let css_text = "pre { font-family: \"Sea Sans\", sans-serif }";
    assert!(has_no_ground(&style_of(
        css_text,
        "<body><pre ask></pre></body>"
    )));
    assert!(style_of(css_text, "<body><pre><code ask></code></pre></body>").has_background_colour);
}

#[test]
fn code_block_in_font_with_no_generic_name_has_ground() {
    let style = style_of(
        "pre { font-family: \"Courier New\" }",
        "<body><pre ask></pre></body>",
    );
    assert!(style.has_background_colour);
}
