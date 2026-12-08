use super::wrapped_lines;

fn wrapped(code: &str, characters_on_a_line: usize) -> Vec<(usize, String)> {
    wrapped_lines(code, characters_on_a_line)
        .into_iter()
        .map(|line| (line.characters_before, line.text))
        .collect()
}

#[test]
fn the_line_breaks_and_the_indent_of_the_book_are_kept() {
    assert_eq!(
        wrapped("fn main() {\n    run();\n\n}", 40),
        vec![
            (0, "fn main() {".to_string()),
            (12, "    run();".to_string()),
            (23, String::new()),
            (24, "}".to_string()),
        ]
    );
}

#[test]
fn a_long_line_wraps_after_its_last_space_that_fits() {
    assert_eq!(
        wrapped("let harbour = lighthouse.keeper();", 16),
        vec![
            (0, "let harbour =".to_string()),
            (14, "lighthouse.keeper();".chars().take(16).collect()),
            (30, "r();".to_string()),
        ]
    );
}

#[test]
fn a_line_with_no_space_is_cut_at_the_width() {
    assert_eq!(
        wrapped("abcdefghij", 4),
        vec![
            (0, "abcd".to_string()),
            (4, "efgh".to_string()),
            (8, "ij".to_string()),
        ]
    );
}

#[test]
fn a_line_is_not_broken_inside_its_indent() {
    assert_eq!(
        wrapped("        abcdefghij", 10),
        vec![(0, "        ab".to_string()), (10, "cdefghij".to_string())]
    );
}
