use crate::Element;
use crate::cascade::{Direction, PseudoElement};
use crate::directionality::directionality_of;
use crate::scanner::Scanner;

const LINK_ELEMENT: &str = "a";
const LINK_TARGET_ATTRIBUTE: &str = "href";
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

const PSEUDO_CLASSES_THAT_NEVER_HOLD: [&str; 8] = [
    "visited", "hover", "active", "focus", "target", "checked", "enabled", "disabled",
];
const PSEUDO_ELEMENTS_WITH_ONE_COLON: [&str; 2] = ["first-line", "first-letter"];
const GENERATED_PSEUDO_ELEMENTS: [(&str, PseudoElement); 2] = [
    ("before", PseudoElement::Before),
    ("after", PseudoElement::After),
];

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
        ignores_case: bool,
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
    Direction(Direction),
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

enum Pseudo {
    Class(Part),
    Element(PseudoElement),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selector {
    subject: Compound,
    pseudo_element: Option<PseudoElement>,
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
        let (first, mut pseudo_element) = parse_compound(&mut scanner)?;
        let mut compounds = vec![first];
        let mut combinators = Vec::new();
        while !scanner.is_at_end() {
            if pseudo_element.is_some() {
                return None;
            }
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
            let (compound, found) = parse_compound(&mut scanner)?;
            compounds.push(compound);
            pseudo_element = found;
        }
        let subject = compounds.pop()?;
        Some(Selector {
            subject,
            pseudo_element,
            context_from_nearest: combinators
                .into_iter()
                .rev()
                .zip(compounds.into_iter().rev())
                .collect(),
        })
    }

    pub(crate) fn matches<E: Element>(
        &self,
        element: &E,
        pseudo_element: Option<PseudoElement>,
    ) -> bool {
        self.pseudo_element == pseudo_element
            && compound_matches(element, &self.subject)
            && context_matches(element, &self.context_from_nearest)
    }

    pub(crate) fn pseudo_element(&self) -> Option<PseudoElement> {
        self.pseudo_element
    }

    pub(crate) fn specificity(&self) -> Specificity {
        let pseudo_element = Specificity {
            names: usize::from(self.pseudo_element.is_some()),
            ..Specificity::ZERO
        };
        self.context_from_nearest
            .iter()
            .map(|(_, compound)| compound)
            .chain(std::iter::once(&self.subject))
            .map(|compound| specificity_of(compound))
            .fold(pseudo_element, Specificity::plus)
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

fn parse_compound(scanner: &mut Scanner<'_>) -> Option<(Compound, Option<PseudoElement>)> {
    let mut parts = Vec::new();
    let mut pseudo_element = None;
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
            match parse_pseudo(scanner)? {
                Pseudo::Class(part) => part,
                Pseudo::Element(found) => {
                    if pseudo_element.replace(found).is_some() {
                        return None;
                    }
                    continue;
                }
            }
        } else {
            break;
        };
        if pseudo_element.is_some() && part != Part::Never {
            return None;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        pseudo_element?;
        parts.push(Part::Universal);
    }
    Some((parts, pseudo_element))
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
    let mut ignores_case = false;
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
                scanner.string(quote).ok()?
            }
            _ => scanner.name()?,
        };
        scanner.skip_space();
        if let Some(flag) = scanner.name() {
            ignores_case = match flag.to_ascii_lowercase().as_str() {
                "i" => true,
                "s" => false,
                _ => return None,
            };
            scanner.skip_space();
        }
    }
    scanner.eat("]").then_some(Part::Attribute {
        name: name.to_ascii_lowercase(),
        comparison,
        value,
        ignores_case,
    })
}

fn parse_pseudo(scanner: &mut Scanner<'_>) -> Option<Pseudo> {
    let is_pseudo_element = scanner.eat(":");
    let name = scanner.name()?.to_ascii_lowercase();
    let argument = if scanner.eat("(") {
        let argument = scanner.until(&[')']);
        scanner.eat(")");
        Some(argument)
    } else {
        None
    };
    let generated = GENERATED_PSEUDO_ELEMENTS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, pseudo_element)| *pseudo_element);
    if let (Some(pseudo_element), None) = (generated, argument) {
        return Some(Pseudo::Element(pseudo_element));
    }
    if is_pseudo_element {
        return Some(Pseudo::Class(Part::Never));
    }
    parse_pseudo_class(&name, argument).map(Pseudo::Class)
}

fn parse_pseudo_class(name: &str, argument: Option<&str>) -> Option<Part> {
    Some(match (name, argument) {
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
            let (parts, None) = parse_compound(&mut inner)? else {
                return None;
            };
            if !inner.is_at_end() {
                return None;
            }
            Part::Not(parts)
        }
        ("lang", Some(_)) => Part::Never,
        ("dir", Some(argument)) => match argument.trim().to_ascii_lowercase().as_str() {
            "ltr" => Part::Direction(Direction::LeftToRight),
            "rtl" => Part::Direction(Direction::RightToLeft),
            _ => Part::Never,
        },
        (name, None)
            if PSEUDO_CLASSES_THAT_NEVER_HOLD.contains(&name)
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
            ignores_case,
        } => element
            .attribute(name)
            .is_some_and(|own| match ignores_case {
                true => attribute_matches(
                    &own.to_ascii_lowercase(),
                    *comparison,
                    &value.to_ascii_lowercase(),
                ),
                false => attribute_matches(own, *comparison, value),
            }),
        Part::FirstChild => element.previous_sibling().is_none(),
        Part::LastChild => element.next_sibling().is_none(),
        Part::FirstOfType => !has_sibling_with_same_name(element, E::previous_sibling),
        Part::LastOfType => !has_sibling_with_same_name(element, E::next_sibling),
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
        Part::Empty => element.children().next().is_none(),
        Part::Link => {
            element.name() == LINK_ELEMENT && element.attribute(LINK_TARGET_ATTRIBUTE).is_some()
        }
        Part::Direction(direction) => directionality_of(element) == *direction,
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

fn has_sibling_with_same_name<E: Element>(element: &E, step: fn(&E) -> Option<E>) -> bool {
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
