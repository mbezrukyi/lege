use content::{
    Block, Border, BorderStyle, Chapter, DecoratedRun, DecoratedRunIndex, FontWeight, Inline,
    Inside, Length, Picture, Pixels, Size, Span,
};

use super::chapter_of;

const THIN_SOLID: Border = Border {
    width: Size::Pixels(Pixels(1.0)),
    style: BorderStyle::Solid,
};

fn spans_in(block: &Block) -> Vec<&Span> {
    match &block.inside {
        Inside::Lines(inlines) => inlines
            .iter()
            .filter_map(|inline| match inline {
                Inline::Text(span) => Some(span),
                _ => None,
            })
            .collect(),
        Inside::Blocks(blocks) => blocks.iter().flat_map(spans_in).collect(),
        _ => Vec::new(),
    }
}

fn runs_by_text(chapter: &Chapter) -> Vec<(&str, Option<usize>)> {
    chapter
        .blocks
        .iter()
        .flat_map(spans_in)
        .map(|span| (span.text.as_str(), span.decorated_run.map(|run| run.0)))
        .collect()
}

fn borders_at_left_and_right(run: &DecoratedRun) -> (Border, Border) {
    let border = run.decoration.border;
    (border.left, border.right)
}

#[test]
fn words_name_run_that_shows_border_or_ground_around_them() {
    let chapter = chapter_of(
        "",
        "<p>Press <b style='border: 1px solid'>Bell <i style='background: red'>twice</i> now</b>.</p>",
    );
    assert_eq!(
        runs_by_text(&chapter),
        [
            ("Press ", None),
            ("Bell ", Some(0)),
            ("twice", Some(1)),
            (" now", Some(0)),
            (".", None),
        ]
    );
    let [bell, twice] = chapter.decorated_runs.as_slice() else {
        panic!("the chapter has no two decorated runs");
    };
    assert_eq!(borders_at_left_and_right(bell), (THIN_SOLID, THIN_SOLID));
    assert_eq!((bell.outer, bell.font.weight), (None, FontWeight::BOLD));
    assert_eq!(twice.outer, Some(DecoratedRunIndex(0)));
    assert!(twice.decoration.has_ground && twice.font.is_italic);
}

#[test]
fn run_with_space_at_its_sides_counts_though_it_shows_nothing() {
    let chapter = chapter_of(
        "",
        "<p><b style='padding-left: 3px'>a</b><b style='padding-top: 3px'>b</b><b>c</b></p>",
    );
    let runs: Vec<Option<DecoratedRunIndex>> = spans_in(&chapter.blocks[0])
        .iter()
        .map(|span| span.decorated_run)
        .collect();
    assert_eq!(runs, [Some(DecoratedRunIndex(0)), None]);
    assert_eq!(
        chapter.decorated_runs[0].padding.left,
        Length::Pixels(Pixels(3.0))
    );
}

#[test]
fn hidden_run_shows_no_border() {
    let chapter = chapter_of(
        "",
        "<p>a<b style='border: 1px solid; visibility: hidden'>b</b></p>",
    );
    assert!(chapter.decorated_runs.is_empty());
}

#[test]
fn run_is_open_where_block_inside_cuts_it() {
    let chapter = chapter_of(
        "",
        "<div><b style='border: 1px solid'>Before<p>Inside</p>after</b></div>",
    );
    assert_eq!(
        runs_by_text(&chapter),
        [("Before", Some(0)), ("Inside", None), ("after", Some(1))]
    );
    let sides: Vec<(Border, Border)> = chapter
        .decorated_runs
        .iter()
        .map(borders_at_left_and_right)
        .collect();
    assert_eq!(
        sides,
        [(THIN_SOLID, Border::NONE), (Border::NONE, THIN_SOLID)]
    );
}

#[test]
fn picture_in_line_keeps_border_around_it_and_block_picture_gives_it_to_its_block() {
    let picture_with = |display: &str| -> (Picture, Border) {
        let style = format!("display: {display}; border: 1px solid");
        let chapter = chapter_of(
            "",
            &format!("<div><img src='lighthouse.png' alt='' style='{style}'/></div>"),
        );
        let mut block = &chapter.blocks[0];
        while let Inside::Blocks(blocks) = &block.inside {
            block = &blocks[0];
        }
        let picture = match &block.inside {
            Inside::Picture(picture) => picture,
            Inside::Lines(inlines) => match &inlines[0] {
                Inline::Picture(picture) => picture,
                _ => panic!("the line starts with no picture"),
            },
            _ => panic!("the block holds no picture"),
        };
        (picture.clone(), block.style.decoration.border.top)
    };
    let (in_line, border_around_line) = picture_with("inline");
    assert_eq!(in_line.style.decoration.border.top, THIN_SOLID);
    assert_eq!(border_around_line, Border::NONE);
    let (in_block, border_around_block) = picture_with("block");
    assert_eq!(in_block.style.decoration.border.top, Border::NONE);
    assert_eq!(border_around_block, THIN_SOLID);
}

#[test]
fn ground_behind_whole_chapter_is_left_out() {
    let chapter = chapter_of(" style='background: white; border: 1px solid'", "<p>a</p>");
    let decoration = chapter.blocks[0].style.decoration;
    assert_eq!(decoration.border.top, THIN_SOLID);
    assert!(!decoration.has_ground);
}
