use crate::cascade::Referrer;
use crate::conditions::{media_hold, supports_holds};
use crate::fonts::FontFace;
use crate::properties::{Declaration, declarations_of};
use crate::scanner::Scanner;
use crate::selector::Selector;

const DEEPEST_IMPORT: usize = 8;
const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stylesheet {
    pub href: String,
    pub css_text: String,
    pub media: String,
}

pub trait Imports {
    fn stylesheet(&self, importer_href: &str, url: &str) -> Option<Stylesheet>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoImports;

impl Imports for NoImports {
    fn stylesheet(&self, _importer_href: &str, _url: &str) -> Option<Stylesheet> {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rule {
    pub(crate) selectors: Vec<Selector>,
    pub(crate) declarations: Vec<Declaration>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Nesting {
    TopLevel,
    InBlock,
}

impl Nesting {
    fn rule_prelude_ends(self) -> &'static [char] {
        match self {
            Nesting::TopLevel => &['{'],
            Nesting::InBlock => &['{', '}'],
        }
    }

    fn at_rule_prelude_ends(self) -> &'static [char] {
        match self {
            Nesting::TopLevel => &[';', '{'],
            Nesting::InBlock => &[';', '{', '}'],
        }
    }
}

struct Reader<'a> {
    href: &'a str,
    imports: &'a dyn Imports,
    import_depth: usize,
    holds: bool,
    rules: &'a mut Vec<Rule>,
    font_faces: &'a mut Vec<FontFace>,
}

pub(crate) fn read_stylesheet(
    stylesheet: &Stylesheet,
    imports: &dyn Imports,
    rules: &mut Vec<Rule>,
    font_faces: &mut Vec<FontFace>,
) {
    read_at_depth(stylesheet, imports, 0, rules, font_faces);
}

fn read_at_depth(
    stylesheet: &Stylesheet,
    imports: &dyn Imports,
    import_depth: usize,
    rules: &mut Vec<Rule>,
    font_faces: &mut Vec<FontFace>,
) {
    let mut reader = Reader {
        href: &stylesheet.href,
        imports,
        import_depth,
        holds: media_hold(&stylesheet.media),
        rules,
        font_faces,
    };
    let css_text = &stylesheet.css_text;
    let css_text = css_text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(css_text);
    reader.read_rules(&mut Scanner::new(css_text), Nesting::TopLevel);
}

impl Reader<'_> {
    fn read_rules(&mut self, scanner: &mut Scanner<'_>, nesting: Nesting) {
        loop {
            scanner.skip_space();
            match scanner.peek() {
                None => return,
                Some('}') if nesting == Nesting::InBlock => return,
                Some('@') => {
                    scanner.advance();
                    self.read_at_rule(scanner, nesting);
                }
                Some(_) => {
                    let prelude = scanner.until(nesting.rule_prelude_ends());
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

    fn read_at_rule(&mut self, scanner: &mut Scanner<'_>, nesting: Nesting) {
        let name = scanner.name().unwrap_or_default().to_ascii_lowercase();
        let prelude = scanner.until(nesting.at_rule_prelude_ends()).trim();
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
                self.holds &= media_hold(prelude);
                self.read_rules(scanner, Nesting::InBlock);
            }
            "supports" => {
                self.holds &= supports_holds(prelude);
                self.read_rules(scanner, Nesting::InBlock);
            }
            "font-face" => {
                let face = FontFace::read(scanner.until(&['}']), &self.referrer());
                if self.holds {
                    self.font_faces.extend(face);
                }
            }
            _ => {
                scanner.until(&['}']);
            }
        }
        scanner.eat("}");
        self.holds = held_outside;
    }

    fn referrer(&self) -> Referrer {
        Referrer::Stylesheet(self.href.to_string())
    }

    fn import(&mut self, prelude: &str) {
        if !self.holds || self.import_depth >= DEEPEST_IMPORT {
            return;
        }
        let Some((url, media)) = url_and_media(prelude) else {
            return;
        };
        if let Some(imported) = self.imports.stylesheet(self.href, &url) {
            read_at_depth(
                &Stylesheet { media, ..imported },
                self.imports,
                self.import_depth + 1,
                self.rules,
                self.font_faces,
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
        let declarations = declarations_of(block, &self.referrer());
        if !selectors.is_empty() && !declarations.is_empty() {
            self.rules.push(Rule {
                selectors,
                declarations,
            });
        }
    }
}

fn url_and_media(prelude: &str) -> Option<(String, String)> {
    let mut scanner = Scanner::new(prelude.trim());
    let is_in_function = scanner.eat("url(");
    scanner.skip_space();
    let url = match scanner.peek() {
        Some(quote @ ('"' | '\'')) => {
            scanner.advance();
            scanner.string(quote).ok()?
        }
        _ => scanner.until(&[')', ' ']).to_string(),
    };
    scanner.skip_space();
    if is_in_function {
        scanner.eat(")");
    }
    Some((url, scanner.rest().trim().to_string()))
}
