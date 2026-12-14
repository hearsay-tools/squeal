//! Read the TOML shapes used for editable layouts, preserving quoted key
//! segments and arrays of tables. Numeric and date metadata are not inputs.
use std::collections::BTreeMap;

pub(super) type Table = BTreeMap<String, Value>;
#[derive(Debug)]
pub(super) enum Value {
    Table(Table),
    List(Vec<Value>),
    Text(String),
    Bool(bool),
    Other,
}

impl Default for Value {
    fn default() -> Self {
        Self::Table(Table::new())
    }
}
impl Value {
    pub fn get(&self, path: &str) -> Option<&Self> {
        path.split('.')
            .try_fold(self, |at, key| at.table()?.get(key))
    }
    pub fn table(&self) -> Option<&Table> {
        if let Self::Table(t) = self {
            Some(t)
        } else {
            None
        }
    }
    pub fn text(&self) -> Option<&str> {
        if let Self::Text(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn string(&self, key: &str) -> Option<&str> {
        self.get(key)?.text()
    }
    pub fn list(&self) -> &[Self] {
        if let Self::List(v) = self { v } else { &[] }
    }
    pub fn strings(&self, key: &str) -> Vec<&str> {
        self.get(key)
            .map_or(&[][..], Self::list)
            .iter()
            .filter_map(Self::text)
            .collect()
    }
    pub fn flag(&self, key: &str) -> Option<bool> {
        if let Self::Bool(b) = self.get(key)? {
            Some(*b)
        } else {
            None
        }
    }
    fn descend(&mut self, keys: &[String]) -> Option<&mut Table> {
        let mut at = self;
        for k in keys {
            let Self::Table(t) = at else { return None };
            at = t.entry(k.clone()).or_default();
            if let Self::List(items) = at {
                at = items.last_mut()?;
            }
        }
        if let Self::Table(t) = at {
            Some(t)
        } else {
            None
        }
    }
}

pub(super) fn parse(text: &str) -> Result<Value, usize> {
    let mut reader = Reader(text);
    reader
        .document()
        .ok_or_else(|| text[..text.len() - reader.0.len()].matches('\n').count() + 1)
}

struct Reader<'a>(&'a str);
impl Reader<'_> {
    fn document(&mut self) -> Option<Value> {
        let mut doc = Value::default();
        let mut table = vec![];
        self.skip();
        while !self.0.is_empty() {
            if self.take("[") {
                let array = self.take("[");
                table = self.key()?;
                if !self.take(if array { "]]" } else { "]" }) {
                    return None;
                }
                if array {
                    let (name, parent) = table.split_last()?;
                    let row = doc
                        .descend(parent)?
                        .entry(name.clone())
                        .or_insert_with(|| Value::List(vec![]));
                    let Value::List(items) = row else {
                        return None;
                    };
                    items.push(Value::default());
                }
                doc.descend(&table)?;
            } else {
                self.assignment(&mut doc, &table, 0)?;
            }
            let (tail, next) = self.0.split_once('\n').unwrap_or((self.0, ""));
            if !tail.trim().is_empty() && !tail.trim_start().starts_with('#') {
                return None;
            }
            self.0 = next;
            self.skip();
        }
        Some(doc)
    }
    fn take(&mut self, prefix: &str) -> bool {
        if let Some(tail) = self.0.strip_prefix(prefix) {
            self.0 = tail;
            true
        } else {
            false
        }
    }
    fn skip(&mut self) {
        loop {
            self.0 = self.0.trim_start();
            if !self.0.starts_with('#') {
                return;
            }
            self.0 = self.0.split_once('\n').map_or("", |(_, tail)| tail);
        }
    }
    fn key(&mut self) -> Option<Vec<String>> {
        let mut keys = vec![];
        loop {
            self.0 = self.0.trim_start_matches([' ', '\t']);
            if self.0.starts_with(['\'', '"']) {
                keys.push(self.quoted()?);
            } else {
                let n = self
                    .0
                    .bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                    .count();
                if n == 0 {
                    return None;
                }
                keys.push(self.0[..n].into());
                self.0 = &self.0[n..];
            }
            self.0 = self.0.trim_start_matches([' ', '\t']);
            if keys.len() > 64 {
                return None;
            }
            if !self.take(".") {
                return Some(keys);
            }
        }
    }
    fn assignment(&mut self, doc: &mut Value, table: &[String], depth: usize) -> Option<()> {
        let mut path = table.to_vec();
        path.extend(self.key()?);
        if !self.take("=") || path.len() + depth > 64 {
            return None;
        }
        self.0 = self.0.trim_start_matches([' ', '\t']);
        let key = path.pop()?;
        let value = self.value(depth + path.len() + 1)?;
        doc.descend(&path)?
            .insert(key, value)
            .is_none()
            .then_some(())
    }
    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > 64 {
            return None;
        }
        if self.0.starts_with(['\'', '"']) {
            return self.quoted().map(Value::Text);
        }
        if self.take("{") {
            let mut table = Value::default();
            self.skip();
            while !self.take("}") {
                self.assignment(&mut table, &[], depth + 1)?;
                self.skip();
                if !self.take(",") && !self.0.starts_with('}') {
                    return None;
                }
                self.skip();
            }
            return Some(table);
        }
        if self.take("[") {
            let mut items = vec![];
            self.skip();
            while !self.take("]") {
                items.push(self.value(depth + 1)?);
                self.skip();
                if !self.take(",") && !self.0.starts_with(']') {
                    return None;
                }
                self.skip();
            }
            return Some(Value::List(items));
        }
        let (atom, rest) = self.0.split_at(
            self.0
                .find([',', ']', '}', '#', '\n'])
                .unwrap_or(self.0.len()),
        );
        self.0 = rest;
        match atom.trim() {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            "nan" | "inf" => Some(Value::Other),
            s if s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+')) => {
                Some(Value::Other)
            }
            _ => None,
        }
    }
    fn quoted(&mut self) -> Option<String> {
        let q = self.0.chars().next()?;
        let multi = self.0.starts_with("\"\"\"") || self.0.starts_with("'''");
        let marker = &self.0[..if multi { 3 } else { 1 }];
        self.take(marker);
        if multi && !self.take("\r\n") {
            self.take("\n");
        }
        let mut out = String::new();
        while !self.take(marker) {
            let c = self.char()?;
            if !multi && c == '\n' {
                return None;
            }
            if q == '\'' || c != '\\' {
                out.push(c);
                continue;
            }
            let escape = self.char()?;
            out.push(match escape {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' => '\x08',
                'f' => '\x0c',
                'u' | 'U' => {
                    let n = if escape == 'u' { 4 } else { 8 };
                    let code = u32::from_str_radix(self.0.get(..n)?, 16).ok()?;
                    self.0 = &self.0[n..];
                    char::from_u32(code)?
                }
                '\n' | '\r' | ' ' | '\t' if multi => {
                    self.0 = self.0.trim_start();
                    continue;
                }
                '\\' | '"' => escape,
                _ => return None,
            });
        }
        if multi {
            for _ in 0..2 {
                if self.0.starts_with(q) {
                    out.push(self.char()?);
                }
            }
        }
        Some(out)
    }
    fn char(&mut self) -> Option<char> {
        let c = self.0.chars().next()?;
        self.0 = &self.0[c.len_utf8()..];
        Some(c)
    }
}
