//! The message of the `SyntaxError` `JSON.parse` throws, as V8 words it (`src/json/json-parser.cc`
//! and its message templates). TypeScript puts it in the problem `not valid JSON (<message>)`.
//!
//! A scanner over the text's UTF-16 code units that stops where V8's parser stops: positions are
//! code units, lines break at `\n`, `\r` and `\r\n`. Node 22.19 and 26.13 give the same messages
//! (`test/contracts/policy/README.md`). It decides only where and why the text is not JSON; the
//! value comes from `squeal_json::parse`.

use squeal_json::JsString;

/// The message `JSON.parse(text)` throws, or `None` when the text is JSON.
pub(crate) fn parse_error(text: &[u16]) -> Option<JsString> {
    Scanner { s: text, at: 0 }.json().err()
}

#[derive(Clone, Copy, PartialEq)]
enum Token {
    String,
    Number,
    False,
    True,
    Null,
    Whitespace,
    Colon,
    Comma,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Illegal,
    End,
}

/// V8's `one_char_json_tokens`: a code unit above Latin-1 is illegal.
fn token_of(unit: u16) -> Token {
    match unit {
        0x22 => Token::String,
        0x30..=0x39 | 0x2D => Token::Number,
        0x66 => Token::False,
        0x74 => Token::True,
        0x6E => Token::Null,
        0x20 | 0x09 | 0x0D | 0x0A => Token::Whitespace,
        0x3A => Token::Colon,
        0x2C => Token::Comma,
        0x5B => Token::LBrack,
        0x5D => Token::RBrack,
        0x7B => Token::LBrace,
        0x7D => Token::RBrace,
        _ => Token::Illegal,
    }
}

/// The message templates that name a position.
#[derive(Clone, Copy)]
enum Template {
    PropertyNameOrBrace,
    DoubleQuotedName,
    ColonAfterName,
    CommaOrBrace,
    CommaOrBracket,
    NoNumberAfterMinus,
    UnterminatedFraction,
    ExponentWithoutNumber,
    UnterminatedString,
    ControlCharacter,
    BadEscape,
    BadUnicodeEscape,
    AfterJson,
    UnexpectedNumber,
    UnexpectedString,
}

impl Template {
    fn text(self) -> &'static str {
        match self {
            Self::PropertyNameOrBrace => "Expected property name or '}' in JSON",
            Self::DoubleQuotedName => "Expected double-quoted property name in JSON",
            Self::ColonAfterName => "Expected ':' after property name in JSON",
            Self::CommaOrBrace => "Expected ',' or '}' after property value in JSON",
            Self::CommaOrBracket => "Expected ',' or ']' after array element in JSON",
            Self::NoNumberAfterMinus => "No number after minus sign in JSON",
            Self::UnterminatedFraction => "Unterminated fractional number in JSON",
            Self::ExponentWithoutNumber => "Exponent part is missing a number in JSON",
            Self::UnterminatedString => "Unterminated string in JSON",
            Self::ControlCharacter => "Bad control character in string literal in JSON",
            Self::BadEscape => "Bad escaped character in JSON",
            Self::BadUnicodeEscape => "Bad Unicode escape in JSON",
            Self::AfterJson => "Unexpected non-whitespace character after JSON",
            Self::UnexpectedNumber => "Unexpected number in JSON",
            Self::UnexpectedString => "Unexpected string in JSON",
        }
    }
}

/// `kMaxContextCharacters`: the code units of context on each side of an unexpected token.
const CONTEXT: usize = 10;

/// V8's `IsSpecialString`: a whole text `String(value)` gives for a non-JSON value.
const SPECIAL: [&str; 4] = ["[object Object]", "undefined", "Infinity", "NaN"];

#[derive(Clone, Copy)]
enum Open {
    Array,
    Object,
}

struct Scanner<'a> {
    s: &'a [u16],
    at: usize,
}

type Scan = Result<(), JsString>;

impl Scanner<'_> {
    fn current(&self) -> Option<u16> {
        self.s.get(self.at).copied()
    }

    fn peek(&self) -> Token {
        self.current().map_or(Token::End, token_of)
    }

    fn is_digit(&self) -> bool {
        self.current().is_some_and(|c| (0x30..=0x39).contains(&c))
    }

    fn skip_whitespace(&mut self) {
        while self.peek() == Token::Whitespace {
            self.at += 1;
        }
    }

    /// `Check`: past whitespace, consumes `token` when it is next.
    fn check(&mut self, token: Token) -> bool {
        self.skip_whitespace();
        let next = self.peek() == token;
        if next && token != Token::End {
            self.at += 1;
        }
        next
    }

    /// `Expect`, with no whitespace skipped: `token` is next or the error is `template`.
    fn expect(&mut self, token: Token, template: Template) -> Scan {
        if self.peek() != token {
            return Err(self.report(self.peek(), Some(template)));
        }
        self.at += 1;
        Ok(())
    }

    /// `ExpectNext`: past whitespace, `token` is next or the error is `template`.
    fn expect_next(&mut self, token: Token, template: Template) -> Scan {
        self.skip_whitespace();
        self.expect(token, template)
    }

    /// `ParseJson`: one value, then only whitespace.
    fn json(&mut self) -> Scan {
        let mut open: Vec<Open> = Vec::new();
        'value: loop {
            self.skip_whitespace();
            match self.peek() {
                Token::String => {
                    self.at += 1;
                    self.string()?;
                }
                Token::Number => self.number()?,
                Token::LBrace => {
                    self.at += 1;
                    if !self.check(Token::RBrace) {
                        open.push(Open::Object);
                        self.property(Template::PropertyNameOrBrace)?;
                        continue 'value;
                    }
                }
                Token::LBrack => {
                    self.at += 1;
                    if !self.check(Token::RBrack) {
                        open.push(Open::Array);
                        continue 'value;
                    }
                }
                Token::True => self.literal("true")?,
                Token::False => self.literal("false")?,
                Token::Null => self.literal("null")?,
                other => return Err(self.report(other, None)),
            }
            loop {
                match open.last() {
                    None => {
                        if self.check(Token::End) {
                            return Ok(());
                        }
                        return Err(self.report(self.peek(), Some(Template::AfterJson)));
                    }
                    Some(Open::Object) => {
                        if self.check(Token::Comma) {
                            self.property(Template::DoubleQuotedName)?;
                            continue 'value;
                        }
                        self.expect(Token::RBrace, Template::CommaOrBrace)?;
                    }
                    Some(Open::Array) => {
                        if self.check(Token::Comma) {
                            continue 'value;
                        }
                        self.expect(Token::RBrack, Template::CommaOrBracket)?;
                    }
                }
                open.pop();
            }
        }
    }

    /// A property's key and colon; its value comes next.
    fn property(&mut self, no_key: Template) -> Scan {
        self.expect_next(Token::String, no_key)?;
        self.string()?;
        self.expect_next(Token::Colon, Template::ColonAfterName)
    }

    /// `ScanJsonString`, from just after the opening quote.
    fn string(&mut self) -> Scan {
        loop {
            let Some(c) = self.current() else {
                return Err(self.report(Token::Illegal, Some(Template::UnterminatedString)));
            };
            match c {
                0x22 => {
                    self.at += 1;
                    return Ok(());
                }
                0x5C => {
                    self.at += 1;
                    self.escape()?;
                }
                0x00..=0x1F => {
                    return Err(self.report(Token::Illegal, Some(Template::ControlCharacter)));
                }
                _ => self.at += 1,
            }
        }
    }

    /// The escape after a backslash; past it on success.
    fn escape(&mut self) -> Scan {
        let Some(c) = self.current() else {
            return Err(self.unexpected_character());
        };
        match c {
            0x100.. => Err(self.unexpected_character()),
            0x22 | 0x5C | 0x2F | 0x62 | 0x66 | 0x6E | 0x72 | 0x74 => {
                self.at += 1;
                Ok(())
            }
            0x75 => {
                for _ in 0..4 {
                    self.at += 1;
                    if !self.current().is_some_and(|c| {
                        char::from_u32(c.into()).is_some_and(|c| c.is_ascii_hexdigit())
                    }) {
                        return Err(self.report(Token::Illegal, Some(Template::BadUnicodeEscape)));
                    }
                }
                self.at += 1;
                Ok(())
            }
            _ => Err(self.report(Token::Illegal, Some(Template::BadEscape))),
        }
    }

    /// `ParseJsonNumber`, from the minus sign or first digit.
    fn number(&mut self) -> Scan {
        if self.current() == Some(0x2D) {
            self.at += 1;
            if self.current().is_none() {
                return Err(self.report(Token::End, Some(Template::NoNumberAfterMinus)));
            }
        }
        if self.current() == Some(0x30) {
            self.at += 1;
            if self.is_digit() {
                return Err(self.report(Token::Number, None));
            }
        } else {
            let start = self.at;
            self.digits();
            if self.at == start {
                return Err(self.report(Token::Illegal, Some(Template::NoNumberAfterMinus)));
            }
        }
        if self.current() == Some(0x2E) {
            self.at += 1;
            if !self.is_digit() {
                return Err(self.report(Token::Illegal, Some(Template::UnterminatedFraction)));
            }
            self.digits();
        }
        if matches!(self.current(), Some(0x65 | 0x45)) {
            self.at += 1;
            if matches!(self.current(), Some(0x2B | 0x2D)) {
                self.at += 1;
            }
            if !self.is_digit() {
                return Err(self.report(Token::Illegal, Some(Template::ExponentWithoutNumber)));
            }
            self.digits();
        }
        Ok(())
    }

    fn digits(&mut self) {
        while self.is_digit() {
            self.at += 1;
        }
    }

    /// `ScanLiteral`: `word`, whose first letter is current.
    fn literal(&mut self, word: &str) -> Scan {
        let word: Vec<u16> = word.encode_utf16().collect();
        let remaining = self.s.len() - self.at;
        if self.s[self.at..].starts_with(&word) {
            self.at += word.len();
            return Ok(());
        }
        self.at += 1;
        for expected in word.iter().skip(1).take(remaining - 1) {
            if self.current() != Some(*expected) {
                return Err(self.unexpected_character());
            }
            self.at += 1;
        }
        Err(self.report(Token::End, None))
    }

    /// `ReportUnexpectedCharacter`: the current code unit, or the end, as a token.
    fn unexpected_character(&self) -> JsString {
        let token = match self.current() {
            None => Token::End,
            Some(c) if c <= 0xFF => token_of(c),
            Some(_) => Token::Illegal,
        };
        self.report(token, None)
    }

    /// `ReportUnexpectedToken`: the message for `token` at the current position.
    fn report(&self, token: Token, template: Option<Template>) -> JsString {
        let template = match (template, token) {
            (Some(template), _) => template,
            (None, Token::End) => return "Unexpected end of JSON input".into(),
            (None, Token::Number) => Template::UnexpectedNumber,
            (None, Token::String) => Template::UnexpectedString,
            (None, _) => return self.unexpected_token(),
        };
        let (line, column) = self.location();
        format!(
            "{} at position {} (line {line} column {column})",
            template.text(),
            self.at
        )
        .into()
    }

    /// V8's `CalculateFileLocation`: `\r\n` is one line break, `\r` and `\n` each one.
    fn location(&self) -> (usize, usize) {
        let (mut line, mut line_start, mut i) = (1, 0, 0);
        while i < self.at {
            if self.s[i] == 0x0D && i + 1 < self.at && self.s[i + 1] == 0x0A {
                i += 1;
            }
            if matches!(self.s[i], 0x0D | 0x0A) {
                line += 1;
                line_start = i + 1;
            }
            i += 1;
        }
        (line, 1 + i - line_start)
    }

    /// The message for an unexpected character, quoting the text around it.
    fn unexpected_token(&self) -> JsString {
        let whole = JsString::from_utf16(self.s.to_vec());
        if SPECIAL.iter().any(|special| whole == *special) {
            return crate::text::js!("\"", whole, "\" is not valid JSON");
        }
        let (at, len) = (self.at, self.s.len());
        let token = JsString::from_utf16(vec![self.s[at]]);
        let (before, from, to, after) = if len < 2 * CONTEXT + 1 {
            ("\"", 0, len, "\"")
        } else if at < CONTEXT {
            ("\"", 0, at + CONTEXT, "\"...")
        } else if at < len - CONTEXT {
            ("...\"", at - CONTEXT, at + CONTEXT, "\"...")
        } else {
            ("...\"", at - CONTEXT, len, "\"")
        };
        let context = JsString::from_utf16(self.s[from..to].to_vec());
        crate::text::js!(
            "Unexpected token '",
            token,
            "', ",
            before,
            context,
            after,
            " is not valid JSON"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_error;

    fn error(text: &str) -> Option<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        parse_error(&units).map(|m| m.to_string())
    }

    #[test]
    fn json_has_no_error() {
        for text in [
            "{}",
            " [1, -0.5e+3, \"a\\u00e9\", true, false, null] ",
            "0",
            "{\"a\":{}}",
        ] {
            assert_eq!(error(text), None, "{text}");
        }
    }

    #[test]
    fn words_errors_as_node_26_and_22() {
        // Node 26.13.0 and 22.19.0, `JSON.parse(text)` (`/tmp` probes, 2026-12-11).
        let cases = [
            ("", "Unexpected end of JSON input"),
            (
                "{",
                "Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            ),
            ("[1,]", "Unexpected token ']', \"[1,]\" is not valid JSON"),
            (
                "01",
                "Unexpected number in JSON at position 1 (line 1 column 2)",
            ),
            ("\"\\", "Unexpected end of JSON input"),
            ("NaN", "\"NaN\" is not valid JSON"),
            (
                "{\"a\":1}\r\n\r,",
                "Unexpected non-whitespace character after JSON at position 10 (line 3 column 1)",
            ),
            (
                "  \t {\"aaaaaaaaaaaa\": 1, \"b\": tx }",
                "Unexpected token 'x', ...\" 1, \"b\": tx }\" is not valid JSON",
            ),
        ];
        for (text, message) in cases {
            assert_eq!(error(text).as_deref(), Some(message), "{text:?}");
        }
    }
}
