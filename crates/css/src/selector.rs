use crate::Element;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Compound {
    pub(crate) name: Option<String>,
    pub(crate) id: Option<String>,
    pub(crate) classes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selector {
    pub(crate) subject: Compound,
    pub(crate) ancestors_from_nearest: Vec<Compound>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Specificity {
    ids: usize,
    classes: usize,
    names: usize,
}

impl Compound {
    fn parse(text: &str) -> Option<Compound> {
        let mut compound = Compound::default();
        let name_end = text.find(['.', '#']).unwrap_or(text.len());
        let (name, mut rest) = text.split_at(name_end);
        if !name.is_empty() {
            if !is_identifier(name) {
                return None;
            }
            compound.name = Some(name.to_ascii_lowercase());
        }
        while let Some(marker) = rest.chars().next() {
            let tail = &rest[1..];
            let end = tail.find(['.', '#']).unwrap_or(tail.len());
            let identifier = &tail[..end];
            if !is_identifier(identifier) {
                return None;
            }
            if marker == '#' {
                compound.id = Some(identifier.to_string());
            } else {
                compound.classes.push(identifier.to_string());
            }
            rest = &tail[end..];
        }
        Some(compound)
    }

    fn matches(&self, element: &impl Element) -> bool {
        self.name
            .as_deref()
            .is_none_or(|name| element.name().eq_ignore_ascii_case(name))
            && self.id.as_deref().is_none_or(|id| element.id() == Some(id))
            && self.classes.iter().all(|class| element.has_class(class))
    }
}

impl Selector {
    pub(crate) fn parse(text: &str) -> Option<Selector> {
        let mut compounds = text
            .split_ascii_whitespace()
            .map(Compound::parse)
            .collect::<Option<Vec<Compound>>>()?;
        let subject = compounds.pop()?;
        compounds.reverse();
        Some(Selector {
            subject,
            ancestors_from_nearest: compounds,
        })
    }

    pub(crate) fn matches(&self, element: &impl Element) -> bool {
        if !self.subject.matches(element) {
            return false;
        }
        let mut ancestor = element.parent();
        for compound in &self.ancestors_from_nearest {
            loop {
                let Some(candidate) = ancestor else {
                    return false;
                };
                ancestor = candidate.parent();
                if compound.matches(&candidate) {
                    break;
                }
            }
        }
        true
    }

    pub(crate) fn specificity(&self) -> Specificity {
        let compounds = || std::iter::once(&self.subject).chain(&self.ancestors_from_nearest);
        Specificity {
            ids: compounds().filter(|compound| compound.id.is_some()).count(),
            classes: compounds().map(|compound| compound.classes.len()).sum(),
            names: compounds()
                .filter(|compound| compound.name.is_some())
                .count(),
        }
    }
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_alphanumeric() || character == '-' || character == '_')
}
