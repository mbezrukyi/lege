use std::sync::{Arc, OnceLock};

use content::{ChapterIndex, CharacterCount, PictureFile, Place};

use crate::{BookPage, Shared};

const LEAST_SIDE_OF_LARGE_PICTURE: u32 = 64;

pub(crate) struct BookPicture {
    shared: Arc<Shared>,
    page_start: Place,
    pictures_on_page: Vec<CharacterCount>,
    found: OnceLock<Option<PictureFile>>,
}

impl BookPicture {
    pub(crate) fn nearest_to(shown: &BookPage, shared: Arc<Shared>) -> BookPicture {
        BookPicture {
            shared,
            page_start: shown.start(),
            pictures_on_page: shown
                .page
                .pictures()
                .filter_map(|picture| picture.character_in_chapter)
                .collect(),
            found: OnceLock::new(),
        }
    }

    pub(crate) fn file(&self) -> Option<&PictureFile> {
        self.found
            .get_or_init(|| self.nearest(is_large).or_else(|| self.nearest(|_| true)))
            .as_ref()
    }

    fn nearest(&self, is_wanted: fn(&PictureFile) -> bool) -> Option<PictureFile> {
        let ChapterIndex(shown_chapter) = self.page_start.chapter;
        let on_page = self
            .pictures_in(self.page_start.chapter)
            .into_iter()
            .find(|(place, file)| self.is_on_page(*place) && is_wanted(file));
        let chapter_count = self.shared.book.chapter_count();
        let next = || {
            (shown_chapter..chapter_count)
                .flat_map(|chapter| self.pictures_in(ChapterIndex(chapter)))
                .find(|(place, file)| *place >= self.page_start && is_wanted(file))
        };
        let last_before = || {
            (0..=shown_chapter)
                .rev()
                .flat_map(|chapter| self.pictures_in(ChapterIndex(chapter)).into_iter().rev())
                .find(|(place, file)| *place < self.page_start && is_wanted(file))
        };
        on_page
            .or_else(next)
            .or_else(last_before)
            .map(|(_, file)| file)
    }

    fn is_on_page(&self, place: Place) -> bool {
        self.pictures_on_page
            .contains(&place.distance_from_chapter_start)
    }

    fn pictures_in(&self, chapter: ChapterIndex) -> Vec<(Place, PictureFile)> {
        let Some(content) = self.shared.read(chapter) else {
            return Vec::new();
        };
        content
            .pictures()
            .into_iter()
            .map(|picture| {
                let place = Place {
                    chapter,
                    distance_from_chapter_start: picture.distance_from_chapter_start,
                };
                (place, picture.file.clone())
            })
            .collect()
    }
}

fn is_large(PictureFile { size, .. }: &PictureFile) -> bool {
    size.width.min(size.height) >= LEAST_SIDE_OF_LARGE_PICTURE
}
