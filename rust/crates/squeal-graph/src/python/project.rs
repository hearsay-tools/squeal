//! Read the TOML shapes used for editable layouts, preserving quoted key
//! segments and arrays of tables. Numeric and date metadata are not inputs.
mod atom;
mod string;

use std::collections::BTreeMap;

pub(super) type Table = BTreeMap<String, Value>;
#[derive(Debug)]
pub(super) enum Value {
    Table(Table),
    // Read like a table, but later dotted keys cannot extend an inline value.
    Inline(Table),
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
        if let Self::Table(t) | Self::Inline(t) = self {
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

pub(super) fn parse(text: &str) -> Result<Value, String> {
    let mut reader = Reader {
        rest: text,
        reason: None,
    };
    reader.document().ok_or_else(|| {
        if let Some(reason) = reader.reason {
            return format!("Invalid TOML document: {reason}");
        }
        let line = text[..text.len() - reader.rest.len()].matches('\n').count() + 1;
        format!("invalid TOML at line {line}")
    })
}

struct Reader<'a> {
    rest: &'a str,
    reason: Option<&'static str>,
}
impl Reader<'_> {
    fn document(&mut self) -> Option<Value> {
        let mut doc = Value::default();
        let mut table = vec![];
        self.skip()?;
        while !self.rest.is_empty() {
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
            self.space();
            self.comment()?;
            if !self.rest.is_empty() && !self.newline() {
                return None;
            }
            self.skip()?;
        }
        Some(doc)
    }
    fn take(&mut self, prefix: &str) -> bool {
        if let Some(tail) = self.rest.strip_prefix(prefix) {
            self.rest = tail;
            true
        } else {
            false
        }
    }
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }
    fn newline(&mut self) -> bool {
        self.take("\r\n") || self.take("\n")
    }
    fn comment(&mut self) -> Option<()> {
        if self.take("#") {
            let end = self.rest.find(['\r', '\n']).unwrap_or(self.rest.len());
            if self.rest[..end]
                .bytes()
                .any(|b| matches!(b, 0..=8 | 10..=31 | 127))
            {
                return None;
            }
            self.rest = &self.rest[end..];
        }
        Some(())
    }
    fn skip(&mut self) -> Option<()> {
        loop {
            self.space();
            self.comment()?;
            if !self.newline() {
                return Some(());
            }
        }
    }
    fn key(&mut self) -> Option<Vec<String>> {
        let mut keys = vec![];
        loop {
            self.space();
            if self.rest.starts_with(['\'', '"']) {
                keys.push(self.quoted(false)?);
            } else {
                let n = self
                    .rest
                    .bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                    .count();
                if n == 0 {
                    return None;
                }
                keys.push(self.rest[..n].into());
                self.rest = &self.rest[n..];
            }
            self.space();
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
        self.space();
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
        if self.rest.starts_with(['\'', '"']) {
            return self.quoted(true).map(Value::Text);
        }
        if self.take("{") {
            let mut table = Value::default();
            self.skip()?;
            while !self.take("}") {
                self.assignment(&mut table, &[], depth + 1)?;
                self.skip()?;
                if !self.take(",") && !self.rest.starts_with('}') {
                    return None;
                }
                self.skip()?;
            }
            let Value::Table(entries) = table else {
                return None;
            };
            return Some(Value::Inline(entries));
        }
        if self.take("[") {
            let mut items = vec![];
            self.skip()?;
            while !self.take("]") {
                items.push(self.value(depth + 1)?);
                self.skip()?;
                if !self.take(",") && !self.rest.starts_with(']') {
                    return None;
                }
                self.skip()?;
            }
            return Some(Value::List(items));
        }
        let (atom, rest) = self.rest.split_at(
            self.rest
                .find([',', ']', '}', '#', '\r', '\n'])
                .unwrap_or(self.rest.len()),
        );
        self.rest = rest;
        atom::parse(atom.trim_end_matches([' ', '\t']))
            .inspect_err(|&reason| self.reason = Some(reason))
            .ok()
    }
}
