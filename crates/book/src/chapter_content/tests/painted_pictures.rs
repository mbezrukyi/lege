use content::{
    Block, Decoration, EmptyBlock, Inline, Inside, Length, PaintedPicturesIndex, PaintedSize,
    Pixels, Repeat, TextSizes,
};

use super::{chapter_of, outline_of};

fn decorations_of(body: &str) -> Vec<Decoration> {
    chapter_of("", body)
        .blocks
        .iter()
        .map(|block| block.style.decoration)
        .collect()
}

fn empty_blocks_in(blocks: &[Block]) -> Vec<&EmptyBlock> {
    blocks
        .iter()
        .flat_map(|block| match &block.inside {
            Inside::Blocks(blocks) => empty_blocks_in(blocks),
            Inside::Lines(inlines) => inlines
                .iter()
                .filter_map(|inline| match inline {
                    Inline::EmptyBlock(block) => Some(&**block),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn block_names_pictures_that_book_paints_on_it() {
    let chapter = chapter_of(
        "",
        "<p style='background: url(lighthouse.png) no-repeat right 6px / 2em auto'>Bell</p>",
    );
    assert_eq!(
        chapter.blocks[0].style.decoration,
        Decoration {
            painted_pictures: Some(PaintedPicturesIndex(0)),
            ..Decoration::default()
        }
    );
    let [pictures] = chapter.painted_pictures.as_slice() else {
        panic!("the chapter has no single set of painted pictures");
    };
    let picture = &pictures[0];
    assert_eq!(picture.file.href.0, "lighthouse.png");
    assert_eq!(picture.position.horizontal.share_of_free_room, 1.0);
    assert_eq!(
        picture.position.vertical.distance,
        Length::Pixels(Pixels(6.0))
    );
    assert_eq!(
        picture.size,
        PaintedSize::Given {
            width: Length::TextSizes(TextSizes(2.0)),
            height: Length::Auto
        }
    );
    assert_eq!(picture.repeat.horizontal, Repeat::Once);
}

#[test]
fn boxes_with_same_picture_share_it() {
    let body = "<style>p { background-image: url(lighthouse.png) }</style>\
        <p>Bell</p><p>Buoy</p><p style='background-repeat: no-repeat'>Gull</p>";
    let indexes: Vec<Option<usize>> = decorations_of(body)
        .iter()
        .map(|decoration| decoration.painted_pictures.map(|index| index.0))
        .collect();
    assert_eq!(indexes, [Some(0), Some(0), Some(1)]);
}

#[test]
fn picture_with_no_file_is_dropped_and_others_stay() {
    let chapter = chapter_of(
        "",
        "<p style='background-image: url(missing.png)'>Bell</p>\
         <p style='background-image: url(missing.png), url(lighthouse.png)'>Buoy</p>",
    );
    assert_eq!(chapter.blocks[0].style.decoration, Decoration::default());
    assert_eq!(chapter.painted_pictures.len(), 1);
    assert_eq!(chapter.painted_pictures[0].len(), 1);
}

#[test]
fn hidden_box_paints_nothing() {
    assert_eq!(
        decorations_of("<p style='visibility: hidden; background: url(lighthouse.png)'>Bell</p>"),
        [Decoration::default()]
    );
}

#[test]
fn body_keeps_painted_picture_and_loses_ground() {
    let chapter = chapter_of(
        "",
        "<style>body { background: red url(lighthouse.png) }</style><p>Bell</p>",
    );
    let decoration = chapter.blocks[0].style.decoration;
    assert!(decoration.painted_pictures.is_some() && !decoration.has_ground);
}

#[test]
fn inline_block_with_no_words_is_empty_block_that_keeps_its_spaces() {
    let sign = "display: inline-block; background: url(lighthouse.png)";
    assert_eq!(
        outline_of(&format!(
            "<div>Ann<span style='{sign}'>&#160;</span> and \
             <span style='{sign}'><b> </b><audio controls='controls'/></span></div>\
             <div>Bo<span style='{sign}'>x</span></div>"
        )),
        "lines: Ann⟦isolated →: [empty Some(\"\\u{a0}\")]⟧ and ⟦isolated →: [empty None]⟧\n\
         lines: Bo⟦isolated →: x⟧\n"
    );
}

#[test]
fn empty_block_keeps_its_size_and_counts_its_spaces() {
    let chapter = chapter_of(
        "",
        "<p>Ann<span style='display: inline-block; width: 0.8em; height: 9px; \
         background: url(lighthouse.png)'>&#160;</span></p>",
    );
    let blocks = empty_blocks_in(&chapter.blocks);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].style.width, Length::TextSizes(TextSizes(0.8)));
    assert_eq!(blocks[0].style.height, Length::Pixels(Pixels(9.0)));
    assert_eq!(blocks[0].length().0, 1);
    assert_eq!(chapter.blocks[0].length().0, 4);
}

#[test]
fn inline_block_that_shows_nothing_of_its_own_stays_text() {
    assert_eq!(
        outline_of("<div>Ann<span style='display: inline-block'>&#160;</span>Bo</div>"),
        "lines: Ann⟦isolated →: \u{a0}⟧Bo\n"
    );
}

#[test]
fn added_inline_block_with_no_text_is_empty_block() {
    assert_eq!(
        outline_of(
            "<style>b::before { content: ''; display: inline-block; width: 1em; height: 1em; \
             background: url(lighthouse.png) }</style><div><b>Bell</b></div>"
        ),
        "lines: ⟦isolated →: [empty None]⟧Bell\n"
    );
}
