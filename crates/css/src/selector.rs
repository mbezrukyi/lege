use crate::Element;
use crate::scanner::Scanner;

const ELEMENT_OF_A_LINK: &str = "a";
const ATTRIBUTE_OF_A_LINK: &str = "href";
const NAMESPACE_SEPARATOR: char = '|';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comparison {
    Exists,
    Equals,
    HasWord,
    EqualsOrStartsWithDashed,
    StartsWith,
    EndsWith,
    Contains,
}

const COMPARISON_OPERATORS: [(&str, Comparison); 6] = [
    ("=", Comparison::Equals),
    ("~=", Comparison::HasWord),
    ("|=", Comparison::EqualsOrStartsWithDashed),
    ("^=", Comparison::StartsWith),
    ("$=", Comparison::EndsWith),
    ("*=", Comparison::Contains),
];

const PSEUDO_CLASSES_THAT_NEVER_HOLD_IN_A_BOOK: [&str; 10] = [
    "visited", "hover", "active", "focus", "target", "checked", "enabled", "disabled", "before",
    "after",
];
const PSEUDO_ELEMENTS_WITH_ONE_COLON: [&str; 2] = ["first-line", "first-letter"];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Universal,
    Name(String),
    Class(String),
    Id(String),
    Attribute {
        name: String,
        comparison: Comparison,
        value: String,
    },
    FirstChild,
    LastChild,
    FirstOfType,
    LastOfType,
    NthChild {
        step: i32,
        offset: i32,
    },
    Root,
    Empty,
    Link,
    Not(Vec<Part>),
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Combinator {
    Descendant,
    Child,
    NextSibling,
    LaterSibling,
}

type Compound = Vec<Part>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selector {
    subject: Compound,
    context_from_nearest: Vec<(Combinator, Compound)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) struct Specificity {
    ids: usize,
    classes: usize,
    names: usize,
}

impl Specificity {
    pub(crate) const ZERO: Specificity = Specificity {
        ids: 0,
        classes: 0,
        names: 0,
    };

    fn plus(self, other: Specificity) -> Specificity {
        Specificity {
            ids: self.ids + other.ids,
            classes: self.classes + other.classes,
            names: self.names + other.names,
        }
    }
}

impl Selector {
    pub(crate) fn parse(text: &str) -> Option<Selector> {
        let mut scanner = Scanner::new(text.trim());
        let mut compounds = vec![parse_compound(&mut scanner)?];
        let mut combinators = Vec::new();
        while !scanner.is_at_end() {
            let follows_space = scanner.skip_space();
            let combinator = match scanner.peek()? {
                '>' => Combinator::Child,
                '+' => Combinator::NextSibling,
                '~' => Combinator::LaterSibling,
                _ if follows_space => Combinator::Descendant,
                _ => return None,
            };
            if combinator != Combinator::Descendant {
                scanner.advance();
                scanner.skip_space();
            }
            combinators.push(combinator);
            compounds.push(parse_compound(&mut scanner)?);
        }
        let subject = compounds.pop()?;
        Some(Selector {
            subject,
            context_from_nearest: combinators
                .into_iter()
                .rev()
                .zip(compounds.into_iter().rev())
                .collect(),
        })
    }

    pub(crate) fn matches<E: Element>(&self, element: &E) -> bool {
        compound_matches(element, &self.subject)
            && context_matches(element, &self.context_from_nearest)
    }

    pub(crate) fn specificity(&self) -> Specificity {
        self.context_from_nearest
            .iter()
            .map(|(_, compound)| compound)
            .chain(std::iter::once(&self.subject))
            .map(|compound| specificity_of(compound))
            .fold(Specificity::ZERO, Specificity::plus)
    }
}

fn specificity_of(parts: &[Part]) -> Specificity {
    parts
        .iter()
        .map(|part| match part {
            Part::Universal => Specificity::ZERO,
            Part::Name(_) | Part::Never => Specificity {
                names: 1,
                ..Specificity::ZERO
            },
            Part::Id(_) => Specificity {
                ids: 1,
                ..Specificity::ZERO
            },
            Part::Not(inner) => specificity_of(inner),
            _ => Specificity {
                classes: 1,
                ..Specificity::ZERO
            },
        })
        .fold(Specificity::ZERO, Specificity::plus)
}

fn parse_compound(scanner: &mut Scanner<'_>) -> Option<Compound> {
    let mut parts = Vec::new();
    if scanner.eat("*") {
        parts.push(Part::Universal);
    } else if let Some(name) = scanner.name() {
        parts.push(Part::Name(name.to_ascii_lowercase()));
    }
    loop {
        let part = if scanner.eat(".") {
            Part::Class(scanner.name()?)
        } else if scanner.eat("#") {
            Part::Id(scanner.name()?)
        } else if scanner.eat("[") {
            parse_attribute(scanner)?
        } else if scanner.eat(":") {
            parse_pseudo_class(scanner)?
        } else {
            break;
        };
        parts.push(part);
    }
    (!parts.is_empty()).then_some(parts)
}

fn parse_attribute(scanner: &mut Scanner<'_>) -> Option<Part> {
    scanner.skip_space();
    let mut name = scanner.name()?;
    let is_namespace_prefix =
        scanner.peek() == Some(NAMESPACE_SEPARATOR) && !scanner.rest().starts_with("|=");
    if is_namespace_prefix {
        scanner.advance();
        name = scanner.name()?;
    }
    scanner.skip_space();
    let mut comparison = Comparison::Exists;
    let mut value = String::new();
    let operator = COMPARISON_OPERATORS
        .iter()
        .find(|(operator, _)| scanner.rest().starts_with(operator));
    if let Some((operator, found)) = operator {
        scanner.eat(operator);
        comparison = *found;
        scanner.skip_space();
        value = match scanner.peek()? {
            quote @ ('"' | '\'') => {
                scanner.advance();
                scanner.string(quote)
            }
            _ => scanner.name()?,
        };
        scanner.skip_space();
    }
    scanner.eat("]").then_some(Part::Attribute {
        name: name.to_ascii_lowercase(),
        comparison,
        value,
    })
}

fn parse_pseudo_class(scanner: &mut Scanner<'_>) -> Option<Part> {
    let is_pseudo_element = scanner.eat(":");
    let name = scanner.name()?.to_ascii_lowercase();
    let argument = if scanner.eat("(") {
        let argument = scanner.until(&[')']);
        scanner.eat(")");
        Some(argument)
    } else {
        None
    };
    if is_pseudo_element {
        return Some(Part::Never);
    }
    Some(match (name.as_str(), argument) {
        ("first-child", None) => Part::FirstChild,
        ("last-child", None) => Part::LastChild,
        ("first-of-type", None) => Part::FirstOfType,
        ("last-of-type", None) => Part::LastOfType,
        ("root", None) => Part::Root,
        ("empty", None) => Part::Empty,
        ("link" | "any-link", None) => Part::Link,
        ("nth-child", Some(argument)) => {
            let (step, offset) = parse_step_and_offset(argument)?;
            Part::NthChild { step, offset }
        }
        ("not", Some(argument)) => {
            let mut inner = Scanner::new(argument.trim());
            let parts = parse_compound(&mut inner)?;
            if !inner.is_at_end() {
                return None;
            }
            Part::Not(parts)
        }
        ("lang", Some(_)) => Part::Never,
        (name, None)
            if PSEUDO_CLASSES_THAT_NEVER_HOLD_IN_A_BOOK.contains(&name)
                || PSEUDO_ELEMENTS_WITH_ONE_COLON.contains(&name) =>
        {
            Part::Never
        }
        _ => return None,
    })
}

fn parse_step_and_offset(text: &str) -> Option<(i32, i32)> {
    let text: String = text.to_ascii_lowercase().split_whitespace().collect();
    match text.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    let Some((step, offset)) = text.split_once('n') else {
        return Some((0, text.parse().ok()?));
    };
    let step = match step {
        "" | "+" => 1,
        "-" => -1,
        step => step.parse().ok()?,
    };
    let offset = if offset.is_empty() {
        0
    } else {
        offset.parse().ok()?
    };
    Some((step, offset))
}

fn compound_matches<E: Element>(element: &E, parts: &[Part]) -> bool {
    parts.iter().all(|part| part_matches(element, part))
}

fn part_matches<E: Element>(element: &E, part: &Part) -> bool {
    match part {
        Part::Universal => true,
        Part::Name(name) => element.name() == name,
        Part::Class(class) => element
            .attribute("class")
            .is_some_and(|classes| classes.split_ascii_whitespace().any(|own| own == class)),
        Part::Id(id) => element.attribute("id") == Some(id),
        Part::Attribute {
            name,
            comparison,
            value,
        } => element
            .attribute(name)
            .is_some_and(|own| attribute_matches(own, *comparison, value)),
        Part::FirstChild => element.previous_sibling().is_none(),
        Part::LastChild => element.next_sibling().is_none(),
        Part::FirstOfType => !has_sibling_of_its_name(element, E::previous_sibling),
        Part::LastOfType => !has_sibling_of_its_name(element, E::next_sibling),
        Part::NthChild { step, offset } => {
            let mut position = 1;
            let mut sibling = element.previous_sibling();
            while let Some(before) = sibling {
                position += 1;
                sibling = before.previous_sibling();
            }
            let distance = position - offset;
            if *step == 0 {
                distance == 0
            } else {
                distance % step == 0 && distance / step >= 0
            }
        }
        Part::Root => element.parent().is_none(),
        Part::Empty => element.is_empty(),
        Part::Link => {
            element.name() == ELEMENT_OF_A_LINK && element.attribute(ATTRIBUTE_OF_A_LINK).is_some()
        }
        Part::Not(inner) => !compound_matches(element, inner),
        Part::Never => false,
    }
}

fn attribute_matches(own: &str, comparison: Comparison, wanted: &str) -> bool {
    match comparison {
        Comparison::Exists => true,
        Comparison::Equals => own == wanted,
        Comparison::HasWord => own.split_ascii_whitespace().any(|word| word == wanted),
        Comparison::EqualsOrStartsWithDashed => {
            own == wanted
                || own
                    .strip_prefix(wanted)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        Comparison::StartsWith => !wanted.is_empty() && own.starts_with(wanted),
        Comparison::EndsWith => !wanted.is_empty() && own.ends_with(wanted),
        Comparison::Contains => !wanted.is_empty() && own.contains(wanted),
    }
}

fn has_sibling_of_its_name<E: Element>(element: &E, step: fn(&E) -> Option<E>) -> bool {
    let mut sibling = step(element);
    while let Some(other) = sibling {
        if other.name() == element.name() {
            return true;
        }
        sibling = step(&other);
    }
    false
}

fn context_matches<E: Element>(element: &E, context: &[(Combinator, Compound)]) -> bool {
    let Some(((combinator, compound), further)) = context.split_first() else {
        return true;
    };
    let step = |element: &E| match combinator {
        Combinator::Descendant | Combinator::Child => element.parent(),
        Combinator::NextSibling | Combinator::LaterSibling => element.previous_sibling(),
    };
    let looks_further = matches!(
        combinator,
        Combinator::Descendant | Combinator::LaterSibling
    );
    let mut candidate = step(element);
    while let Some(found) = candidate {
        if compound_matches(&found, compound) && context_matches(&found, further) {
            return true;
        }
        if !looks_further {
            return false;
        }
        candidate = step(&found);
    }
    false
}
