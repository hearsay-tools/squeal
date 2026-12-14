//! Read pytest's string and string-array options, not unrelated project metadata.
//! pytest itself diagnoses invalid TOML at execution.
use super::shell_split;
use std::collections::BTreeMap;

type Options = BTreeMap<String, Vec<String>>;
pub(super) fn parse(text: &str, project: bool) -> (bool, Options) {
    let prefix = if project { "tool.pytest" } else { "pytest" };
    let ini = format!("{prefix}.ini_options");
    let mut holds = !project;
    let mut table = String::new();
    let mut native = Options::new();
    let mut legacy = Options::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            table = line
                .split('#')
                .next()
                .unwrap()
                .trim()
                .trim_matches(['[', ']'])
                .split('.')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(".");
            holds |= table.starts_with(&format!("{prefix}."));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches(['\'', '"']);
        let mut raw = value.trim_start().to_owned();
        let mut values = strings(&raw);
        while matches!(values, Read::More) {
            let Some(next) = lines.next() else { break };
            raw.push('\n');
            raw.push_str(next);
            values = strings(&raw);
        }
        if table != prefix && table != ini {
            continue;
        }
        holds = true;
        if let Read::Done(args) = values {
            let options = if table == ini {
                &mut legacy
            } else {
                &mut native
            };
            options.insert(key.into(), args);
        }
    }
    (holds, if native.is_empty() { legacy } else { native })
}

enum Read {
    More,
    Other,
    Done(Vec<String>),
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
fn strings(raw: &str) -> Read {
    let array = raw.starts_with('[');
    let mut rest = raw.strip_prefix('[').unwrap_or(raw);
    let mut out = vec![];
    loop {
        rest = skip(rest);
        if array && rest.starts_with(']') {
            return Read::Done(out);
        }
        if array && rest.is_empty() {
            return Read::More;
        }
        if !rest.starts_with(['\'', '"']) {
            return Read::Other;
        }
        let Some((word, tail)) = quoted(rest) else {
            return Read::More;
        };
        if !array {
            return shell_split(&word).map_or(Read::Other, Read::Done);
        }
        out.push(word);
        rest = skip(tail);
        if let Some(next) = rest.strip_prefix(',') {
            rest = next;
        } else if !rest.is_empty() && !rest.starts_with(']') {
            return Read::Other;
        }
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
    Some((out, &rest[n..]))
}
