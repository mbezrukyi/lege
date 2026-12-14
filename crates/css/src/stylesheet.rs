use crate::conditions::{Screen, media_hold, supports_holds};
use crate::properties::{Declaration, declarations_of};
use crate::scanner::Scanner;
use crate::selector::Selector;

const DEEPEST_IMPORT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stylesheet {
    pub href: String,
    pub css_text: String,
    pub media: String,
}

pub trait Imports {
    fn stylesheet(&self, href_of_importer: &str, url: &str) -> Option<Stylesheet>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoImports;

impl Imports for NoImports {
    fn stylesheet(&self, _href_of_importer: &str, _url: &str) -> Option<Stylesheet> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rule {
    pub(crate) selectors: Vec<Selector>,
    pub(crate) declarations: Vec<Declaration>,
}

struct Reader<'a> {
    href: &'a str,
    screen: Screen,
    imports: &'a dyn Imports,
    import_depth: usize,
    holds: bool,
    rules: &'a mut Vec<Rule>,
}

pub(crate) fn read_stylesheet(
    stylesheet: &Stylesheet,
    screen: Screen,
    imports: &dyn Imports,
    rules: &mut Vec<Rule>,
) {
    read_at_depth(stylesheet, screen, imports, 0, rules);
}

fn read_at_depth(
    stylesheet: &Stylesheet,
    screen: Screen,
    imports: &dyn Imports,
    import_depth: usize,
    rules: &mut Vec<Rule>,
) {
    let mut reader = Reader {
        href: &stylesheet.href,
        screen,
        imports,
        import_depth,
        holds: media_hold(&stylesheet.media, screen),
        rules,
    };
    reader.read_rules(&mut Scanner::new(&stylesheet.css_text));
}

impl Reader<'_> {
    fn read_rules(&mut self, scanner: &mut Scanner<'_>) {
        loop {
            scanner.skip_space();
            match scanner.peek() {
                None | Some('}') => return,
                Some('@') => {
                    scanner.advance();
                    self.read_at_rule(scanner);
                }
                Some(_) => {
                    let prelude = scanner.until(&['{', '}']);
                    if !scanner.eat("{") {
                        continue;
                    }
                    let block = scanner.until(&['}']);
                    scanner.eat("}");
                    if self.holds {
                        self.add_rule(prelude, block);
                    }
                }
            }
        }
    }

    fn read_at_rule(&mut self, scanner: &mut Scanner<'_>) {
        let name = scanner.name().unwrap_or_default().to_ascii_lowercase();
        let prelude = scanner.until(&[';', '{', '}']).trim();
        if !scanner.eat("{") {
            scanner.eat(";");
            if name == "import" {
                self.import(prelude);
            }
            return;
        }
        let held_outside = self.holds;
        match name.as_str() {
            "media" => {
                self.holds &= media_hold(prelude, self.screen);
                self.read_rules(scanner);
            }
            "supports" => {
                self.holds &= supports_holds(prelude);
                self.read_rules(scanner);
            }
            _ => {
                scanner.until(&['}']);
            }
        }
        scanner.eat("}");
        self.holds = held_outside;
    }

    fn import(&mut self, prelude: &str) {
        if !self.holds || self.import_depth >= DEEPEST_IMPORT {
            return;
        }
        let (url, media) = url_and_media(prelude);
        if let Some(imported) = self.imports.stylesheet(self.href, &url) {
            read_at_depth(
                &Stylesheet { media, ..imported },
                self.screen,
                self.imports,
                self.import_depth + 1,
                self.rules,
            );
        }
    }

    fn add_rule(&mut self, prelude: &str, block: &str) {
        let mut prelude_scanner = Scanner::new(prelude);
        let mut selectors = Vec::new();
        while !prelude_scanner.is_at_end() {
            let text = prelude_scanner.until(&[',']);
            prelude_scanner.eat(",");
            match Selector::parse(text) {
                Some(selector) => selectors.push(selector),
                None => return,
            }
        }
        let declarations = declarations_of(block);
        if !selectors.is_empty() && !declarations.is_empty() {
            self.rules.push(Rule {
                selectors,
                declarations,
            });
        }
    }
}

fn url_and_media(prelude: &str) -> (String, String) {
    let mut scanner = Scanner::new(prelude.trim());
    let is_in_function = scanner.eat("url(");
    scanner.skip_space();
    let url = match scanner.peek() {
        Some(quote @ ('"' | '\'')) => {
            scanner.advance();
            scanner.string(quote)
        }
        _ => scanner.until(&[')', ' ']).to_string(),
    };
    scanner.skip_space();
    if is_in_function {
        scanner.eat(")");
    }
    (url, scanner.rest().trim().to_string())
}
