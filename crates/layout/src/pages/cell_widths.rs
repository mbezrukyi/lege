use content::{Block, BlockStyle, CharacterCount, Inline, Inside, Shown, Table};

use super::table_grid::TableGrid;
use super::{Flow, Frame, Insets};
use crate::content_width::ContentWidth;
use crate::line_breaking::{LineWidths, segments_of};
use crate::table::column_widths;
use crate::{Pixels, TextStyle};

impl Flow<'_> {
    pub(super) fn column_widths_of(
        &self,
        table: &Table,
        grid: &TableGrid,
        frame: Frame,
    ) -> Vec<Pixels> {
        let narrowest_widths = self.widest_cells(table, grid, frame, ContentWidth::Narrowest);
        let natural_widths: Vec<Pixels> = self
            .widest_cells(table, grid, frame, ContentWidth::Natural)
            .into_iter()
            .zip(&narrowest_widths)
            .map(|(natural, narrowest)| natural.max(*narrowest))
            .collect();
        column_widths(
            &natural_widths,
            &narrowest_widths,
            (frame.width - grid.width_beside_cells()).max(Pixels::ZERO),
        )
    }

    fn widest_cells(
        &self,
        table: &Table,
        grid: &TableGrid,
        frame: Frame,
        content_width: ContentWidth,
    ) -> Vec<Pixels> {
        let widest_cell = Frame {
            width: (frame.width - grid.width_beside_cells()).max(Pixels::ZERO),
            percent_base: None,
            ..frame
        };
        let mut widths = vec![Pixels::ZERO; grid.column_count];
        for (row_index, row) in table.rows().enumerate() {
            for (column, (width, cell)) in widths.iter_mut().zip(&row.cells).enumerate() {
                let insets = grid.cell_insets(row_index, column);
                let frame = widest_cell.inside_cell(grid, row_index, column);
                let width_of_blocks = self.width_of_blocks(&cell.blocks, frame, content_width);
                *width = width.max(insets.left + width_of_blocks + insets.right);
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
        let insets_outside = insets.outside(&block.inside);
        let frame = self.frame_inside(style, &insets_outside, containing);
        let width_inside = match &block.inside {
            Inside::Blocks(blocks) => self.width_of_blocks(blocks, frame, content_width),
            Inside::Lines(inlines) => self.width_of_lines(inlines, style, frame, content_width),
            Inside::ListItem(item) => self.width_of_blocks(&item.blocks, frame, content_width),
            Inside::Table(table) => {
                self.width_of_table(table, style, &insets, frame, content_width)
            }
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
        (insets_outside.left() + width_inside + insets_outside.right()).max(Pixels::ZERO)
    }

    fn width_of_table(
        &self,
        table: &Table,
        style: &BlockStyle,
        insets: &Insets,
        frame: Frame,
        content_width: ContentWidth,
    ) -> Pixels {
        let grid = TableGrid::of(table, style.decoration, insets, frame.width, self.geometry);
        self.widest_cells(table, &grid, frame, content_width)
            .into_iter()
            .fold(grid.width_beside_cells(), |sum, width| sum + width)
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
            frame,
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
