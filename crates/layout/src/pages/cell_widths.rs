use content::{Block, BlockStyle, CharacterCount, Clear, Inline, Inside, Shown, Table};

use super::table_grid::TableGrid;
use super::table_repeats::Repeats;
use super::{Flow, Frame, Insets};
use crate::content_width::ContentWidth;
use crate::line_breaking::{LineWidths, Words, segments_of};
use crate::picture_size::Lengths;
use crate::table::{Widths, column_widths, widen_to_hold};
use crate::{Pixels, TextStyle};

impl Flow<'_> {
    pub(super) fn column_widths_of(
        &self,
        table: &Table,
        grid: &TableGrid,
        frame: Frame,
    ) -> Vec<Pixels> {
        column_widths(
            &self.needed_column_widths_of(table, grid, frame),
            (frame.width - grid.width_beside_cells()).max(Pixels::ZERO),
        )
    }

    fn needed_column_widths_of(
        &self,
        table: &Table,
        grid: &TableGrid,
        frame: Frame,
    ) -> Vec<Widths> {
        let widest_cell = Frame {
            width: (frame.width - grid.width_beside_cells()).max(Pixels::ZERO),
            percent_base: None,
            ..frame
        };
        let mut widths = vec![Widths::default(); grid.column_count];
        let mut cells_over_columns = Vec::new();
        for (cell, grid_cell) in table.cells().zip(&grid.cells) {
            let insets = grid_cell.insets;
            let height_beside = Repeats::default().height_beside(&grid_cell.area.rows, grid);
            let frame = widest_cell.inside_cell(grid_cell, height_beside);
            let cell_widths = self
                .widest_of(&cell.blocks, frame)
                .wider_by(insets.left + insets.right);
            let columns = grid_cell.area.columns.clone();
            if columns.len() == 1 {
                widths[columns.start] = widths[columns.start].max(cell_widths);
            } else {
                cells_over_columns.push((columns, cell_widths));
            }
        }
        cells_over_columns.sort_by_key(|(columns, _)| columns.len());
        for (columns, cell_widths) in cells_over_columns {
            let gaps_inside = grid.gap_between_columns * (columns.len() - 1) as f32;
            widen_to_hold(&mut widths[columns], cell_widths.wider_by(-gaps_inside));
        }
        widths
    }

    fn widest_of(&self, blocks: &[Block], containing: Frame) -> Widths {
        let mut widest = Widths::default();
        let mut floated_width_so_far = Pixels::ZERO;
        for block in blocks {
            let widths = self.block_widths(block, containing);
            if block.style.clear != Clear::None {
                floated_width_so_far = Pixels::ZERO;
            }
            widest = widest.max(widths.beside(floated_width_so_far));
            if block.style.floated_at.is_some() {
                floated_width_so_far += widths.at(ContentWidth::Natural);
            }
        }
        widest
    }

    fn block_widths(&self, block: &Block, containing: Frame) -> Widths {
        let style = &block.style;
        let insets = self.insets_of(style, Pixels::ZERO);
        let insets_outside = insets.outside(&block.inside);
        let frame = match style.floated_at {
            Some(_) => self.frame_inside(style, &insets_outside, containing),
            None => self.frame_in_flow(block, &insets_outside, containing),
        };
        let keeps_its_width = style.floated_at.is_some()
            || self.look_of(style).is_visible() && !matches!(block.inside, Inside::Table(_));
        let widths_inside = match keeps_its_width {
            true => self.given_widths_inside(block, &insets, frame, containing),
            false => self.widths_inside(block, &insets, frame, containing),
        };
        widths_inside.wider_by(insets_outside.left() + insets_outside.right())
    }

    pub(super) fn floated_width(
        &self,
        block: &Block,
        insets: &Insets,
        containing: Frame,
    ) -> Pixels {
        let frame = Frame {
            percent_base: None,
            ..self.frame_inside(&block.style, &insets.outside(&block.inside), containing)
        };
        self.given_widths_inside(block, insets, frame, containing)
            .within(frame.width)
    }

    fn given_widths_inside(
        &self,
        block: &Block,
        insets: &Insets,
        frame: Frame,
        containing: Frame,
    ) -> Widths {
        let style = &block.style;
        let lengths = Lengths {
            text_size: self.geometry.text_size,
            percent_base: containing.percent_base,
        };
        let widths = match lengths.width(style.width) {
            Some(width) => Widths::between(width, width),
            None => self.widths_inside(block, insets, frame, containing),
        };
        let least = lengths.width(style.min_width).unwrap_or(Pixels::ZERO);
        let most = style
            .max_width
            .and_then(|max_width| lengths.width(max_width));
        widths.limited_to(least, most)
    }

    fn widths_inside(
        &self,
        block: &Block,
        insets: &Insets,
        frame: Frame,
        containing: Frame,
    ) -> Widths {
        let style = &block.style;
        match &block.inside {
            Inside::Blocks(blocks) => self.widest_of(blocks, frame),
            Inside::Lines(inlines) => {
                both_widths(|content_width| self.lines_width(inlines, style, frame, content_width))
            }
            Inside::ListItem(item) => self.widest_of(&item.blocks, frame),
            Inside::Table(table) => self.table_widths(table, style, insets, frame),
            Inside::Picture(picture) => {
                let around = insets.inside_margin();
                let frame = Frame {
                    percent_base: containing.percent_base,
                    ..frame.inside_picture_surround(around)
                };
                both_widths(|content_width| {
                    self.block_picture_width(picture, style, frame, content_width)
                })
                .wider_by(around.left + around.right)
            }
        }
    }

    fn table_widths(
        &self,
        table: &Table,
        style: &BlockStyle,
        insets: &Insets,
        frame: Frame,
    ) -> Widths {
        let grid = TableGrid::of(table, style, insets, frame.width, self.geometry);
        Widths::sum(&self.needed_column_widths_of(table, &grid, frame))
            .wider_by(grid.width_beside_cells())
    }

    fn lines_width(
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
        let segments = segments_of(
            inlines,
            CharacterCount(0),
            style.text_direction,
            style.text_direction_source,
        );
        segments
            .into_iter()
            .map(|segment| {
                let text_style = TextStyle {
                    text_direction: segment.text_direction,
                    ..lines_style.text_style
                };
                let Words { words, floated } = self.line_breaker.words_of(
                    &segment,
                    text_style,
                    picture_room,
                    lines_style.white_space,
                );
                let words_width = self.line_breaker.words_width(
                    &words,
                    std::mem::take(&mut indent),
                    space_width,
                    lines_style.white_space,
                    frame.width,
                    content_width,
                );
                let floated_widths = floated
                    .iter()
                    .map(|floated| self.block_widths(floated.block, frame).at(content_width));
                floated_widths.fold(words_width, |width, floated_width| match content_width {
                    ContentWidth::Natural => width + floated_width,
                    ContentWidth::Narrowest => width.max(floated_width),
                })
            })
            .fold(Pixels::ZERO, Pixels::max)
    }

    fn block_picture_width(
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
        self.block_picture_space(picture, block_style, frame, content_width)
            .map_or(Pixels::ZERO, |space| space.width)
    }
}

fn both_widths(width_at: impl Fn(ContentWidth) -> Pixels) -> Widths {
    Widths::between(
        width_at(ContentWidth::Narrowest),
        width_at(ContentWidth::Natural),
    )
}
