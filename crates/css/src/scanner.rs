const MOST_ESCAPE_DIGITS: usize = 6;
const HEXADECIMAL: u32 = 16;
pub(crate) const COMMENT_START: &str = "/*";
pub(crate) const COMMENT_END: &str = "*/";
const MARKUP_COMMENT_START: &str = "<!--";
const MARKUP_COMMENT_END: &str = "-->";
const LINE_ENDS: [char; 3] = ['\n', '\r', '\u{c}'];
const CARRIAGE_RETURN_LINE_FEED: &str = "\r\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BadString;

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

    pub(crate) fn string(&mut self, quote: char) -> Result<String, BadString> {
        let mut value = String::new();
        while let Some(character) = self.peek() {
            if LINE_ENDS.contains(&character) {
                return Err(BadString);
            }
            self.advance();
            if character == quote {
                break;
            }
            if character == '\\' {
                if !self.eat_line_end() {
                    value.extend(self.escaped_character());
                }
            } else {
                value.push(character);
            }
        }
        Ok(value)
    }

    pub(crate) fn until(&mut self, stops: &[char]) -> &'a str {
        let start = self.position;
        let _ = self.checked_until(stops);
        &self.text[start..self.position]
    }

    pub(crate) fn checked_until(&mut self, stops: &[char]) -> Result<&'a str, BadString> {
        let start = self.position;
        let mut has_bad_string = false;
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
                    has_bad_string |= self.string(character).is_err();
                }
                '\\' => {
                    self.advance();
                }
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if has_bad_string {
            return Err(BadString);
        }
        Ok(&self.text[start..self.position])
    }

    fn eat_line_end(&mut self) -> bool {
        if self.eat(CARRIAGE_RETURN_LINE_FEED) {
            return true;
        }
        let is_line_end = self
            .peek()
            .is_some_and(|character| LINE_ENDS.contains(&character));
        if is_line_end {
            self.advance();
        }
        is_line_end
    }

    fn escaped_character(&mut self) -> Option<char> {
        let digits: String = self
            .rest()
            .chars()
            .take(MOST_ESCAPE_DIGITS)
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
