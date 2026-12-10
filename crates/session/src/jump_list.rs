use content::Place;

const MOST_ENTRIES: usize = 100;

#[derive(Debug, Default)]
pub(crate) struct JumpList {
    places_to_go_back_to: Vec<Place>,
    places_to_go_forward_to: Vec<Place>,
    place_before_the_last_jump: Option<Place>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StepCount(pub(crate) usize);

impl JumpList {
    pub(crate) fn leave(&mut self, place: Place) {
        self.places_to_go_forward_to.clear();
        add_as_newest(&mut self.places_to_go_back_to, place);
        if self.places_to_go_back_to.len() > MOST_ENTRIES {
            self.places_to_go_back_to.remove(0);
        }
        self.place_before_the_last_jump = Some(place);
    }

    pub(crate) fn go_back(&mut self, from: Place, steps: StepCount) -> Option<Place> {
        let reached = walk(
            &mut self.places_to_go_back_to,
            &mut self.places_to_go_forward_to,
            from,
            steps,
        )?;
        self.place_before_the_last_jump = Some(from);
        Some(reached)
    }

    pub(crate) fn go_forward(&mut self, from: Place, steps: StepCount) -> Option<Place> {
        let reached = walk(
            &mut self.places_to_go_forward_to,
            &mut self.places_to_go_back_to,
            from,
            steps,
        )?;
        self.place_before_the_last_jump = Some(from);
        Some(reached)
    }

    pub(crate) fn place_before_the_last_jump(&self) -> Option<Place> {
        self.place_before_the_last_jump
    }

    #[cfg(test)]
    pub(crate) fn entry_count(&self) -> usize {
        self.places_to_go_back_to.len() + self.places_to_go_forward_to.len()
    }
}

fn add_as_newest(places: &mut Vec<Place>, place: Place) {
    places.retain(|known| *known != place);
    places.push(place);
}

fn walk(
    ahead: &mut Vec<Place>,
    behind: &mut Vec<Place>,
    from: Place,
    StepCount(steps): StepCount,
) -> Option<Place> {
    let mut here = from;
    for _ in 0..steps {
        let Some(next) = next_other_than(ahead, here) else {
            break;
        };
        add_as_newest(behind, here);
        here = next;
    }
    (here != from).then_some(here)
}

fn next_other_than(ahead: &mut Vec<Place>, here: Place) -> Option<Place> {
    loop {
        let next = ahead.pop()?;
        if next != here {
            return Some(next);
        }
    }
}

#[cfg(test)]
mod tests;
