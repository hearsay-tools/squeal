//! The shared parser deliberately has JSON.parse semantics. Before editing
//! another program's file, check what those semantics would discard.
use super::{Node, Node::*, Object, Result, Value, parse, to_string};
use regex::Regex;
use std::sync::LazyLock;

// Compare exact decimal values, not the floating-point approximations.
// Equivalent spellings such as 0.500 and 5e-1 must still be editable.
fn decimal(token: &str) -> Option<(bool, String, i64)> {
    let negative = token.starts_with('-');
    let token = token.trim_start_matches('-');
    let (mantissa, exponent) = token.split_once(['e', 'E']).unwrap_or((token, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() {
        return Some((negative, String::new(), 0));
    }
    let shift = whole.len() as i64 - significant.len() as i64;
    let power = exponent.parse::<i64>().ok()?.checked_add(shift)?;
    Some((negative, significant.trim_start_matches('0').into(), power))
}

fn lossless(text: &str, doc: &Value) -> Result<()> {
    // Already valid JSON. Skip strings (including escaped quotes). Every
    // unquoted colon is one member; duplicate keys can only lower this count.
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""(?:[^"\\]|\\.)*"|:|-?[0-9][0-9.eE+-]*"#).unwrap());
    let mut keys = 0;
    for token in TOKEN.find_iter(text).map(|m| m.as_str()) {
        match token {
            ":" => keys += 1,
            s if s.starts_with('"') => (),
            _ => {
                let n = token.parse::<f64>()?;
                if !n.is_finite() || decimal(token) != decimal(&squeal_json::number(n)) {
                    return Err("cannot preserve a number; use an exact value or quote it as a string, then retry".into());
                }
            }
        }
    }
    if TOKEN
        .find_iter(&to_string(doc))
        .filter(|m| m.as_str() == ":")
        .count()
        != keys
    {
        return Err("duplicate JSON keys; remove the duplicates and retry".into());
    }
    Ok(())
}

pub(super) fn document(node: &Node) -> Result<Object> {
    match node {
        Missing => Ok(Object::new()),
        File(bytes, _) => {
            let text = std::str::from_utf8(bytes)?;
            let doc = parse(text)?;
            lossless(text, &doc)?;
            match doc {
                Value::Object(doc) => Ok(doc),
                _ => Err("expected an object".into()),
            }
        }
        Link(_) => Err("refusing to replace config symlink".into()),
    }
}
