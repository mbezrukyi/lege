use crate::Pixels;

pub(crate) fn column_widths(
    natural_widths: &[Pixels],
    narrowest_widths: &[Pixels],
    room: Pixels,
) -> Vec<Pixels> {
    let sum = |widths: &[Pixels]| widths.iter().fold(Pixels::ZERO, |sum, width| sum + *width);
    let natural_sum = sum(natural_widths);
    if natural_sum <= room {
        return natural_widths.to_vec();
    }
    let narrowest_sum = sum(narrowest_widths);
    if narrowest_sum >= room {
        return narrowest_widths
            .iter()
            .map(|narrowest| room * (*narrowest / narrowest_sum))
            .collect();
    }
    let share_of_the_stretch = (room - narrowest_sum) / (natural_sum - narrowest_sum);
    natural_widths
        .iter()
        .zip(narrowest_widths)
        .map(|(natural, narrowest)| *narrowest + (*natural - *narrowest) * share_of_the_stretch)
        .collect()
}

#[cfg(test)]
mod tests;
