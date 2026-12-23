use std::ops::Range;
use std::sync::Arc;

use content::{DecoratedRun, DecoratedRunIndex, Inline, Sides};

use crate::decoration::{DecoratedPart, Look, Surround};
use crate::line_breaking::LineBreaker;
use crate::painting::{Area, Whole};
use crate::picture_size::Lengths;
use crate::{Pixels, TextDirection, TextStyle, Typeface};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredRun {
    index: DecoratedRunIndex,
    surround: Surround,
    text_direction: TextDirection,
    ascent: Pixels,
    descent: Pixels,
    outer: Option<Arc<MeasuredRun>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunEdge {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct RunsAround {
    pub(crate) before: Option<DecoratedRunIndex>,
    pub(crate) after: Option<DecoratedRunIndex>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunPart {
    pub(crate) sides: Range<Pixels>,
    pub(crate) runs_around: usize,
    run: Arc<MeasuredRun>,
    is_open_at_left: bool,
    is_open_at_right: bool,
}

pub(crate) struct RunsOnLine {
    runs: Vec<RunOnLine>,
}

struct RunOnLine {
    run: Arc<MeasuredRun>,
    places: Range<usize>,
    is_open_at_left: bool,
    is_open_at_right: bool,
}

pub(crate) struct OpenPart {
    run_on_line: usize,
    left: Pixels,
    is_open_at_left: bool,
}

impl MeasuredRun {
    pub(crate) fn chain(run: Option<&Arc<MeasuredRun>>) -> Vec<Arc<MeasuredRun>> {
        let mut chain: Vec<Arc<MeasuredRun>> = std::iter::successors(run, |run| run.outer.as_ref())
            .cloned()
            .collect();
        chain.reverse();
        chain
    }

    pub(crate) fn is_among(&self, runs: &[DecoratedRunIndex]) -> bool {
        runs.contains(&self.index)
    }

    pub(crate) fn is_same(&self, other: &MeasuredRun) -> bool {
        self.index == other.index
    }

    pub(crate) fn width_at(&self, edge: RunEdge) -> Pixels {
        let insets = self.surround.insets();
        match (edge, self.text_direction) {
            (RunEdge::Start, TextDirection::LeftToRight)
            | (RunEdge::End, TextDirection::RightToLeft) => insets.left,
            (RunEdge::End, TextDirection::LeftToRight)
            | (RunEdge::Start, TextDirection::RightToLeft) => insets.right,
        }
    }

    fn heights_from_baseline(&self) -> Range<Pixels> {
        let around = self.surround.inside_margin();
        -(self.ascent + around.top)..self.descent + around.bottom
    }
}

impl LineBreaker<'_> {
    pub(crate) fn measured_run(
        &self,
        index: Option<DecoratedRunIndex>,
        percent_base: Option<Pixels>,
        open: &[Arc<MeasuredRun>],
    ) -> Option<Arc<MeasuredRun>> {
        let index = index?;
        if let Some(run) = open.iter().find(|run| run.index == index) {
            return Some(run.clone());
        }
        let run = self.decorated_runs.get(index.0)?;
        let outer = self.measured_run(run.outer, percent_base, open);
        let metrics = self.measurer.font_metrics(self.style_of_run(run));
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base,
        };
        Some(Arc::new(MeasuredRun {
            index,
            surround: Surround::of(run.margin, run.padding, run.decoration, lengths),
            text_direction: run.text_direction,
            ascent: metrics.ascent,
            descent: metrics.descent,
            outer,
        }))
    }

    pub(crate) fn runs_holding(&self, index: Option<DecoratedRunIndex>) -> Vec<DecoratedRunIndex> {
        std::iter::successors(index, |index| self.decorated_runs.get(index.0)?.outer).collect()
    }

    fn style_of_run(&self, run: &DecoratedRun) -> TextStyle {
        TextStyle {
            is_italic: run.is_italic,
            is_bold: run.is_bold,
            text_direction: run.text_direction,
            typeface: match run.is_monospace {
                true => Typeface::Code,
                false => Typeface::Reading,
            },
            ..TextStyle::reading(self.pixels_of(run.size))
        }
    }
}

impl RunsOnLine {
    pub(crate) fn of<'a>(
        runs_by_place: impl Iterator<Item = Option<&'a Arc<MeasuredRun>>>,
        edges: &[(Arc<MeasuredRun>, RunEdge)],
    ) -> RunsOnLine {
        let has_edge = |run: &MeasuredRun, wanted: RunEdge| {
            edges
                .iter()
                .any(|(other, edge)| *edge == wanted && other.is_same(run))
        };
        let mut runs: Vec<RunOnLine> = Vec::new();
        let places_in_runs = runs_by_place
            .enumerate()
            .filter_map(|(place, innermost)| Some((place, innermost?)));
        for (place, innermost) in places_in_runs {
            for run in MeasuredRun::chain(Some(innermost)) {
                match runs.iter_mut().find(|known| known.run.is_same(&run)) {
                    Some(known) => known.places.end = place + 1,
                    None => {
                        let has_start = has_edge(&run, RunEdge::Start);
                        let has_end = has_edge(&run, RunEdge::End);
                        let (has_left, has_right) = match run.text_direction {
                            TextDirection::LeftToRight => (has_start, has_end),
                            TextDirection::RightToLeft => (has_end, has_start),
                        };
                        runs.push(RunOnLine {
                            run,
                            places: place..place + 1,
                            is_open_at_left: !has_left,
                            is_open_at_right: !has_right,
                        });
                    }
                }
            }
        }
        RunsOnLine { runs }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub(crate) fn go_to(
        &self,
        place: usize,
        innermost: Option<&Arc<MeasuredRun>>,
        open: &mut Vec<OpenPart>,
        pen: &mut Pixels,
    ) -> Vec<RunPart> {
        let chain = MeasuredRun::chain(innermost);
        let kept = open
            .iter()
            .zip(&chain)
            .take_while(|(part, run)| self.runs[part.run_on_line].run.is_same(run))
            .count();
        let closed = open
            .drain(kept..)
            .enumerate()
            .rev()
            .map(|(index, part)| self.closed(part, kept + index, place, pen))
            .collect();
        for run in &chain[kept..] {
            let known = self.runs.iter().position(|known| known.run.is_same(run));
            open.extend(known.map(|run_on_line| self.opened(run_on_line, place, pen)));
        }
        closed
    }

    fn opened(&self, run_on_line: usize, place: usize, pen: &mut Pixels) -> OpenPart {
        let RunOnLine {
            run,
            places,
            is_open_at_left,
            ..
        } = &self.runs[run_on_line];
        let is_open_at_left = *is_open_at_left || place > places.start;
        if !is_open_at_left {
            *pen += run.surround.margin.left;
        }
        let left = *pen;
        if !is_open_at_left {
            *pen += run.surround.inside_margin().left;
        }
        OpenPart {
            run_on_line,
            left,
            is_open_at_left,
        }
    }

    fn closed(
        &self,
        part: OpenPart,
        runs_around: usize,
        place: usize,
        pen: &mut Pixels,
    ) -> RunPart {
        let RunOnLine {
            run,
            places,
            is_open_at_right,
            ..
        } = &self.runs[part.run_on_line];
        let is_open_at_right = *is_open_at_right || place < places.end;
        if !is_open_at_right {
            *pen += run.surround.inside_margin().right;
        }
        let sides = part.left..*pen;
        if !is_open_at_right {
            *pen += run.surround.margin.right;
        }
        RunPart {
            sides,
            runs_around,
            run: run.clone(),
            is_open_at_left: part.is_open_at_left,
            is_open_at_right,
        }
    }
}

impl RunPart {
    pub(crate) fn look(&self) -> &Look {
        &self.run.surround.look
    }

    pub(crate) fn part_at(&self, baseline: Pixels) -> DecoratedPart<'static> {
        let heights = self.run.heights_from_baseline();
        let area = Area {
            sides: self.sides.clone(),
            heights: baseline + heights.start..baseline + heights.end,
        };
        DecoratedPart {
            cut_sides: Sides {
                right: self.is_open_at_right,
                left: self.is_open_at_left,
                ..Sides::all(false)
            },
            whole: Whole::PartsOnLines {
                run: self.run.index,
                text_direction: self.run.text_direction,
            },
            ..DecoratedPart::whole(area, self.run.surround.padding)
        }
    }
}

pub(crate) fn common_run(
    one: Option<&Arc<MeasuredRun>>,
    other: Option<&Arc<MeasuredRun>>,
) -> Option<Arc<MeasuredRun>> {
    let (one, other) = (
        MeasuredRun::chain(Some(one?)),
        MeasuredRun::chain(Some(other?)),
    );
    one.into_iter()
        .zip(&other)
        .take_while(|(one, other)| one.is_same(other))
        .last()
        .map(|(run, _)| run)
}

pub(crate) fn run_holding(inline: &Inline) -> Option<Option<DecoratedRunIndex>> {
    match inline {
        Inline::Text(span) | Inline::AddedText(span) => Some(span.decorated_run),
        Inline::Picture(picture) => Some(picture.decorated_run),
        Inline::EmptyBlock(block) => Some(block.decorated_run),
        Inline::Marker(_)
        | Inline::Floated(_)
        | Inline::LineBreak
        | Inline::RunStart(_)
        | Inline::RunEnd(_) => None,
    }
}
