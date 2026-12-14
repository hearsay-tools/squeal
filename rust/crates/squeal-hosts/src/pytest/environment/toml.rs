//! Read the TOML options used by pytest and PDM. Keep key segments separate:
//! `python.use_venv` is a path, but `"python.use_venv"` is one literal key.
use super::shell_split;
use std::collections::BTreeMap;

type Options = BTreeMap<String, Vec<String>>;

pub(super) fn disables_venv(text: &str) -> bool {
    let Some(fields) = fields(text) else {
        return false;
    };
    let mut settings = fields
        .iter()
        .filter(|(path, _)| path == &["python", "use_venv"]);
    matches!(settings.next(), Some((_, Value::False))) && settings.next().is_none()
}

pub(super) fn parse(text: &str, project: bool) -> (bool, Options) {
    // Config selection looks for a header, even though its values can be inline.
    let holds = !project || holds_pytest(text);
    if !holds {
        return (false, Options::new());
    }
    let prefix: &[&str] = if project {
        &["tool", "pytest"]
    } else {
        &["pytest"]
    };
    let mut native = Options::new();
    let mut legacy = Options::new();
    let mut ini_only = true;
    for (path, value) in fields(text).unwrap_or_default() {
        if !path.iter().take(prefix.len()).eq(prefix.iter().copied()) {
            continue;
        }
        let tail = &path[prefix.len()..];
        ini_only &= tail.first().is_none_or(|k| k == "ini_options");
        let (options, key) = match tail {
            [key] => (&mut native, key),
            [ini, key] if ini == "ini_options" => (&mut legacy, key),
            _ => continue,
        };
        let args = match value {
            Value::Text(s) => shell_split(&s),
            Value::List(items) => Some(items),
            _ => None,
        };
        if let Some(args) = args {
            options.insert(key.clone(), args);
        }
    }
    (true, if ini_only { legacy } else { native })
}

fn holds_pytest(text: &str) -> bool {
    let mut active = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if let Some(table) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let table = table.split('.').map(str::trim).collect::<Vec<_>>();
            if table.starts_with(&["tool", "pytest"]) && table.len() > 2 {
                return true;
            }
            active = table == ["tool", "pytest"];
        } else if active && !line.is_empty() {
            return true;
        }
    }
    false
}

enum Value {
    False,
    Text(String),
    List(Vec<String>),
    Other,
}

type Fields = Vec<(Vec<String>, Value)>;

fn fields(mut rest: &str) -> Option<Fields> {
    let mut out = vec![];
    let mut table = vec![];
    rest = skip(rest);
    while !rest.is_empty() {
        if let Some(header) = rest.strip_prefix('[') {
            let array = header.starts_with('[');
            (table, rest) = key(header.strip_prefix('[').unwrap_or(header))?;
            rest = rest.strip_prefix(if array { "]]" } else { "]" })?;
            if array {
                table.push(String::new());
            }
            out.push((table.clone(), Value::Other));
        } else {
            rest = assignment(rest, &table, &mut out, 0)?;
        }
        let (suffix, next) = rest.split_once('\n').unwrap_or((rest, ""));
        if !suffix.trim().is_empty() && !suffix.trim_start().starts_with('#') {
            return None;
        }
        rest = skip(next);
    }
    Some(out)
}

fn key(mut rest: &str) -> Option<(Vec<String>, &str)> {
    let mut path = vec![];
    loop {
        rest = rest.trim_start_matches([' ', '\t']);
        if rest.starts_with(['\'', '"']) {
            let (name, tail) = quoted(rest)?;
            path.push(name);
            rest = tail;
        } else {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-'))
                .unwrap_or(rest.len());
            if end == 0 {
                return None;
            }
            path.push(rest[..end].into());
            rest = &rest[end..];
        }
        rest = rest.trim_start_matches([' ', '\t']);
        let Some(next) = rest.strip_prefix('.') else {
            return Some((path, rest));
        };
        rest = next;
    }
}

fn assignment<'a>(s: &'a str, table: &[String], out: &mut Fields, depth: usize) -> Option<&'a str> {
    let (keys, tail) = key(s)?;
    let mut path = table.to_owned();
    path.extend(keys);
    let raw = tail.strip_prefix('=')?.trim_start_matches([' ', '\t']);
    let (value, rest) = value(raw, &path, out, depth)?;
    out.push((path, value));
    Some(rest)
}

// Consume a whole value before looking for a comma or closing brace. In
// particular, quoted strings, arrays and comments can all contain commas.
fn value<'a>(
    s: &'a str,
    path: &[String],
    out: &mut Fields,
    depth: usize,
) -> Option<(Value, &'a str)> {
    if depth > 64 {
        return None;
    }
    if s.starts_with(['\'', '"']) {
        let (word, rest) = quoted(s)?;
        return Some((Value::Text(word), rest));
    }
    if let Some(mut rest) = s.strip_prefix('{') {
        loop {
            rest = skip(rest);
            if let Some(tail) = rest.strip_prefix('}') {
                return Some((Value::Other, tail));
            }
            rest = skip(assignment(rest, path, out, depth + 1)?);
            if let Some(tail) = rest.strip_prefix(',') {
                rest = tail;
            } else if !rest.starts_with('}') {
                return None;
            }
        }
    }
    if let Some(mut rest) = s.strip_prefix('[') {
        let mut words = Some(vec![]);
        loop {
            rest = skip(rest);
            if let Some(tail) = rest.strip_prefix(']') {
                return Some((words.map_or(Value::Other, Value::List), tail));
            }
            let (item, tail) = value(rest, &[], &mut vec![], depth + 1)?;
            if let Value::Text(word) = item {
                if let Some(list) = &mut words {
                    list.push(word);
                }
            } else {
                words = None;
            }
            rest = skip(tail);
            if let Some(tail) = rest.strip_prefix(',') {
                rest = tail;
            } else if !rest.starts_with(']') {
                return None;
            }
        }
    }
    let (atom, rest) = s.split_at(s.find([',', ']', '}', '#', '\n']).unwrap_or(s.len()));
    let v = match atom.trim() {
        "false" => Value::False,
        "true" | "nan" | "inf" => Value::Other,
        n if n.starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-') => Value::Other,
        _ => return None,
    };
    Some((v, rest))
}

fn skip(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if !s.starts_with('#') {
            return s;
        }
        s = s.split_once('\n').map_or("", |(_, rest)| rest);
    }
}

fn quoted(s: &str) -> Option<(String, &str)> {
    let q = s.chars().next()?;
    let n = if s.starts_with("\"\"\"") || s.starts_with("'''") {
        3
    } else {
        1
    };
    let mut rest = &s[n..];
    let mut out = String::new();
    while !rest.starts_with(&s[..n]) {
        let ch = rest.chars().next()?;
        rest = &rest[ch.len_utf8()..];
        if ch != '\\' || q == '\'' {
            out.push(ch);
            continue;
        }
        let escape = rest.chars().next()?;
        rest = &rest[escape.len_utf8()..];
        match escape {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'b' => out.push('\x08'),
            'f' => out.push('\x0c'),
            'u' | 'U' => {
                let len = if escape == 'u' { 4 } else { 8 };
                out.push(char::from_u32(
                    u32::from_str_radix(rest.get(..len)?, 16).ok()?,
                )?);
                rest = &rest[len..];
            }
            '\n' => rest = rest.trim_start(),
            other => out.push(other),
        }
    }
    if n == 3 {
        // The last three quotes close the string. Up to two before them are content.
        let tail = rest.trim_start_matches(q);
        let content = rest.len() - tail.len() - n;
        if content > 2 {
            return None;
        }
        out.push_str(&rest[..content]);
        return Some((out, tail));
    }
    Some((out, &rest[n..]))
}
