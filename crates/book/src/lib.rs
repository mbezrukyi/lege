mod chapter_content;
mod tree;

use std::fmt;
use std::path::Path;

use content::{Chapter, ChapterIndex, LanguageTag};
use rbook::Epub;

pub struct Book {
    epub: Epub,
}

#[derive(Debug)]
pub struct OpenError {
    reason: String,
}

#[derive(Debug)]
pub struct ChapterError {
    reason: String,
}

impl Book {
    pub fn open(path: &Path) -> Result<Book, OpenError> {
        let epub = Epub::open(path).map_err(|error| OpenError {
            reason: error.to_string(),
        })?;
        Ok(Book { epub })
    }

    pub fn title(&self) -> Option<String> {
        self.epub
            .metadata()
            .title()
            .map(|title| title.value().to_string())
    }

    pub fn language(&self) -> Option<LanguageTag> {
        self.epub
            .metadata()
            .language()
            .map(|language| LanguageTag(language.value().to_string()))
    }

    pub fn chapter_count(&self) -> usize {
        self.epub.spine().len()
    }

    pub fn chapter(&self, index: ChapterIndex) -> Result<Chapter, ChapterError> {
        let entry = self
            .epub
            .spine()
            .get(index.0)
            .and_then(|spine_entry| spine_entry.manifest_entry())
            .ok_or_else(|| ChapterError {
                reason: format!("the book has no chapter {}", index.0),
            })?;
        let markup = entry.read_str().map_err(|error| ChapterError {
            reason: error.to_string(),
        })?;
        let chapter_href = entry.href().as_str().to_string();
        Ok(chapter_content::read_chapter(
            &markup,
            self.language(),
            |href| {
                let stylesheet_href = resolve_href(&chapter_href, href);
                self.epub
                    .manifest()
                    .by_href(&stylesheet_href)
                    .and_then(|stylesheet| stylesheet.read_str().ok())
            },
        ))
    }
}

fn resolve_href(base_href: &str, href: &str) -> String {
    if href.starts_with('/') {
        return href.to_string();
    }
    let mut segments: Vec<&str> = base_href.split('/').collect();
    segments.pop();
    for segment in href.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                segments.pop();
            }
            name => segments.push(name),
        }
    }
    segments.join("/")
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for OpenError {}

impl fmt::Display for ChapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for ChapterError {}

#[cfg(test)]
mod tests;
