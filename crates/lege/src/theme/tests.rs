use session::config::Colour;

use super::BorderShades;

#[test]
fn pressed_in_and_raised_borders_take_two_grey_shades_as_in_firefox() {
    let shades_of = |grey| {
        let BorderShades { shadowed, lit } = BorderShades::of(Colour::of(grey));
        (shadowed, lit)
    };
    let in_dark_theme = (Colour::of(0x60646b), Colour::of(0x9197a1));
    assert_eq!(shades_of(0x9197a1), in_dark_theme);
    let in_light_theme = (Colour::of(0x3e3a32), Colour::of(0x5e574b));
    assert_eq!(shades_of(0x5e574b), in_light_theme);
    let black_shades = (Colour::of(0x4c4c4c), Colour::of(0xb2b2b2));
    assert_eq!(shades_of(0x000000), black_shades);
}
