use std::ops::Range;
use std::sync::Arc;

use content::CharacterCount;

use crate::links;
use crate::pages::{Lane, Line, LineKind, Page, Word};
use crate::{Measurer, Pixels, TextSizes, TextStyle, Tone};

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
    table_column: Range<Pixels>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct WideTable {
    characters: Range<CharacterCount>,
    table_columns: Vec<Range<Pixels>>,
    space_between_columns: Pixels,
    left: Pixels,
    right: Pixels,
    lane: Lane,
    text_size: Pixels,
    left_arrow: Word,
    right_arrow: Word,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scroll {
    ToNextTableColumn { times: usize },
    ToPreviousTableColumn { times: usize },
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

    fn is_of(&self, table: &Arc<WideTable>) -> bool {
        Arc::ptr_eq(&self.table, table)
    }
}

impl Cell {
    pub fn does_table_column_show_whole(&self) -> bool {
        self.part.cut.shows_whole(&self.table_column)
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
        let table_right = filled(&table_columns).next_back()?.end;
        if table_right <= shown_between.end + LEAST_SHOWN_WIDTH {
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
            lane,
            text_size,
            left_arrow: arrow(LEFT_ARROW),
            right_arrow: arrow(RIGHT_ARROW),
        }))
    }

    pub(crate) fn part(self: &Arc<WideTable>) -> Part {
        Part {
            table: self.clone(),
            cut: Cut::NOWHERE,
        }
    }

    pub(crate) fn cell(self: &Arc<WideTable>, table_column: usize) -> Cell {
        Cell {
            part: self.part(),
            table_column: self.table_columns[table_column].clone(),
        }
    }

    pub(crate) fn greatest_offset(&self) -> Pixels {
        filled(&self.table_columns)
            .next_back()
            .map_or(Pixels::ZERO, |last| last.end - self.right)
    }

    fn room(&self) -> Pixels {
        self.right - self.left
    }

    fn cut_at(&self, offset: Pixels) -> Cut {
        let hides_left = filled(&self.table_columns)
            .any(|table_column| table_column.start < self.left + offset - LEAST_SHOWN_WIDTH);
        let hides_right = offset < self.greatest_offset() - LEAST_SHOWN_WIDTH;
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
            Scroll::ToNextTableColumn { times } => repeated(*times, offset, |offset| {
                self.offset_at_next_table_column(offset)
            }),
            Scroll::ToPreviousTableColumn { times } => repeated(*times, offset, |offset| {
                self.offset_at_previous_table_column(offset)
            }),
            Scroll::RightBy(distance) => offset + *distance,
            Scroll::ToShow(characters) => self
                .strip_holding(characters, page)
                .map_or(offset, |strip| self.offset_that_shows(&strip, offset)),
        };
        offset_after.max(Pixels::ZERO).min(self.greatest_offset())
    }

    fn offset_at_next_table_column(&self, offset: Pixels) -> Pixels {
        let next = filled(&self.table_columns)
            .find(|table_column| table_column.end - self.right > offset + LEAST_SHOWN_WIDTH);
        let Some(next) = next else {
            return offset;
        };
        let offset_at_its_start = next.start - self.left;
        let offset_at_its_end = next.end - self.right;
        let nearest = offset_at_its_end.min(offset_at_its_start);
        match nearest > offset + LEAST_SHOWN_WIDTH {
            true => nearest,
            false => offset_at_its_end.min(offset + self.room()),
        }
    }

    fn offset_at_previous_table_column(&self, offset: Pixels) -> Pixels {
        let previous = filled(&self.table_columns)
            .rfind(|table_column| table_column.start - self.left < offset - LEAST_SHOWN_WIDTH);
        let Some(previous) = previous else {
            return Pixels::ZERO;
        };
        let offset_at_its_start = previous.start - self.left;
        let offset_at_its_end = previous.end - self.right;
        let nearest = offset_at_its_start.max(offset_at_its_end);
        match nearest < offset - LEAST_SHOWN_WIDTH {
            true => nearest,
            false => offset_at_its_start.max(offset - self.room()),
        }
    }

    fn offset_that_shows(&self, strip: &Range<Pixels>, offset: Pixels) -> Pixels {
        let offset_at_its_start = strip.start - self.left;
        let offset_at_its_end = strip.end - self.right;
        if offset_at_its_start < offset - LEAST_SHOWN_WIDTH {
            offset_at_its_start
        } else if offset_at_its_end > offset + LEAST_SHOWN_WIDTH {
            offset_at_its_end.min(offset_at_its_start)
        } else {
            offset
        }
    }

    fn strip_holding(
        self: &Arc<WideTable>,
        characters: &Range<CharacterCount>,
        page: &Page,
    ) -> Option<Range<Pixels>> {
        let (cell, strip) = page.lines.iter().find_map(|line| {
            let cell = line.wide_table_cell.as_ref()?;
            let strip = strip_in(line, characters)?;
            cell.is_in(self).then_some((cell, strip))
        })?;
        let table_column = &cell.table_column;
        let fits = table_column.end - table_column.start <= self.room() + LEAST_SHOWN_WIDTH;
        Some(match fits {
            true => table_column.clone(),
            false => strip,
        })
    }

    fn scroll_to(self: &Arc<WideTable>, offset: Pixels, page: &mut Page) {
        let cut = self.cut_at(offset);
        for line in &mut page.lines {
            let Some(cell) = cell_in(self, &mut line.wide_table_cell) else {
                continue;
            };
            cell.part.cut = cut;
            cell.table_column = cell.table_column.start - offset..cell.table_column.end - offset;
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
            .lines
            .iter()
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
            if offset > Pixels::ZERO {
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
                (table.text_size * position.offset).min(table.greatest_offset())
            })
    }
}

pub(crate) fn past_signs_beside(line: &Line, page: &Page) -> Cut {
    page.lines
        .iter()
        .filter(|other| other.wide_table_cell.is_none() && other.holds_no_characters())
        .filter(|other| other.top < line.top + line.height && line.top < other.top + other.height)
        .flat_map(Line::edges_of_what_it_holds)
        .fold(line.cut(), |cut, (left, right)| Cut {
            left: cut.left.min(left),
            right: cut.right.max(right),
        })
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
    let cells_of_lines = page.lines.iter().map(|line| &line.wide_table_cell);
    let cells_of_horizontal_rules = page
        .horizontal_rules
        .iter()
        .map(|horizontal_rule| &horizontal_rule.wide_table_cell);
    let parts_of_grounds = page.grounds.iter().map(|ground| &ground.wide_table_part);
    let parts_of_borders = page.borders.iter().map(|border| &border.wide_table_part);
    let parts = cells_of_lines
        .chain(cells_of_horizontal_rules)
        .flatten()
        .map(|cell| &cell.part)
        .chain(parts_of_grounds.chain(parts_of_borders).flatten());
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

fn strip_in(line: &Line, characters: &Range<CharacterCount>) -> Option<Range<Pixels>> {
    let words = line.words.iter().filter_map(|word| {
        let word_characters = word.characters_in_chapter.as_ref()?;
        links::intersect(word_characters, characters).then_some((
            word_characters.start,
            word.left,
            word.width,
        ))
    });
    let pictures = line
        .pictures
        .iter()
        .filter(|picture| picture.is_among(characters))
        .filter_map(|picture| Some((picture.character_in_chapter?, picture.left, picture.width)));
    words
        .chain(pictures)
        .min_by_key(|(start, _, _)| *start)
        .map(|(_, left, width)| left..left + width)
}

#[cfg(test)]
mod tests;
