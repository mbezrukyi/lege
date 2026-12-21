use content::{Block, BlockStyle, CharacterCount, Inline, Inside, Shown, Table};

use super::{Flow, Frame};
use crate::content_width::ContentWidth;
use crate::line_breaking::{LineWidths, segments_of};
use crate::table::column_widths;
use crate::{Pixels, TextStyle};

impl Flow<'_> {
    pub(super) fn column_widths_of(&self, table: &Table, room: Pixels) -> Vec<Pixels> {
        let narrowest_widths = self.widest_cells(table, room, ContentWidth::Narrowest);
        let natural_widths: Vec<Pixels> = self
            .widest_cells(table, room, ContentWidth::Natural)
            .into_iter()
            .zip(&narrowest_widths)
            .map(|(natural, narrowest)| natural.max(*narrowest))
            .collect();
        let gaps = self.gaps_between(natural_widths.len());
        column_widths(
            &natural_widths,
            &narrowest_widths,
            (room - gaps).max(Pixels::ZERO),
        )
    }

    fn gaps_between(&self, column_count: usize) -> Pixels {
        self.gap_between_columns() * column_count.saturating_sub(1) as f32
    }

    fn widest_cells(
        &self,
        table: &Table,
        room: Pixels,
        content_width: ContentWidth,
    ) -> Vec<Pixels> {
        let cell_frame = Frame {
            left: Pixels::ZERO,
            width: room,
            percent_base: None,
        };
        let column_count = table.rows.iter().map(|row| row.cells.len()).max();
        let mut widths = vec![Pixels::ZERO; column_count.unwrap_or(0)];
        for row in &table.rows {
            for (width, cell) in widths.iter_mut().zip(&row.cells) {
                *width = width.max(self.width_of_blocks(&cell.blocks, cell_frame, content_width));
            }
        }
        widths
    }

    fn width_of_blocks(
        &self,
        blocks: &[Block],
        containing: Frame,
        content_width: ContentWidth,
    ) -> Pixels {
        blocks
            .iter()
            .map(|block| self.width_of_block(block, containing, content_width))
            .fold(Pixels::ZERO, Pixels::max)
    }

    fn width_of_block(
        &self,
        block: &Block,
        containing: Frame,
        content_width: ContentWidth,
    ) -> Pixels {
        let style = &block.style;
        let insets = self.insets_of(style, Pixels::ZERO);
        let frame = self.frame_inside(style, &insets, containing);
        let width_inside = match &block.inside {
            Inside::Blocks(blocks) => self.width_of_blocks(blocks, frame, content_width),
            Inside::Lines(inlines) => self.width_of_lines(inlines, style, frame, content_width),
            Inside::ListItem(item) => self.width_of_blocks(&item.blocks, frame, content_width),
            Inside::Table(table) => self.width_of_table(table, frame.width, content_width),
            Inside::Picture(picture) => {
                let percent_base = containing.percent_base;
                self.width_of_block_picture(
                    picture,
                    style,
                    Frame {
                        percent_base,
                        ..frame
                    },
                    content_width,
                )
            }
        };
        (insets.left() + width_inside + insets.right()).max(Pixels::ZERO)
    }

    fn width_of_table(&self, table: &Table, room: Pixels, content_width: ContentWidth) -> Pixels {
        let widths = self.widest_cells(table, room, content_width);
        let gaps = self.gaps_between(widths.len());
        widths.into_iter().fold(gaps, |sum, width| sum + width)
    }

    fn width_of_lines(
        &self,
        inlines: &[Inline],
        style: &BlockStyle,
        frame: Frame,
        content_width: ContentWidth,
    ) -> Pixels {
        let lines_style = self.lines_style_of(style, Pixels::ZERO);
        let space_width = self
            .line_breaker
            .measurer
            .width_of(" ", lines_style.text_style);
        let picture_room = self.picture_room(
            LineWidths::all(frame.width),
            self.strut_of(lines_style.text_style, lines_style.line_height),
            frame.percent_base,
            content_width,
        );
        let mut indent = lines_style.first_line_indent;
        segments_of(inlines, CharacterCount(0))
            .into_iter()
            .map(|segment| {
                let words = self.line_breaker.words_of(
                    &segment.inlines,
                    lines_style.text_style,
                    segment.start,
                    picture_room,
                    lines_style.white_space,
                );
                self.line_breaker.width_of_words(
                    &words,
                    std::mem::take(&mut indent),
                    space_width,
                    lines_style.white_space,
                    frame.width,
                    content_width,
                )
            })
            .fold(Pixels::ZERO, Pixels::max)
    }

    fn width_of_block_picture(
        &self,
        picture: &content::Picture,
        style: &BlockStyle,
        frame: Frame,
        content_width: ContentWidth,
    ) -> Pixels {
        if let Shown::Words(description) = picture.shown() {
            let start = CharacterCount(0);
            return self
                .description_box_of(picture, description, style, frame, start, content_width)
                .width;
        }
        let block_style = TextStyle::reading(self.geometry.pixels_of(style.font_size));
        self.space_of_block_picture(picture, block_style, frame, content_width)
            .map_or(Pixels::ZERO, |space| space.width)
    }
}
