use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Direction {
    #[default]
    LeftToRight,
    RightToLeft,
}

const RIGHT_TO_LEFT_SCRIPTS: [RangeInclusive<char>; 5] = [
    '\u{590}'..='\u{8ff}',
    '\u{fb1d}'..='\u{fdff}',
    '\u{fe70}'..='\u{feff}',
    '\u{10800}'..='\u{10fff}',
    '\u{1e800}'..='\u{1efff}',
];

const LEFT_TO_RIGHT_BASE_LEVEL: usize = 0;
const RIGHT_TO_LEFT_BASE_LEVEL: usize = 1;

fn character_direction(character: char) -> Option<Direction> {
    if character.is_alphabetic() {
        let is_right_to_left = RIGHT_TO_LEFT_SCRIPTS
            .iter()
            .any(|script| script.contains(&character));
        return Some(if is_right_to_left {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
    }
    character.is_numeric().then_some(Direction::LeftToRight)
}

pub(crate) fn block_direction<'a>(texts: impl IntoIterator<Item = &'a str>) -> Direction {
    texts
        .into_iter()
        .flat_map(str::chars)
        .filter(|character| character.is_alphabetic())
        .find_map(character_direction)
        .unwrap_or_default()
}

pub(crate) fn word_direction(text: &str) -> Option<Direction> {
    let mut directions = text.chars().filter_map(character_direction);
    let first = directions.next()?;
    if first == Direction::RightToLeft || directions.any(|next| next == Direction::RightToLeft) {
        Some(Direction::RightToLeft)
    } else {
        Some(Direction::LeftToRight)
    }
}

pub(crate) fn order_from_left(words: &[Option<Direction>], base: Direction) -> Vec<usize> {
    let base_level = match base {
        Direction::LeftToRight => LEFT_TO_RIGHT_BASE_LEVEL,
        Direction::RightToLeft => RIGHT_TO_LEFT_BASE_LEVEL,
    };
    let levels: Vec<usize> = (0..words.len())
        .map(|index| {
            let direction = words[index].unwrap_or_else(|| {
                let before = words[..index].iter().rev().find_map(|word| *word);
                let after = words[index + 1..].iter().find_map(|word| *word);
                if before == after {
                    before.unwrap_or(base)
                } else {
                    base
                }
            });
            if direction == base {
                base_level
            } else {
                base_level + 1
            }
        })
        .collect();
    let mut order: Vec<usize> = (0..words.len()).collect();
    let highest_level = levels.iter().copied().max().unwrap_or(0);
    for level in (1..=highest_level).rev() {
        let mut index = 0;
        while index < order.len() {
            if levels[order[index]] < level {
                index += 1;
                continue;
            }
            let run_start = index;
            while index < order.len() && levels[order[index]] >= level {
                index += 1;
            }
            order[run_start..index].reverse();
        }
    }
    order
}

#[cfg(test)]
mod tests;
