//! Project errors without passing lone UTF-16 halves through a UTF-8 conversion.
use super::super::{resolve, text};
use squeal_json::{JsString, Value, object};
use squeal_keys::{
    failure::SourceLocation,
    js::{is_js_whitespace, js_trim},
    volatile::{VtPattern, strip_vt_control},
};
use std::path::Path;

pub(super) fn location(
    root: &Path,
    base: &Path,
    at: &Value,
    offset: i64,
    fallback: Option<&str>,
) -> Option<SourceLocation> {
    let path = resolve(base, at["path"].as_str()?);
    let relative = path
        .strip_prefix(root)
        .ok()
        .filter(|p| !p.as_os_str().is_empty())
        .map(text)
        .or_else(|| fallback.map(str::to_owned))?;
    Some(SourceLocation {
        path: relative.into(),
        line: at["line"].as_i64()?.checked_add(offset)?,
        column: 1,
    })
}

/// Byte searches only find ASCII delimiters or well-formed paths. The view and
/// original have identical UTF-16 lengths even at each lone surrogate.
fn rewrite(
    value: &JsString,
    needle: &str,
    replacement: impl Fn(&str) -> Option<(String, usize)>,
) -> JsString {
    if needle.is_empty() {
        return value.clone();
    }
    let view = value.to_string_lossy();
    let mut at = 0;
    let mut result = JsString::new();
    let units: Vec<_> = value.units().collect();
    let mut offset = 0;
    for (i, _) in view.match_indices(needle) {
        if i < at {
            continue;
        }
        let end = i + needle.len();
        let Some((new, len)) = replacement(&view[end..]) else {
            continue;
        };
        let start = offset + view[at..i].encode_utf16().count();
        result.push_js(&JsString::from_utf16(units[offset..start].to_vec()));
        result.push_str(&new);
        at = end + len;
        offset = start + view[i..at].encode_utf16().count();
    }
    result.push_js(&JsString::from_utf16(units[offset..].to_vec()));
    result
}
fn scrub(value: &JsString, base: &Path, name: Option<&str>) -> JsString {
    let folder = name.map(|s| {
        s.chars()
            .take(30)
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect::<String>()
    });
    rewrite(value, &text(base), |rest| {
        if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || "_.-".contains(c)) {
            return None;
        }
        if let Some(folder) = &folder
            && let Some(numbered) = rest.strip_prefix('/').and_then(|s| s.strip_prefix(folder))
        {
            let digits = numbered.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0
                && numbered[digits..]
                    .chars()
                    .next()
                    .is_none_or(|c| is_js_whitespace(c) || "/'\"`):,".contains(c))
            {
                return Some((format!("<basetemp>/{folder}<n>"), 1 + folder.len() + digits));
            }
        }
        Some(("<basetemp>".into(), 0))
    })
}
fn stack(value: &JsString, root: &Path) -> JsString {
    let root = text(root);
    let mut s = strip_vt_control(value, VtPattern::Node24_21);
    for prefix in [format!("file://{root}/"), format!("{root}/")] {
        s = rewrite(&s, &prefix, |_| Some((String::new(), 0)));
    }
    rewrite(&s, &root, |_| Some((".".into(), 0)))
}
fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.".contains(c))
}
fn exception(message: JsString) -> (String, JsString) {
    let view = message.to_string_lossy();
    if let Some((name, _)) = view.split_once(": ")
        && identifier(name)
    {
        return (
            name.into(),
            message.slice(name.len() + 2, message.len_utf16()),
        );
    }
    ("Error".into(), message)
}
fn summary(value: &JsString, collection: bool) -> JsString {
    let s = value.to_string_lossy();
    if let Some(at) = s
        .rmatch_indices("E   ")
        .find_map(|(i, _)| (i == 0 || s.as_bytes()[i - 1] == b'\n').then_some(i + 4))
    {
        let line = s[at..].split('\n').next().unwrap();
        let leading = line.len() - line.trim_start_matches(is_js_whitespace).len();
        let start = s[..at + leading].encode_utf16().count();
        return value.slice(start, start + js_trim(line).encode_utf16().count());
    }
    if collection {
        value.slice(0, s.split('\n').next().unwrap().encode_utf16().count())
    } else {
        value.clone()
    }
}

pub(super) fn error(event: &Value, root: &Path, base: &Path, name: Option<&str>) -> Value {
    let collection = event["type"] == "collect";
    let default = JsString::from(if collection { "collection failed" } else { "" });
    let body = scrub(
        event["longrepr"].as_js_str().unwrap_or(&default),
        base,
        name,
    );
    let crash = &event["crash"];
    let message = crash["message"]
        .as_js_str()
        .map(|m| scrub(m, base, name))
        .unwrap_or_else(|| summary(&body, collection));
    let (mut kind, mut message) = exception(message);
    let stack = stack(&body, root);
    if collection {
        return object! {"name"=>kind,"message"=>message,"stack"=>stack,"location"=>Value::Null,"diff"=>Value::Null};
    }
    if kind == "Error"
        && let Some((where_, ty)) = body.to_string_lossy().trim_end().rsplit_once(": ")
        && identifier(ty)
        && where_
            .rsplit_once(':')
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    {
        kind = ty.to_owned();
    }
    let phase = event["when"].as_str().unwrap_or_default();
    if phase != "call" {
        let mut prefix = JsString::from(format!("[{phase}] "));
        prefix.push_js(&message);
        message = prefix;
    }
    let at = location(root, root, crash, 0, None)
        .map(|loc| object! {"path"=>loc.path,"line"=>loc.line,"column"=>1_i64});
    object! {
        "name" => kind, "message" => message,
        "stack" => (!body.is_empty()).then_some(stack),
        "location" => at, "diff" => Value::Null,
        "stage" => if phase == "call" { "body" } else { "hook" },
    }
}
