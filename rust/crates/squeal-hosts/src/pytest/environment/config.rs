use super::optional;
use squeal_keys::js::is_js_whitespace;
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq)]
pub struct Config {
    pub path: PathBuf,
    pub fallback: bool,
    pub text: String,
    values: BTreeMap<String, Vec<String>>,
}
impl Config {
    pub fn args(&self, key: &str) -> &[String] {
        self.get(key).unwrap_or_default()
    }
    pub fn get(&self, key: &str) -> Option<&[String]> {
        self.values.get(key).map(Vec::as_slice)
    }
    pub fn rootdir(&self) -> &Path {
        self.path.parent().unwrap()
    }
}

pub fn find_config(root: &Path, cwd: &Path) -> io::Result<Option<Config>> {
    let mut fallback = None;
    for dir in cwd.ancestors().take_while(|d| d.starts_with(root)) {
        for name in [
            "pytest.toml",
            ".pytest.toml",
            "pytest.ini",
            ".pytest.ini",
            "pyproject.toml",
            "tox.ini",
            "setup.cfg",
        ] {
            let path = dir.join(name);
            if !path.is_file() {
                continue;
            }
            let Some(text) = optional(&path)? else {
                continue;
            };
            let (holds, values) = if name.ends_with(".toml") {
                super::toml::parse(&text, name == "pyproject.toml")
            } else {
                ini(&text, name)
            };
            let config = Config {
                path,
                text,
                values,
                fallback: !holds,
            };
            if holds {
                return Ok(Some(config));
            }
            if fallback.is_none() && name == "pyproject.toml" {
                fallback = Some(config);
            }
        }
    }
    Ok(fallback)
}

fn ini(text: &str, name: &str) -> (bool, BTreeMap<String, Vec<String>>) {
    let section = if name == "setup.cfg" {
        "[tool:pytest]"
    } else {
        "[pytest]"
    };
    let mut active = false;
    let mut holds = name.ends_with("pytest.ini");
    let mut values = BTreeMap::new();
    let mut last: Option<&mut String> = None;
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
    {
        if line.is_empty() || line.trim_start().starts_with(['#', ';']) {
            continue;
        }
        if line.starts_with('[') {
            active = line.split(['#', ';']).next().unwrap().trim_end() == section;
            if active {
                values.clear();
                holds = true;
            }
            last = None;
        } else if active && line.starts_with(char::is_whitespace) {
            if let Some(value) = last.as_mut() {
                value.push('\n');
                value.push_str(line.trim());
            }
        } else if active && let Some((key, value)) = line.split_once(['=', ':']) {
            let value_ref = values.entry(key.trim().to_owned()).or_default();
            *value_ref = value.trim().to_owned();
            last = Some(value_ref);
        }
    }
    (
        holds,
        values
            .into_iter()
            .filter_map(|(k, v)| Some((k, shell_split(&v)?)))
            .collect(),
    )
}

/// POSIX shlex splitting for options, never shell execution.
pub fn shell_split(text: &str) -> Option<Vec<String>> {
    let mut words = vec![];
    let mut chars = text.chars().peekable();
    let mut word: Option<String> = None;
    while let Some(c) = chars.next() {
        if is_js_whitespace(c) {
            words.extend(word.take());
            continue;
        }
        let out = word.get_or_insert_with(String::new);
        match c {
            '\'' | '"' => loop {
                let ch = chars.next()?;
                if ch == c {
                    break;
                }
                if c == '"' && ch == '\\' && matches!(chars.peek(), Some('"' | '\\')) {
                    out.push(chars.next()?);
                } else {
                    out.push(ch);
                }
            },
            '\\' => out.extend(chars.next()),
            _ => out.push(c),
        }
    }
    words.extend(word);
    Some(words)
}
