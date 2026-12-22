use std::ops::Range;
use std::sync::Arc;

use content::CharacterCount;

use crate::links;
use crate::pages::{Lane, Line, LineKind, Page, Word};
use crate::{Measurer, Pixels, TextDirection, TextSizes, TextStyle, Tone};

const LEFT_ARROW: &str = "\u{2039}";
const RIGHT_ARROW: &str = "\u{203a}";
const ARROW_SIZE: TextSizes = TextSizes(4.0 / 3.0);
const GAP_BESIDE_ARROW: TextSizes = TextSizes(4.0 / 9.0);
const LEAST_SHOWN_WIDTH: Pixels = Pixels(0.5);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub left: Pixels,
    pub right: Pixels,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    table: Arc<WideTable>,
    cut: Cut,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub(crate) part: Part,
    sides: Range<Pixels>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WideTable {
    characters: Range<CharacterCount>,
    table_columns: Vec<Range<Pixels>>,
    space_between_columns: Pixels,
    left: Pixels,
    right: Pixels,
    offsets: Range<Pixels>,
    lane: Lane,
    text_size: Pixels,
    left_arrow: Word,
    right_arrow: Word,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scroll {
    ToTableColumnAtRight { times: usize },
    ToTableColumnAtLeft { times: usize },
    RightBy(Pixels),
    ToShow(Range<CharacterCount>),
}

#[derive(Debug, Clone, PartialEq)]
struct Position {
    table: Range<CharacterCount>,
    offset: TextSizes,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Positions(Vec<Position>);

struct Strip {
    sides: Range<Pixels>,
    text_direction: TextDirection,
}

impl Cut {
    pub(crate) const NOWHERE: Cut = Cut {
        left: Pixels(f32::NEG_INFINITY),
        right: Pixels(f32::INFINITY),
    };

    pub(crate) fn shows(self, left: Pixels) -> bool {
        self.left <= left && left < self.right
    }

    pub fn shown_part_of(self, (left, right): (Pixels, Pixels)) -> Option<(Pixels, Pixels)> {
        let is_shown = !self.is_at_left(right) && !self.is_at_right(left);
        is_shown.then(|| (left.max(self.left), right.min(self.right)))
    }

    fn shows_whole(self, strip: &Range<Pixels>) -> bool {
        self.left - LEAST_SHOWN_WIDTH <= strip.start && strip.end <= self.right + LEAST_SHOWN_WIDTH
    }

    pub(crate) fn is_at_left(self, edge: Pixels) -> bool {
        edge <= self.left + LEAST_SHOWN_WIDTH
    }

    pub(crate) fn is_at_right(self, edge: Pixels) -> bool {
        edge >= self.right - LEAST_SHOWN_WIDTH
    }
}

impl Part {
    pub(crate) fn cut(&self) -> Cut {
        self.cut
    }

    pub(crate) fn move_right(&mut self, distance: Pixels) {
        self.table = Arc::new(self.table.moved_right(distance));
    }

    fn is_of(&self, table: &Arc<WideTable>) -> bool {
        Arc::ptr_eq(&self.table, table) || self.table == *table
    }
}

impl Cell {
    pub fn is_shown_whole(&self) -> bool {
        self.part.cut.shows_whole(&self.sides)
    }

    pub(crate) fn move_right(&mut self, distance: Pixels) {
        self.part.move_right(distance);
        self.sides = moved_right(&self.sides, distance);
    }

    fn is_in(&self, table: &Arc<WideTable>) -> bool {
        self.part.is_of(table)
    }
}

impl WideTable {
    pub(crate) fn of(
        characters: Range<CharacterCount>,
        table_columns: Vec<Range<Pixels>>,
        space_between_columns: Pixels,
        shown_between: Range<Pixels>,
        lane: Lane,
        text_size: Pixels,
        measurer: &dyn Measurer,
    ) -> Option<Arc<WideTable>> {
        let table_left = filled(&table_columns).next()?.start;
        let table_right = filled(&table_columns).next_back()?.end;
        let offsets = (table_left - shown_between.start).min(Pixels::ZERO)
            ..(table_right - shown_between.end).max(Pixels::ZERO);
        if offsets.end - offsets.start <= LEAST_SHOWN_WIDTH {
            return None;
        }
        let arrow_style = TextStyle {
            tone: Tone::Grey,
            ..TextStyle::reading(text_size * ARROW_SIZE)
        };
        let arrow = |text: &str| Word {
            left: Pixels::ZERO,
            width: measurer.width_of(text, arrow_style),
            text: text.to_string(),
            style: arrow_style,
            characters_in_chapter: None,
        };
        Some(Arc::new(WideTable {
            characters,
            table_columns,
            space_between_columns,
            left: shown_between.start,
            right: shown_between.end,
            offsets,
            lane,
            text_size,
            left_arrow: arrow(LEFT_ARROW),
            right_arrow: arrow(RIGHT_ARROW),
        }))
    }

    fn moved_right(&self, distance: Pixels) -> WideTable {
        WideTable {
            table_columns: self
                .table_columns
                .iter()
                .map(|table_column| moved_right(table_column, distance))
                .collect(),
            left: self.left + distance,
            right: self.right + distance,
            lane: Lane {
                left: self.lane.left + distance,
                right: self.lane.right + distance,
            },
            ..self.clone()
        }
    }

    pub(crate) fn part(self: &Arc<WideTable>) -> Part {
        Part {
            table: self.clone(),
            cut: Cut::NOWHERE,
        }
    }

    pub(crate) fn cell(self: &Arc<WideTable>, columns: &Range<usize>) -> Cell {
        Cell {
            part: self.part(),
            sides: self.table_columns[columns.start].start..self.table_columns[columns.end - 1].end,
        }
    }

    pub(crate) fn offsets(&self) -> Range<Pixels> {
        self.offsets.clone()
    }

    fn within_offsets(&self, offset: Pixels) -> Pixels {
        offset.max(self.offsets.start).min(self.offsets.end)
    }

    fn room(&self) -> Pixels {
        self.right - self.left
    }

    fn cut_at(&self, offset: Pixels) -> Cut {
        let hides_left = offset > self.offsets.start + LEAST_SHOWN_WIDTH;
        let hides_right = offset < self.offsets.end - LEAST_SHOWN_WIDTH;
        Cut {
            left: match hides_left {
                true => self.left,
                false => Cut::NOWHERE.left,
            },
            right: match hides_right {
                true => self.right,
                false => Cut::NOWHERE.right,
            },
        }
    }

    fn offset_after(self: &Arc<WideTable>, scroll: &Scroll, offset: Pixels, page: &Page) -> Pixels {
        let offset_after = match scroll {
            Scroll::ToTableColumnAtRight { times } => repeated(*times, offset, |offset| {
                self.offset_at_table_column_at_right(offset)
            }),
            Scroll::ToTableColumnAtLeft { times } => repeated(*times, offset, |offset| {
                self.offset_at_table_column_at_left(offset)
            }),
            Scroll::RightBy(distance) => offset + *distance,
            Scroll::ToShow(characters) => self
                .strip_holding(characters, page)
                .map_or(offset, |strip| self.offset_that_shows(&strip, offset)),
        };
        self.within_offsets(offset_after)
    }

    fn offset_at_table_column_at_right(&self, offset: Pixels) -> Pixels {
        let table_column = filled(&self.table_columns)
            .find(|table_column| table_column.end - self.right > offset + LEAST_SHOWN_WIDTH);
        let Some(table_column) = table_column else {
            return offset;
        };
        let offset_at_its_left = table_column.start - self.left;
        let offset_at_its_right = table_column.end - self.right;
        let nearest = offset_at_its_right.min(offset_at_its_left);
        match nearest > offset + LEAST_SHOWN_WIDTH {
            true => nearest,
            false => offset_at_its_right.min(offset + self.room()),
        }
    }

    fn offset_at_table_column_at_left(&self, offset: Pixels) -> Pixels {
        let table_column = filled(&self.table_columns)
            .rfind(|table_column| table_column.start - self.left < offset - LEAST_SHOWN_WIDTH);
        let Some(table_column) = table_column else {
            return offset;
        };
        let offset_at_its_left = table_column.start - self.left;
        let offset_at_its_right = table_column.end - self.right;
        let nearest = offset_at_its_left.max(offset_at_its_right);
        match nearest < offset - LEAST_SHOWN_WIDTH {
            true => nearest,
            false => offset_at_its_left.max(offset - self.room()),
        }
    }

    fn offset_that_shows(&self, strip: &Strip, offset: Pixels) -> Pixels {
        let offset_at_its_left = strip.sides.start - self.left;
        let offset_at_its_right = strip.sides.end - self.right;
        let nearest = match strip.text_direction {
            TextDirection::LeftToRight => offset.max(offset_at_its_right).min(offset_at_its_left),
            TextDirection::RightToLeft => offset.min(offset_at_its_left).max(offset_at_its_right),
        };
        match (nearest - offset).0.abs() > LEAST_SHOWN_WIDTH.0 {
            true => nearest,
            false => offset,
        }
    }

    fn strip_holding(
        self: &Arc<WideTable>,
        characters: &Range<CharacterCount>,
        page: &Page,
    ) -> Option<Strip> {
        let (cell, strip) = page.lines.iter().find_map(|line| {
            let cell = line.wide_table_cell.as_ref()?;
            let strip = strip_in(line, characters)?;
            cell.is_in(self).then_some((cell, strip))
        })?;
        let sides = &cell.sides;
        let fits = sides.end - sides.start <= self.room() + LEAST_SHOWN_WIDTH;
        Some(match fits {
            true => Strip {
                sides: sides.clone(),
                ..strip
            },
            false => strip,
        })
    }

    fn scroll_to(self: &Arc<WideTable>, offset: Pixels, page: &mut Page) {
        let cut = self.cut_at(offset);
        for line in page.drawn_lines_mut() {
            let Some(cell) = cell_in(self, &mut line.wide_table_cell) else {
                continue;
            };
            cell.part.cut = cut;
            cell.sides = cell.sides.start - offset..cell.sides.end - offset;
            line.move_left(offset);
            line.lane = self.lane_after(line.lane, offset);
        }
        page.horizontal_rules.retain_mut(|horizontal_rule| {
            if cell_in(self, &mut horizontal_rule.wide_table_cell).is_none() {
                return true;
            }
            let left = horizontal_rule.left - offset;
            let shown_part = cut.shown_part_of((left, left + horizontal_rule.width));
            if let Some((left, right)) = shown_part {
                horizontal_rule.left = left;
                horizontal_rule.width = right - left;
            }
            shown_part.is_some()
        });
        page.grounds.retain_mut(|ground| {
            let part = ground.wide_table_part.as_mut();
            self.moves_and_shows(part, &mut ground.left, ground.width, offset)
        });
        page.borders.retain_mut(|border| {
            let part = border.wide_table_part.as_mut();
            self.moves_and_shows(part, &mut border.left, border.width, offset)
        });
        let arrows = self.arrows_beside(cut, page);
        page.lines.extend(arrows);
    }

    fn moves_and_shows(
        self: &Arc<WideTable>,
        part: Option<&mut Part>,
        left: &mut Pixels,
        width: Pixels,
        offset: Pixels,
    ) -> bool {
        let Some(part) = part.filter(|part| part.is_of(self)) else {
            return true;
        };
        let cut = self.cut_at(offset);
        *left = *left - offset;
        let right = *left + width;
        part.cut = match cut.shows_whole(&(*left..right)) {
            true => Cut::NOWHERE,
            false => cut,
        };
        cut.shown_part_of((*left, right)).is_some()
    }

    fn lane_after(&self, lane: Lane, offset: Pixels) -> Lane {
        let half_gap = self.space_between_columns / 2.0;
        let left = lane.left - offset;
        let right = lane.right - offset;
        let is_at_left = |edge: Pixels| edge <= self.left + half_gap + LEAST_SHOWN_WIDTH;
        let is_at_right = |edge: Pixels| edge >= self.right - half_gap - LEAST_SHOWN_WIDTH;
        if is_at_left(right) || is_at_right(left) {
            return Lane::NOWHERE;
        }
        Lane {
            left: match is_at_left(left) {
                true => self.lane.left,
                false => left,
            },
            right: match is_at_right(right) {
                true => self.lane.right,
                false => right,
            },
        }
    }

    fn arrows_beside(self: &Arc<WideTable>, cut: Cut, page: &Page) -> Option<Line> {
        let first_line = page
            .drawn_lines()
            .filter(|line| {
                line.wide_table_cell
                    .as_ref()
                    .is_some_and(|cell| cell.is_in(self))
            })
            .min_by(|one, other| one.baseline.0.total_cmp(&other.baseline.0))?;
        let past_signs = past_signs_beside(first_line, page);
        let gap = self.text_size * GAP_BESIDE_ARROW;
        let mut words = Vec::new();
        if cut.left > Cut::NOWHERE.left {
            words.push(Word {
                left: past_signs.left - gap - self.left_arrow.width,
                ..self.left_arrow.clone()
            });
        }
        if cut.right < Cut::NOWHERE.right {
            words.push(Word {
                left: past_signs.right + gap,
                ..self.right_arrow.clone()
            });
        }
        Some(Line {
            kind: LineKind::Wrapped,
            lane: self.lane,
            words,
            pictures: Vec::new(),
            wide_table_cell: None,
            ..*first_line
        })
    }
}

impl Positions {
    pub fn keep_those_on(&mut self, page: &Page) {
        self.0.retain(|position| {
            page.characters
                .iter()
                .any(|run| links::intersect(run, &position.table))
        });
    }

    pub fn scroll(&mut self, page: &Page, scroll: &Scroll) {
        for table in tables_on(page) {
            let offset = table.offset_after(scroll, self.offset_of(table), page);
            self.0.retain(|position| position.table != table.characters);
            if offset != Pixels::ZERO {
                self.0.push(Position {
                    table: table.characters.clone(),
                    offset: TextSizes(offset / table.text_size),
                });
            }
        }
    }

    pub fn scrolled(&self, page: &Page) -> Option<Page> {
        let tables = tables_on(page);
        if tables.is_empty() {
            return None;
        }
        let mut scrolled = page.clone();
        for table in tables {
            table.scroll_to(self.offset_of(table), &mut scrolled);
        }
        links::drop_hidden_links(&mut scrolled);
        Some(scrolled)
    }

    fn offset_of(&self, table: &WideTable) -> Pixels {
        self.0
            .iter()
            .find(|position| position.table == table.characters)
            .map_or(Pixels::ZERO, |position| {
                table.within_offsets(table.text_size * position.offset)
            })
    }
}

pub(crate) fn past_signs_beside(line: &Line, page: &Page) -> Cut {
    page.drawn_lines()
        .filter(|other| other.wide_table_cell.is_none() && other.holds_no_characters())
        .filter(|other| other.top < line.top + line.height && line.top < other.top + other.height)
        .flat_map(Line::word_and_picture_edges)
        .fold(line.cut(), |cut, (left, right)| Cut {
            left: cut.left.min(left),
            right: cut.right.max(right),
        })
}

fn moved_right(edges: &Range<Pixels>, distance: Pixels) -> Range<Pixels> {
    edges.start + distance..edges.end + distance
}

fn repeated(times: usize, offset: Pixels, step: impl Fn(Pixels) -> Pixels) -> Pixels {
    let mut offset = offset;
    for _ in 0..times {
        let after_step = step(offset);
        if after_step == offset {
            break;
        }
        offset = after_step;
    }
    offset
}

fn filled(table_columns: &[Range<Pixels>]) -> impl DoubleEndedIterator<Item = &Range<Pixels>> {
    table_columns
        .iter()
        .filter(|table_column| table_column.start < table_column.end)
}

fn tables_on(page: &Page) -> Vec<&Arc<WideTable>> {
    let line_cells = page.drawn_lines().map(|line| &line.wide_table_cell);
    let horizontal_rule_cells = page
        .horizontal_rules
        .iter()
        .map(|horizontal_rule| &horizontal_rule.wide_table_cell);
    let ground_parts = page.grounds.iter().map(|ground| &ground.wide_table_part);
    let border_parts = page.borders.iter().map(|border| &border.wide_table_part);
    let parts = line_cells
        .chain(horizontal_rule_cells)
        .flatten()
        .map(|cell| &cell.part)
        .chain(ground_parts.chain(border_parts).flatten());
    let mut tables: Vec<&Arc<WideTable>> = Vec::new();
    for part in parts {
        if !tables.iter().any(|table| part.is_of(table)) {
            tables.push(&part.table);
        }
    }
    tables
}

fn cell_in<'a>(table: &Arc<WideTable>, cell: &'a mut Option<Cell>) -> Option<&'a mut Cell> {
    cell.as_mut().filter(|cell| cell.is_in(table))
}

fn strip_in(line: &Line, characters: &Range<CharacterCount>) -> Option<Strip> {
    let words = line.words.iter().filter_map(|word| {
        let word_characters = word.characters_in_chapter.as_ref()?;
        links::intersect(word_characters, characters).then_some((
            word_characters.start,
            word.edges(),
            word.style.text_direction,
        ))
    });
    let pictures = line
        .pictures
        .iter()
        .filter(|picture| picture.is_among(characters))
        .filter_map(|picture| {
            let character = picture.character_in_chapter?;
            Some((character, picture.edges(), TextDirection::LeftToRight))
        });
    words
        .chain(pictures)
        .min_by_key(|(start, _, _)| *start)
        .map(|(_, (left, right), text_direction)| Strip {
            sides: left..right,
            text_direction,
        })
}

#[cfg(test)]
mod tests;
