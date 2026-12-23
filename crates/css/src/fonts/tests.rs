use super::{FontFace, FontFamilies, GenericFamily};
use crate::Stylesheet;
use crate::cascade::{Referrer, Styles, Url};
use crate::stylesheet::NoImports;

const STYLESHEET_HREF: &str = "css/main.css";

fn families(written: &str) -> Option<(Vec<String>, Option<GenericFamily>)> {
    FontFamilies::read(written).map(|families| (families.names.to_vec(), families.generic))
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn font_faces(css_text: &str) -> Vec<FontFace> {
    let mut styles = Styles::default();
    let stylesheet = Stylesheet {
        href: STYLESHEET_HREF.to_string(),
        css_text: css_text.to_string(),
        media: String::new(),
    };
    styles.add_stylesheet(&stylesheet, &NoImports);
    styles.font_faces().to_vec()
}

fn url(href: &str) -> Url {
    Url {
        referrer: Referrer::Stylesheet(STYLESHEET_HREF.to_string()),
        href: href.to_string(),
    }
}

#[test]
fn names_keep_their_letters_and_stop_at_generic_name() {
    assert_eq!(
        families("\"Minion Pro\",  Sea   Gull , Monospace, Late"),
        Some((
            names(&["Minion Pro", "Sea Gull"]),
            Some(GenericFamily::Monospace)
        ))
    );
    assert_eq!(
        families("Georgia, 'serif', sans-serif"),
        Some((
            names(&["Georgia", "serif"]),
            Some(GenericFamily::Proportional)
        ))
    );
    assert_eq!(
        families("Courier New, Courier"),
        Some((names(&["Courier New", "Courier"]), None))
    );
}

#[test]
fn list_with_empty_or_malformed_name_is_invalid() {
    for written in ["", "Georgia,, serif", "Georgia, 12px", "Georgia,"] {
        assert_eq!(families(written), None, "{written:?}");
    }
}

#[test]
fn font_face_holds_its_descriptors() {
    let css_text =
        "@font-face { font-family: 'Sea Gull'; font-weight: 300 700; font-style: oblique;
        src: url(Old.eot); src: local('Gull'), url('Gull.woff2') format('woff2'), url(Gull.OTF);
        unicode-range: U+41-5A, u+4??, U+20AC }";
    assert_eq!(
        font_faces(css_text),
        [FontFace {
            family: "Sea Gull".to_string(),
            files: vec![url("Gull.woff2"), url("Gull.OTF")],
            weight: 300,
            is_italic: true,
            characters: Some(vec![0x41..=0x5a, 0x400..=0x4ff, 0x20ac..=0x20ac]),
        }]
    );
}

#[test]
fn font_format_may_follow_address_with_no_space() {
    let css_text = "@font-face{font-family:Gull;src:url(a.woff2)format('woff2'),url(b.otf)}";
    assert_eq!(
        font_faces(css_text)[0].files,
        [url("a.woff2"), url("b.otf")]
    );
}

#[test]
fn font_face_with_no_family_or_no_source_is_left_out() {
    let css_text = "@font-face { src: url(a.otf) } @font-face { font-family: Gull }
        @font-face { font-family: Tern; src: url(tern.otf) }";
    let faces = font_faces(css_text);
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].family, "Tern");
}

#[test]
fn font_face_counts_only_where_its_media_hold() {
    let face = "@font-face { font-family: Gull; src: url(gull.otf) }";
    assert_eq!(font_faces(&format!("@media print {{ {face} }}")).len(), 0);
    assert_eq!(font_faces(&format!("@media screen {{ {face} }}")).len(), 1);
}
