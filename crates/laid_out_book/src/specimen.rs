use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};

use content::{
    Block, BlockStyle, Chapter, CharacterCount, Font, FontSetting, Inline, Inside, LanguageTag,
    Length, LineHeight, PictureFile, Span, TextSizes, Typeface, WhiteSpace,
};
use layout::pages::{self, Column, Page};
use layout::painting::Area;
use layout::{LineHeights, Measurer, ParagraphAlignment, Pixels, TextStyle};

use crate::book_picture::BookPicture;
use crate::thread_measurer::{MeasurerSource, ThreadMeasurer};
use crate::{BookPage, PageSetup, Resources, Shared, SharedPage};

const LONGEST_TEXT: CharacterCount = CharacterCount(3000);
const NO_VERTICAL_MARGIN: LineHeights = LineHeights(0.0);
const BUILT_IN_LANGUAGE: &str = "en";
const BUILT_IN_INDENT: TextSizes = TextSizes(1.5);
const BUILT_IN_PARAGRAPHS: [&str; 3] = [
    "The keeper climbed the stairs at dusk, as on every evening, and lit the lamp before the first \
     star came out. Below, the fishing boats turned for home one after another, and their lanterns \
     drew a crooked line across the harbour.",
    "“You are late,” said the old woman at the window. She had counted the boats since noon, and \
     two were still missing.",
    "Nobody answered. The wind had gone round to the north, and somewhere beyond the breakwater a \
     bell rang, stopped, and rang again. The keeper trimmed the wick, wiped the salt from the glass \
     with a sleeve, and began to write down the weather, slowly and in a careful hand, as if the \
     whole coast were waiting to read it.",
];

const BUILT_IN_CODE: [&str; 7] = [
    "fn light(lamp: &Lamp) -> bool {",
    "    let oil = lamp.oil[0] - 10;",
    "    if oil >= 0 && !lamp.lit {",
    "        lamp.burn(\"O0 Il1\");",
    "    }",
    "    lamp.lit",
    "}",
];

pub struct Specimen {
    content: Chapter,
    code_typeface: Typeface,
    book_picture: Option<BookPicture>,
    measurer_source: MeasurerSource,
    calling_thread_measurer: Arc<Mutex<Option<ThreadMeasurer>>>,
}

#[derive(Default)]
struct AlignedLetters {
    characters: CharacterCount,
    justified: usize,
    uneven: usize,
}

impl Specimen {
    pub(crate) fn from_book(
        shared: Arc<Shared>,
        shown: &BookPage,
        calling_thread_measurer: Arc<Mutex<Option<ThreadMeasurer>>>,
    ) -> Specimen {
        let start = shown.page.start();
        let text_piece = shared
            .read(shown.chapter)
            .and_then(|chapter| chapter.text_piece(start..start + LONGEST_TEXT));
        let code_typeface = shared.chapters().code_typeface_nearest_to(shown.chapter);
        Specimen {
            content: text_piece.unwrap_or_else(built_in_content),
            code_typeface: code_typeface.unwrap_or(Typeface::CODE),
            measurer_source: shared.measurer_source.clone(),
            calling_thread_measurer,
            book_picture: Some(BookPicture::nearest_to(shown, shared)),
        }
    }

    pub fn built_in(resources: &Resources) -> Specimen {
        Specimen {
            content: built_in_content(),
            code_typeface: Typeface::CODE,
            book_picture: None,
            measurer_source: MeasurerSource {
                maker: resources.measurer_maker.clone(),
                book: None,
            },
            calling_thread_measurer: Arc::default(),
        }
    }

    pub fn laid_out_for(&self, setup: &PageSetup, widest: Pixels) -> SharedPage {
        self.page_from(setup, |measurer| {
            let page_column = window_column(setup, measurer);
            let column = Column {
                width: page_column.width.min(widest),
                ..page_column
            };
            lay_out_from_top(&self.content, setup, column, measurer)
        })
    }

    pub fn code_laid_out_for(&self, setup: &PageSetup) -> SharedPage {
        self.page_from(setup, |measurer| {
            let longest_line = BUILT_IN_CODE.map(|line| line.chars().count()).into_iter();
            let column = Column {
                width: setup.text_size * longest_line.max().unwrap_or_default() as f32,
                ..window_column(setup, measurer)
            };
            lay_out_from_top(&built_in_code(self.code_typeface), setup, column, measurer)
        })
    }

    pub fn window_page_for(&self, setup: &PageSetup) -> SharedPage {
        self.page_from(setup, |measurer| {
            let column = window_column(setup, measurer);
            first_page(&self.content, column, &setup.dimensions, measurer)
        })
    }

    pub fn text_area_for(&self, setup: &PageSetup) -> Option<Area> {
        self.measured(setup, |measurer| {
            pages::text_area(window_column(setup, measurer), &setup.dimensions)
        })
    }

    pub fn code_font(&self, setup: &PageSetup) -> Option<String> {
        let style = TextStyle {
            typeface: self.code_typeface,
            ..TextStyle::reading(setup.text_size)
        };
        let words = BUILT_IN_CODE
            .into_iter()
            .flat_map(str::split_ascii_whitespace);
        self.usual_font_of(words.map(|word| (word, style)), setup, FontSetting::Code)
    }

    pub fn usual_font_of<'a>(
        &self,
        words: impl Iterator<Item = (&'a str, TextStyle)>,
        setup: &PageSetup,
        setting: FontSetting,
    ) -> Option<String> {
        self.measured(setup, |measurer| {
            let mut character_counts: BTreeMap<String, usize> = BTreeMap::new();
            for (word, style) in words {
                if let Some(font) = measurer.font_name_of(word, style, setting) {
                    *character_counts.entry(font).or_default() += word.chars().count();
                }
            }
            character_counts
                .into_iter()
                .max_by_key(|(_, character_count)| *character_count)
                .map(|(font, _)| font)
        })
        .flatten()
    }

    pub fn picture(&self) -> Option<&PictureFile> {
        self.book_picture.as_ref()?.file()
    }

    pub fn alignment_in_book(&self, laid_out: &Page) -> ParagraphAlignment {
        let words = laid_out.lines.iter().flat_map(|line| &line.words);
        let text_end = words
            .filter_map(|word| Some(word.characters_in_chapter.as_ref()?.end))
            .max()
            .unwrap_or_default();
        let mut letters = AlignedLetters::default();
        letters.add_blocks(&self.content.blocks, text_end);
        match letters.justified > letters.uneven {
            true => ParagraphAlignment::Justified,
            false => ParagraphAlignment::Uneven,
        }
    }

    fn page_from(
        &self,
        setup: &PageSetup,
        lay_out: impl FnOnce(&dyn Measurer) -> Page,
    ) -> SharedPage {
        SharedPage::from(self.measured(setup, lay_out).unwrap_or_default())
    }

    fn measured<Measured>(
        &self,
        setup: &PageSetup,
        measure: impl FnOnce(&dyn Measurer) -> Measured,
    ) -> Option<Measured> {
        let mut thread_measurer = self
            .calling_thread_measurer
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let measured = catch_unwind(AssertUnwindSafe(|| {
            let measurer = self
                .measurer_source
                .measurer_for(&setup.font_families, &mut thread_measurer);
            measure(measurer)
        }));
        if measured.is_err() {
            *thread_measurer = None;
        }
        measured.ok()
    }
}

impl AlignedLetters {
    fn add_blocks(&mut self, blocks: &[Block], text_end: CharacterCount) {
        for block in blocks {
            match &block.inside {
                Inside::Blocks(blocks) => self.add_blocks(blocks, text_end),
                Inside::ListItem(item) => self.add_blocks(&item.blocks, text_end),
                Inside::Lines(_) | Inside::Table(_) | Inside::Picture(_) => {
                    self.add_block(block, text_end);
                }
            }
        }
    }

    fn add_block(&mut self, block: &Block, text_end: CharacterCount) {
        let start = self.characters;
        self.characters += block.length();
        let letters = self.characters.min(text_end).0.saturating_sub(start.0);
        let style = &block.style;
        let in_book = ParagraphAlignment::in_book(style.alignment, style.text_direction);
        match in_book.filter(|_| style.is_paragraph) {
            Some(ParagraphAlignment::Justified) => self.justified += letters,
            Some(ParagraphAlignment::Uneven) => self.uneven += letters,
            None => {}
        }
    }
}

fn window_column(setup: &PageSetup, measurer: &dyn Measurer) -> Column {
    pages::window_column(
        setup.dimensions.window_width,
        setup.text_size,
        setup.column_width,
        measurer,
    )
}

fn first_page(
    content: &Chapter,
    column: Column,
    dimensions: &pages::Dimensions,
    measurer: &dyn Measurer,
) -> Page {
    pages::lay_out(content, column, dimensions, measurer)
        .into_iter()
        .next()
        .unwrap_or_default()
}

fn lay_out_from_top(
    content: &Chapter,
    setup: &PageSetup,
    column: Column,
    measurer: &dyn Measurer,
) -> Page {
    let dimensions = pages::Dimensions {
        window_width: column.width,
        vertical_margin: NO_VERTICAL_MARGIN,
        ..setup.dimensions
    };
    let page = first_page(content, column, &dimensions, measurer);
    let text_top = page
        .lines
        .iter()
        .map(|line| line.top)
        .reduce(Pixels::min)
        .unwrap_or(Pixels::ZERO);
    page.moved_by(Pixels::ZERO, -text_top)
}

fn text_in(font: Font, words: &str) -> Inline {
    Inline::Text(Span {
        text: words.to_string(),
        font,
        line_height: LineHeight::default(),
        link: None,
        decorated_run: None,
    })
}

fn built_in_code(typeface: Typeface) -> Chapter {
    let font = Font {
        typeface,
        ..Font::default()
    };
    let mut inlines = Vec::new();
    for line in BUILT_IN_CODE {
        inlines.push(text_in(font, line));
        inlines.push(Inline::LineBreak);
    }
    Chapter {
        blocks: vec![Block {
            style: BlockStyle {
                font,
                is_paragraph: false,
                white_space: WhiteSpace::Kept,
                ..BlockStyle::default()
            },
            inside: Inside::Lines(inlines),
        }],
        ..Chapter::default()
    }
}

fn built_in_content() -> Chapter {
    let paragraph = |(index, words): (usize, &str)| Block {
        style: BlockStyle {
            text_indent: match index {
                0 => Length::ZERO,
                _ => Length::TextSizes(BUILT_IN_INDENT),
            },
            ..BlockStyle::default()
        },
        inside: Inside::Lines(vec![text_in(Font::default(), words)]),
    };
    Chapter {
        language: Some(LanguageTag(BUILT_IN_LANGUAGE.to_string())),
        blocks: BUILT_IN_PARAGRAPHS
            .into_iter()
            .enumerate()
            .map(paragraph)
            .collect(),
        ..Chapter::default()
    }
}
