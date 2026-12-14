use super::Reader;

impl Reader<'_> {
    pub(super) fn quoted(&mut self, allow_multiline: bool) -> Option<String> {
        let q = self.rest.chars().next()?;
        let multi = self.rest.starts_with("\"\"\"") || self.rest.starts_with("'''");
        if multi && !allow_multiline {
            return None;
        }
        let marker = &self.rest[..if multi { 3 } else { 1 }];
        self.take(marker);
        if multi {
            self.newline();
        }
        let mut out = String::new();
        while !self.take(marker) {
            let c = self.char()?;
            let newline = c == '\n' || (c == '\r' && self.rest.starts_with('\n'));
            if matches!(c, '\x00'..='\x08' | '\x0a'..='\x1f' | '\x7f') && !(multi && newline) {
                return None;
            }
            if q == '\'' || c != '\\' {
                out.push(c);
                continue;
            }
            if multi && self.rest.starts_with([' ', '\t', '\r', '\n']) {
                self.space();
                if !self.newline() {
                    return None;
                }
                self.space();
                while self.newline() {
                    self.space();
                }
                continue;
            }
            let escape = self.char()?;
            out.push(match escape {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\x08',
                'f' => '\x0c',
                'e' => '\x1b',
                'x' | 'u' | 'U' => {
                    let n = match escape {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    };
                    let digits = self.rest.get(..n)?;
                    if !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return None;
                    }
                    let code = u32::from_str_radix(digits, 16).ok()?;
                    self.rest = &self.rest[n..];
                    char::from_u32(code)?
                }
                '\\' | '"' => escape,
                _ => return None,
            });
        }
        if multi {
            for _ in 0..2 {
                if self.rest.starts_with(q) {
                    out.push(self.char()?);
                }
            }
        }
        Some(out)
    }
    fn char(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }
}
