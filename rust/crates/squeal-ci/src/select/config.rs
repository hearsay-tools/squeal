//! A config change outside path rules, reporting and ci.proof re-keys every file.
use super::items;
use squeal_json::{JsString, Value, array, object, parse, quote_js, to_string};
use squeal_keys::digest::sha256_text;
use squeal_policy::InputMatcher;

pub(super) const FILE: &str = "squeal.config.json";
pub(super) const TRIGGER: &str = "global-trigger: squeal.config.json";

pub(super) struct Config {
    pub hash: Option<String>,
    pub inputs: Result<Value, String>,
    pub rules: Option<Vec<Rule>>,
    pub prefix: String,
}
impl Config {
    pub fn parse(raw: Option<&str>) -> Self {
        let v = raw.map_or_else(|| object! {}, |s| parse(s).unwrap_or(Value::Null));
        let prefix = v["shared"]["ref"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("refs/squeal")
            .to_owned();
        let hash = v
            .as_object()
            .map(|_| sha256_text(&canonical(&v, Level::Root)));
        let inputs = load_inputs(raw, &v);
        let rules = inputs.as_ref().ok().and_then(rules);
        Self {
            hash,
            rules,
            prefix,
            inputs,
        }
    }
}

enum Level {
    Root,
    Ci,
    Other,
}
fn canonical(v: &Value, level: Level) -> String {
    match v {
        Value::Array(a) => {
            let list = a
                .iter()
                .map(|x| canonical(x, Level::Other))
                .collect::<Vec<_>>();
            format!("[{}]", list.join(","))
        }
        Value::Object(o) => {
            let mut entries = o.iter().collect::<Vec<_>>();
            entries.sort_by(|(a, _), (b, _)| a.units().cmp(b.units()));
            let mut pairs = Vec::new();
            for (key, value) in entries {
                let item = match (&level, key.as_str()) {
                    (Level::Root, Some("inputs" | "coverage" | "lint" | "complexity"))
                    | (Level::Ci, Some("proof")) => continue,
                    (Level::Root, Some("ci")) => {
                        let ci = canonical(value, Level::Ci);
                        if ci == "{}" {
                            continue;
                        }
                        ci
                    }
                    _ => canonical(value, Level::Other),
                };
                pairs.push(format!("{}:{item}", quote_js(key)));
            }
            format!("{{{}}}", pairs.join(","))
        }
        _ => to_string(v),
    }
}

pub(super) struct Rule {
    tests: Option<InputMatcher>,
    pub inputs: InputMatcher,
    pub globs: Value,
}
impl Rule {
    fn new(test: Option<&JsString>, list: &Value) -> Option<Self> {
        let tests = match test {
            Some(g) if g.as_str()?.starts_with('!') => return None,
            Some(g) => Some(InputMatcher::new([g]).ok()?),
            None => None,
        };
        list.as_array()?;
        let globs = items(list)
            .iter()
            .map(Value::as_js_str)
            .collect::<Option<Vec<_>>>()?;
        let inputs = InputMatcher::new(globs).ok()?;
        Some(Self {
            tests,
            inputs,
            globs: list.clone(),
        })
    }
    pub fn applies(&self, path: &str) -> bool {
        self.tests.as_ref().is_none_or(|m| m.matches(path))
    }
}
pub(super) fn rules(v: &Value) -> Option<Vec<Rule>> {
    if v.as_array().is_some() {
        return Some(vec![Rule::new(None, v)?]);
    }
    v.as_object()?
        .iter()
        .map(|(g, list)| Rule::new(Some(g), list))
        .collect()
}

fn load_inputs(raw: Option<&str>, v: &Value) -> Result<Value, String> {
    if v.as_object().is_none() {
        if let Some(reason) =
            squeal_policy::json_parse_error(&raw.unwrap_or("").encode_utf16().collect::<Vec<_>>())
        {
            return Err(format!("{FILE} is not valid JSON ({reason})"));
        }
        return Err(format!("{FILE} is not a JSON object"));
    }
    let Some(inputs) = v.get("inputs") else {
        return Ok(array![]);
    };
    let lists = if let Some(o) = inputs.as_object() {
        o.iter().map(|(_, list)| list).collect::<Vec<_>>()
    } else {
        vec![inputs]
    };
    if lists.iter().any(|v| {
        !v.as_array()
            .is_some_and(|a| a.iter().all(|s| s.as_js_str().is_some()))
    }) {
        return Err(format!(
            r#"{FILE}: "inputs" is neither a list of globs nor a map of them"#
        ));
    }
    for list in lists {
        InputMatcher::new(items(list).iter().filter_map(Value::as_js_str))
            .map_err(|why| format!(r#"{FILE}: "inputs": has a glob Squeal cannot use: {why}"#))?;
    }
    if let Some(o) = inputs.as_object() {
        for (k, _) in o.iter() {
            if k.as_str().is_some_and(|s| s.starts_with('!')) {
                return Err(format!(
                    r#"{FILE}: "inputs": squeal: negated input glob is not supported: {k}"#
                ));
            }
            InputMatcher::new([k]).map_err(|why| format!(r#"{FILE}: "inputs": {why}"#))?;
        }
    }
    Ok(inputs.clone())
}
