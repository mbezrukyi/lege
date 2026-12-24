use std::slice;

use crate::{Block, Chapter, CharacterCount, Inline, Inside, Picture, PictureFile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureInChapter<'a> {
    pub distance_from_chapter_start: CharacterCount,
    pub file: &'a PictureFile,
}

#[derive(Default)]
struct PicturesInWork<'a> {
    characters: CharacterCount,
    found: Vec<PictureInChapter<'a>>,
}

impl Chapter {
    pub fn pictures(&self) -> Vec<PictureInChapter<'_>> {
        let mut in_work = PicturesInWork::default();
        in_work.add_blocks(&self.blocks);
        in_work.found
    }
}

impl<'a> PicturesInWork<'a> {
    fn add_blocks(&mut self, blocks: &'a [Block]) {
        for block in blocks {
            match &block.inside {
                Inside::Blocks(blocks) => self.add_blocks(blocks),
                Inside::Lines(inlines) => self.add_inlines(inlines),
                Inside::ListItem(item) => self.add_blocks(&item.blocks),
                Inside::Table(table) => {
                    for cell in table.cells() {
                        self.add_blocks(&cell.blocks);
                    }
                }
                Inside::Picture(picture) => self.add_picture(picture),
            }
        }
    }

    fn add_inlines(&mut self, inlines: &'a [Inline]) {
        for inline in inlines {
            match inline {
                Inline::Picture(picture) => self.add_picture(picture),
                Inline::Floated(block) => self.add_blocks(slice::from_ref(block)),
                _ => self.characters += inline.length(),
            }
        }
    }

    fn add_picture(&mut self, picture: &'a Picture) {
        if let Some(file) = &picture.file {
            self.found.push(PictureInChapter {
                distance_from_chapter_start: self.characters,
                file,
            });
        }
        self.characters += picture.length();
    }
}

#[cfg(test)]
mod tests;
