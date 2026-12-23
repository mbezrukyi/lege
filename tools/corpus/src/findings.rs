use std::fmt;

use content::ChapterIndex;

pub const EXPECTED: &[Expectation] = &[
    Expectation {
        book: "gutenberg-older/pg3207.epub",
        part: Part::EmptyChapter(ChapterIndex(4)),
        reason: "a lone hr",
    },
    Expectation {
        book: "gutenberg-older/pg8800.epub",
        part: Part::EmptyChapter(ChapterIndex(2)),
        reason: "an empty frame where a picture was, and an hr",
    },
    Expectation {
        book: "other-makers/pirate-cinema.epub",
        part: Part::UnreadableChapter(ChapterIndex(1)),
        reason: "a div is never closed",
    },
    Expectation {
        book: "other-makers/pirate-cinema.epub",
        part: Part::UnreadableChapter(ChapterIndex(48)),
        reason: "a div is never closed",
    },
    Expectation {
        book: "other-makers/pirate-cinema.epub",
        part: Part::TableOfContentsWithNoEntry,
        reason: "the first navPoint is never closed",
    },
    Expectation {
        book: "other-tools/everything-curl.epub",
        part: Part::UnreadableChapter(ChapterIndex(305)),
        reason: "a bare <data> among the words is never closed",
    },
    Expectation {
        book: "pandoc/critical-meme-reader-3.epub",
        part: Part::EmptyChapter(ChapterIndex(1)),
        reason: "a title page with nothing in it",
    },
    Expectation {
        book: "pandoc/radical-housing.epub",
        part: Part::EmptyChapter(ChapterIndex(1)),
        reason: "a title page with nothing in it",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    UnreadableChapter(ChapterIndex),
    EmptyChapter(ChapterIndex),
    TableOfContentsWithNoEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub book: String,
    pub part: Part,
    pub reason: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Expectation {
    pub book: &'static str,
    pub part: Part,
    pub reason: &'static str,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Judgement<'a> {
    pub as_expected: Vec<Finding>,
    pub unexpected: Vec<Finding>,
    pub unmet: Vec<&'a Expectation>,
}

pub fn judge(mut findings: Vec<Finding>, expectations: &[Expectation]) -> Judgement<'_> {
    findings.sort();
    let (as_expected, unexpected): (Vec<Finding>, Vec<Finding>) =
        findings.into_iter().partition(|finding| {
            expectations
                .iter()
                .any(|expectation| expectation.is_met_by(finding))
        });
    let unmet = expectations
        .iter()
        .filter(|expectation| {
            !as_expected
                .iter()
                .any(|finding| expectation.is_met_by(finding))
        })
        .collect();
    Judgement {
        as_expected,
        unexpected,
        unmet,
    }
}

impl Expectation {
    fn is_met_by(&self, finding: &Finding) -> bool {
        self.book == finding.book && self.part == finding.part
    }
}

impl Finding {
    pub fn as_expected(&self) -> String {
        format!("{}: {}, as expected", self.book, self.part)
    }
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::UnreadableChapter(index) => {
                write!(formatter, "chapter {} cannot be read", index.0)
            }
            Part::EmptyChapter(index) => write!(formatter, "chapter {} is empty", index.0),
            Part::TableOfContentsWithNoEntry => {
                write!(formatter, "the table of contents shows no entry")
            }
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.book, self.part)?;
        match &self.reason {
            Some(reason) => write!(formatter, ": {reason}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Expectation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: expected that {}, and it is not so: {}",
            self.book, self.part, self.reason
        )
    }
}

#[cfg(test)]
mod tests;
