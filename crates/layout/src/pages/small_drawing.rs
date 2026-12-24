use std::ops::Range;

use super::{Border, Corners, Fill, Ground, Lane, Line, Page, Picture};
use crate::Pixels;
use crate::painting::{Area, CopiesInRow, PictureCopies};

impl Page {
    pub fn small_drawing(&self, share: f32) -> Page {
        let mut page = Page {
            characters: Vec::new(),
            links: Vec::new(),
            ..self.clone()
        };
        for line in page.drawn_lines_mut() {
            shrink_line(line, share);
        }
        for ground in &mut page.grounds {
            shrink_ground(ground, share);
        }
        for border in &mut page.borders {
            shrink_border(border, share);
        }
        page
    }
}

fn shrink<const COUNT: usize>(lengths: [&mut Pixels; COUNT], share: f32) {
    for length in lengths {
        *length = *length * share;
    }
}

fn shrunk(edges: &Range<Pixels>, share: f32) -> Range<Pixels> {
    edges.start * share..edges.end * share
}

fn shrink_line(line: &mut Line, share: f32) {
    let Lane { left, right } = &mut line.lane;
    shrink(
        [
            &mut line.top,
            &mut line.height,
            &mut line.baseline,
            &mut line.text_top,
            &mut line.text_height,
            &mut line.text_size,
            left,
            right,
        ],
        share,
    );
    for word in &mut line.words {
        shrink(
            [&mut word.left, &mut word.width, &mut word.style.size],
            share,
        );
    }
    for picture in &mut line.pictures {
        let Picture {
            left,
            top,
            width,
            height,
            ..
        } = picture;
        shrink([left, top, width, height], share);
    }
    for ground in &mut line.grounds {
        shrink_ground(ground, share);
    }
    for border in &mut line.borders {
        shrink_border(border, share);
    }
    if let Some(cell) = &mut line.wide_table_cell {
        cell.part.shrink_cut(share);
    }
}

fn shrink_ground(ground: &mut Ground, share: f32) {
    let Ground {
        left,
        top,
        width,
        height,
        fill,
        wide_table_part,
    } = ground;
    shrink([left, top, width, height], share);
    if let Fill::Pictures(painting) = fill {
        for copies in &mut painting.copies {
            shrink_copies(copies, share);
        }
    }
    if let Some(part) = wide_table_part {
        part.shrink_cut(share);
    }
}

fn shrink_copies(copies: &mut PictureCopies, share: f32) {
    for CopiesInRow {
        start,
        length,
        step,
    } in [&mut copies.across, &mut copies.down]
    {
        shrink([start, length], share);
        *step = step.map(|step| step * share);
    }
    copies.shown = Area {
        sides: shrunk(&copies.shown.sides, share),
        heights: shrunk(&copies.shown.heights, share),
    };
}

fn shrink_border(border: &mut Border, share: f32) {
    let Border {
        left,
        top,
        width,
        height,
        corners: Corners { start, end },
        wide_table_part,
        ..
    } = border;
    shrink([left, top, width, height, start, end], share);
    if let Some(part) = wide_table_part {
        part.shrink_cut(share);
    }
}
