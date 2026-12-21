use content::LanguageTag;
use hypher::Lang;

const ISO_CODE_LENGTH: usize = 2;
const SOFT_HYPHEN: char = '\u{ad}';
const CHARACTERS_THAT_END_COMPOUND_PART: [char; 5] = ['-', '\u{2010}', '\u{2013}', '\u{2014}', '/'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HyphenAtBreak {
    Added,
    AlreadyThere,
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BreakOpportunity {
    pub(crate) offset_in_word: usize,
    pub(crate) hyphen: HyphenAtBreak,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Hyphenator {
    language: Option<Lang>,
}

impl Hyphenator {
    pub(crate) fn for_language(tag: Option<&LanguageTag>) -> Hyphenator {
        Hyphenator {
            language: tag.and_then(|tag| language_of(&tag.0)),
        }
    }

    pub(crate) fn break_opportunities(&self, word: &str) -> Vec<BreakOpportunity> {
        let mut opportunities = Vec::new();
        let mut letters_start: Option<usize> = None;
        let word_end = std::iter::once((word.len(), ' '));
        for (offset, character) in word.char_indices().chain(word_end) {
            if character.is_alphabetic() {
                letters_start.get_or_insert(offset);
                continue;
            }
            if let Some(start) = letters_start.take() {
                self.add_breaks_between_syllables(&word[start..offset], start, &mut opportunities);
            }
            let offset_after = offset + character.len_utf8();
            if offset == 0 || offset_after >= word.len() {
                continue;
            }
            if character == SOFT_HYPHEN {
                opportunities.push(BreakOpportunity {
                    offset_in_word: offset_after,
                    hyphen: HyphenAtBreak::Added,
                });
            } else if CHARACTERS_THAT_END_COMPOUND_PART.contains(&character) {
                opportunities.push(BreakOpportunity {
                    offset_in_word: offset_after,
                    hyphen: HyphenAtBreak::AlreadyThere,
                });
            }
        }
        opportunities
    }

    fn add_breaks_between_syllables(
        &self,
        letters: &str,
        letters_offset: usize,
        opportunities: &mut Vec<BreakOpportunity>,
    ) {
        let Some(language) = self.language else {
            return;
        };
        let mut offset_in_word = letters_offset;
        let mut syllables = hypher::hyphenate(letters, language).peekable();
        while let Some(syllable) = syllables.next() {
            offset_in_word += syllable.len();
            if syllables.peek().is_some() {
                opportunities.push(BreakOpportunity {
                    offset_in_word,
                    hyphen: HyphenAtBreak::Added,
                });
            }
        }
    }
}

fn language_of(tag: &str) -> Option<Lang> {
    let primary = tag.split(['-', '_']).next()?.to_ascii_lowercase();
    let iso_code: [u8; ISO_CODE_LENGTH] = primary.as_bytes().try_into().ok()?;
    Lang::from_iso(iso_code)
}

#[cfg(test)]
mod tests;
