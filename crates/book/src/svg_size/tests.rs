use content::PictureSize;

use super::size_of_svg;

fn size_of(root: &str) -> Option<(u32, u32)> {
    size_of_svg(root.as_bytes()).map(|PictureSize { width, height }| (width, height))
}

#[test]
fn plain_numbers_are_the_size_with_or_without_px() {
    assert_eq!(
        size_of(
            "<?xml version=\"1.0\"?>\n<!-- a drawing -->\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"409px\" height=\"43\" viewBox=\"0 0 4090 439\"><path d=\"M0 0\"/></svg>"
        ),
        Some((409, 43))
    );
    assert_eq!(
        size_of("\u{feff}<svg width='204.481' height='20.5'/>"),
        Some((204, 21))
    );
}

#[test]
fn a_point_is_four_thirds_of_a_pixel() {
    assert_eq!(
        size_of("<svg width=\"403pt\" height=\"558pt\" viewBox=\"93 11 403 558\"/>"),
        Some((537, 744))
    );
}

#[test]
fn a_percent_takes_the_size_of_the_view_box() {
    assert_eq!(
        size_of("<svg width=\"100%\" height=\"100%\" viewBox=\"0 0 1571 2068\"/>"),
        Some((1571, 2068))
    );
    assert_eq!(
        size_of("<svg:svg xmlns:svg=\"http://www.w3.org/2000/svg\" viewBox=\"0,0,300.4,120\"/>"),
        Some((300, 120))
    );
}

#[test]
fn a_file_that_gives_no_size_has_none() {
    assert_eq!(size_of("<svg width=\"100%\" height=\"100%\"/>"), None);
    assert_eq!(size_of("<svg width=\"0\" height=\"40\"/>"), None);
    assert_eq!(size_of("<svg width=\"12cm\" height=\"40\"/>"), None);
    assert_eq!(size_of("<html width=\"30\" height=\"40\"/>"), None);
    assert_eq!(size_of("no markup"), None);
}
