use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Widths {
    narrowest: Pixels,
    natural: Pixels,
}

impl Widths {
    pub(crate) fn between(narrowest: Pixels, natural: Pixels) -> Widths {
        Widths {
            narrowest,
            natural: natural.max(narrowest),
        }
    }

    pub(crate) fn max(self, other: Widths) -> Widths {
        Widths {
            narrowest: self.narrowest.max(other.narrowest),
            natural: self.natural.max(other.natural),
        }
    }

    pub(crate) fn wider_by(self, width: Pixels) -> Widths {
        Widths {
            narrowest: (self.narrowest + width).max(Pixels::ZERO),
            natural: (self.natural + width).max(Pixels::ZERO),
        }
    }

    pub(crate) fn sum(columns: &[Widths]) -> Widths {
        columns
            .iter()
            .fold(Widths::default(), |sum, column| Widths {
                narrowest: sum.narrowest + column.narrowest,
                natural: sum.natural + column.natural,
            })
    }
}

pub(crate) fn column_widths(columns: &[Widths], room: Pixels) -> Vec<Pixels> {
    let sum = Widths::sum(columns);
    if sum.natural <= room {
        return columns.iter().map(|column| column.natural).collect();
    }
    if sum.narrowest >= room {
        return columns.iter().map(|column| column.narrowest).collect();
    }
    let stretch_share = (room - sum.narrowest) / (sum.natural - sum.narrowest);
    columns
        .iter()
        .map(|column| column.narrowest + (column.natural - column.narrowest) * stretch_share)
        .collect()
}

pub(crate) fn widen_to_hold(columns: &mut [Widths], cell: Widths) {
    let narrowest = stretched(column_widths(columns, cell.narrowest), cell.narrowest);
    let natural = stretched(
        columns.iter().map(|column| column.natural).collect(),
        cell.natural,
    );
    for ((column, narrowest), natural) in columns.iter_mut().zip(narrowest).zip(natural) {
        *column = Widths { narrowest, natural };
    }
}

fn stretched(widths: Vec<Pixels>, needed: Pixels) -> Vec<Pixels> {
    let sum = widths.iter().fold(Pixels::ZERO, |sum, width| sum + *width);
    if sum >= needed {
        return widths;
    }
    let even_width = needed / widths.len() as f32;
    widths
        .into_iter()
        .map(|width| match sum > Pixels::ZERO {
            true => width * (needed / sum),
            false => even_width,
        })
        .collect()
}

#[cfg(test)]
mod tests;
