const MOST_DIGITS_OF_AN_ESCAPE: usize = 6;
const HEXADECIMAL: u32 = 16;
pub(crate) const COMMENT_START: &str = "/*";
pub(crate) const COMMENT_END: &str = "*/";
const MARKUP_COMMENT_START: &str = "<!--";
const MARKUP_COMMENT_END: &str = "-->";

pub(crate) struct Scanner<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(text: &'a str) -> Scanner<'a> {
        Scanner { text, position: 0 }
    }

    pub(crate) fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    pub(crate) fn is_at_end(&self) -> bool {
        self.position >= self.text.len()
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub(crate) fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.position += character.len_utf8();
        Some(character)
    }

    pub(crate) fn eat(&mut self, expected: &str) -> bool {
        let is_next = self.rest().starts_with(expected);
        if is_next {
            self.position += expected.len();
        }
        is_next
    }

    pub(crate) fn skip_space(&mut self) -> bool {
        let start = self.position;
        loop {
            if self.eat(COMMENT_START) {
                self.position = match self.rest().find(COMMENT_END) {
                    Some(end) => self.position + end + COMMENT_END.len(),
                    None => self.text.len(),
                };
            } else if self.peek().is_some_and(char::is_whitespace) {
                self.advance();
            } else if !(self.eat(MARKUP_COMMENT_START) || self.eat(MARKUP_COMMENT_END)) {
                return self.position > start;
            }
        }
    }

    pub(crate) fn name(&mut self) -> Option<String> {
        let mut name = String::new();
        while let Some(character) = self.peek() {
            if character == '\\' {
                self.advance();
                name.push(self.escaped_character()?);
            } else if character.is_alphanumeric()
                || character == '-'
                || character == '_'
                || !character.is_ascii()
            {
                name.push(character);
                self.advance();
            } else {
                break;
            }
        }
        (!name.is_empty()).then_some(name)
    }

    pub(crate) fn string(&mut self, quote: char) -> String {
        let mut value = String::new();
        while let Some(character) = self.advance() {
            if character == quote {
                break;
            }
            if character == '\\' {
                value.extend(self.escaped_character());
            } else {
                value.push(character);
            }
        }
        value
    }

    pub(crate) fn until(&mut self, stops: &[char]) -> &'a str {
        let start = self.position;
        let mut depth = 0usize;
        while let Some(character) = self.peek() {
            if depth == 0 && stops.contains(&character) {
                break;
            }
            if self.rest().starts_with(COMMENT_START) {
                self.skip_space();
                continue;
            }
            self.advance();
            match character {
                '"' | '\'' => {
                    self.string(character);
                }
                '\\' => {
                    self.advance();
                }
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        &self.text[start..self.position]
    }

    fn escaped_character(&mut self) -> Option<char> {
        let digits: String = self
            .rest()
            .chars()
            .take(MOST_DIGITS_OF_AN_ESCAPE)
            .take_while(char::is_ascii_hexdigit)
            .collect();
        if digits.is_empty() {
            return self.advance();
        }
        self.position += digits.len();
        if self.peek().is_some_and(char::is_whitespace) {
            self.advance();
        }
        char::from_u32(u32::from_str_radix(&digits, HEXADECIMAL).ok()?)
    }
}
