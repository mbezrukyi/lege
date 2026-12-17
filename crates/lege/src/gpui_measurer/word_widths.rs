use std::collections::HashMap;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use layout::Pixels;

use super::WordLook;
use crate::bytes::Bytes;

const LARGEST_SIZE: Bytes = Bytes(16 * 1024 * 1024);
const ENTRY_SIZE_BESIDE_WORD: Bytes = Bytes(64);

#[derive(Default)]
pub(crate) struct WordWidths {
    table: RwLock<Table>,
}

#[derive(Default)]
struct Table {
    looks: HashMap<WordLook, LookWidths>,
    arrivals: u64,
    size: Bytes,
}

struct LookWidths {
    widths: HashMap<Box<str>, Pixels>,
    size: Bytes,
    arrival: u64,
}

impl WordWidths {
    pub(crate) fn width_of(
        &self,
        word: &str,
        look: &WordLook,
        measure: impl FnOnce() -> Pixels,
    ) -> Pixels {
        if let Some(width) = self.read().held(word, look) {
            return width;
        }
        let width = measure();
        let forgotten = self.write().hold(word, look, width);
        drop(forgotten);
        width
    }

    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.read()
            .looks
            .values()
            .map(|look_widths| look_widths.widths.len())
            .sum()
    }

    fn read(&self) -> RwLockReadGuard<'_, Table> {
        self.table.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Table> {
        self.table.write().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Table {
    fn held(&self, word: &str, look: &WordLook) -> Option<Pixels> {
        self.looks.get(look)?.widths.get(word).copied()
    }

    fn hold(&mut self, word: &str, look: &WordLook, width: Pixels) -> Vec<LookWidths> {
        let entry_size = size_of(word);
        let mut forgotten = Vec::new();
        while self.size + entry_size > LARGEST_SIZE {
            let Some(oldest) = self.take_oldest_look() else {
                break;
            };
            forgotten.push(oldest);
        }
        let arrivals = &mut self.arrivals;
        let look_widths = self.looks.entry(look.clone()).or_insert_with(|| {
            *arrivals += 1;
            LookWidths {
                widths: HashMap::new(),
                size: Bytes::default(),
                arrival: *arrivals,
            }
        });
        if look_widths.widths.insert(Box::from(word), width).is_none() {
            look_widths.size += entry_size;
            self.size += entry_size;
        }
        forgotten
    }

    fn take_oldest_look(&mut self) -> Option<LookWidths> {
        let oldest = self
            .looks
            .iter()
            .min_by_key(|(_, look_widths)| look_widths.arrival)
            .map(|(look, _)| look.clone())?;
        let taken = self.looks.remove(&oldest)?;
        self.size -= taken.size;
        Some(taken)
    }
}

fn size_of(word: &str) -> Bytes {
    ENTRY_SIZE_BESIDE_WORD + Bytes(word.len())
}

#[cfg(test)]
mod tests;
