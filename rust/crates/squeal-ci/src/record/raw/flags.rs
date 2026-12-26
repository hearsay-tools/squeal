//! `NODE_OPTIONS`, reporter flags and preload roots (018 D25).
use super::*;

pub(crate) fn tokenize(raw: &str) -> Option<Vec<String>> {
    let mut tokens = vec![];
    let mut token = String::new();
    let mut quoted = false;
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => token.push(chars.next()?),
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !token.is_empty() {
                    tokens.push(std::mem::take(&mut token))
                }
            }
            _ => token.push(c),
        }
    }
    if !token.is_empty() {
        tokens.push(token)
    }
    (!quoted).then_some(tokens)
}
fn recorder(p: &str) -> bool {
    if !p.starts_with('/') {
        return false;
    }
    if [
        "/dist/observe/recorder.cjs",
        "/dist/node-test/recorder.cjs",
        "/src/runners/observe/recorder.cjs",
        "/src/runners/node-test/runtime/recorder.cjs",
    ]
    .iter()
    .any(|tail| p.ends_with(tail))
    {
        return true;
    }
    matches!(p.rsplit('/').take(4).collect::<Vec<_>>().as_slice(),["recorder.cjs","observe"|"node-test",v,"squeal"] if !v.is_empty())
}
fn without(tokens: &[String], hooks: &[&str]) -> Vec<String> {
    let mut kept = Vec::new();
    let mut it = tokens.iter().peekable();
    while let Some(t) = it.next() {
        let (flag, inline) = split(t);
        if preload(flag)
            && let Some(value) = inline.or_else(|| it.peek().map(|s| s.as_str()))
        {
            let path = graph::file_path(value).unwrap_or_else(|| value.into());
            if hooks.contains(&path.as_str()) || recorder(&path) {
                if inline.is_none() {
                    it.next();
                }
                continue;
            }
        }
        kept.push(t.clone());
    }
    kept
}
/// `NODE_OPTIONS` without Squeal's recorders, `None` when they were all of it.
pub fn own_node_options(value: &str) -> Option<String> {
    let Some(tokens) = tokenize(value) else {
        return Some(value.into());
    };
    let kept = without(&tokens, &[]);
    if kept.len() == tokens.len() {
        return Some(value.into());
    }
    if kept.is_empty() {
        return None;
    }
    Some(
        kept.into_iter()
            .map(|s| {
                if s.contains([' ', '"']) {
                    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
                } else {
                    s
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}
fn split(token: &str) -> (&str, Option<&str>) {
    token
        .split_once('=')
        .map_or((token, None), |(flag, value)| (flag, Some(value)))
}
fn preload(flag: &str) -> bool {
    matches!(flag, "--require" | "-r" | "--import")
}
fn flags<'a>(tokens: &'a [&'a str]) -> impl Iterator<Item = (&'a str, Option<&'a str>)> {
    let mut it = tokens.iter().copied();
    std::iter::from_fn(move || {
        let (flag, v) = split(it.next()?);
        let value = match flag {
            "--test-isolation"
            | "--experimental-test-isolation"
            | "--test-name-pattern"
            | "--test-skip-pattern"
            | "--test-shard" => v.or_else(|| it.next()),
            _ => v,
        };
        Some((flag, value))
    })
}
fn refused(tokens: &[&str]) -> Option<String> {
    flags(tokens).find_map(|(flag, v)| match flag {
        "--test-isolation" | "--experimental-test-isolation" if v == Some("none") => {
            Some(format!("{flag}=none"))
        }
        "--test-name-pattern" | "--test-skip-pattern" | "--test-only" | "--watch" => {
            Some(flag.into())
        }
        _ => None,
    })
}
pub(super) fn options(header: &Value) -> Option<Value> {
    let value = header.get("nodeOptions")?;
    Some(match tokenize(text(value)) {
        None => Value::Null,
        Some(tokens) => Value::from(without(
            &tokens,
            &strings(&header["hooks"]).collect::<Vec<_>>(),
        )),
    })
}
pub(super) fn refusal(opts: Option<&Value>, argv: &[&str]) -> Option<String> {
    if opts.is_some_and(Value::is_null) {
        return Some("node --test ran with a NODE_OPTIONS Squeal cannot split as Node does: no test file recorded".into());
    }
    let why = opts
        .and_then(|v| refused(&strings(v).collect::<Vec<_>>()))
        .map(|s| format!("{s} from NODE_OPTIONS"))
        .or_else(|| refused(argv))?;
    Some(format!(
        "node --test ran with {why}, a run the daemon never makes: no test file recorded"
    ))
}
pub(super) fn shard(tokens: &[&str]) -> Value {
    let shard = flags(tokens)
        .filter(|(k, _)| *k == "--test-shard")
        .last()
        .and_then(|(_, v)| v);
    let pair = shard
        .and_then(|v| v.split_once('/'))
        .and_then(|(i, n)| Some((i.parse::<i64>().ok()?, n.parse::<i64>().ok()?)));
    let (index, count) = pair.filter(|(i, n)| *i >= 1 && i <= n).unwrap_or((1, 1));
    object! {"index"=>index,"count"=>count}
}
pub(super) fn preloads<'a>(tokens: &[&'a str]) -> HashSet<&'a str> {
    let mut it = tokens.iter().copied();
    let mut out = HashSet::new();
    while let Some(token) = it.next() {
        let (flag, value) = split(token);
        if preload(flag)
            && let Some(value) = value.or_else(|| it.next())
        {
            out.insert(value);
        }
    }
    out
}
