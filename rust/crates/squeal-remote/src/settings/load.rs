use super::*;
use crate::pools::{RemotePool, RemoteStack, pool_of, stack_of};
use squeal_json::JsString;
use squeal_keys::js::{is_js_whitespace, js_trim};
use squeal_presence::host::{HostEnv, user_config_path};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub const POOLS_FILE: &str = "pools.json";
pub const REMOTE_FILE: &str = "remote.json";
pub const BOTH_FILES_PROBLEM: &str =
    "remote.json also exists and is ignored while pools.json is present";

/// Retain Object.entries order, including after a normalized path overwrites an earlier entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Entries<T>(Vec<(JsString, T)>);
impl<T> Default for Entries<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T> Entries<T> {
    fn insert(&mut self, key: JsString, value: T) {
        if let Some(pair) = self.0.iter_mut().find(|(k, _)| *k == key) {
            pair.1 = value;
        } else if key != "__proto__" {
            self.0.push((key, value));
        }
    }
    pub fn get<K: ?Sized>(&self, key: &K) -> Option<&T>
    where
        JsString: PartialEq<K>,
    {
        self.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&JsString, &T)> {
        self.0.iter().map(|(k, v)| (k, v))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl<T> std::ops::Index<&str> for Entries<T> {
    type Output = T;
    fn index(&self, key: &str) -> &T {
        self.get(key).expect("missing settings entry")
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct RemoteSettings {
    pub path: PathBuf,
    pub repositories: Entries<RemoteLane>,
    pub pools: Entries<RemotePool>,
    pub stacks: Entries<RemoteStack>,
    pub problems: Vec<String>,
}

impl RemoteSettings {
    pub fn note(&self) -> Option<String> {
        (!self.problems.is_empty()).then(|| {
            format!(
                "{}: {}; the defaults apply in their place",
                self.path.display(),
                self.problems.join("; ")
            )
        })
    }
    pub fn remote_lane_for(&self, root: &Path, common_dir: &Path) -> Option<(String, &RemoteLane)> {
        find_entry(root, common_dir, |key| self.repositories.get(key))
    }
}

pub fn pools_settings_path(env: &WorktreeEnv) -> PathBuf {
    let host = HostEnv::from_env(
        &|k| {
            env.vars()
                .get(std::ffi::OsStr::new(k))
                .map(|v| v.to_string_lossy().into_owned())
        },
        &|| env.home().display().to_string(),
    );
    user_config_path(&host).with_file_name(POOLS_FILE)
}
pub use pools_settings_path as remote_settings_path;
pub fn legacy_remote_settings_path(env: &WorktreeEnv) -> PathBuf {
    pools_settings_path(env).with_file_name(REMOTE_FILE)
}

fn missing(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::IsADirectory
    )
}

fn present(p: &Path) -> bool {
    !fs::symlink_metadata(p).is_err_and(|e| missing(&e))
}

pub fn load_remote_settings(env: &WorktreeEnv) -> RemoteSettings {
    let pools = pools_settings_path(env);
    let legacy = legacy_remote_settings_path(env);
    let primary = present(&pools);
    let fallback = present(&legacy);
    let path = if !primary && fallback { legacy } else { pools };
    let mut bytes = Vec::new();
    let read = fs::File::open(&path)
        .map_err(|e| (e, "open"))
        .and_then(|mut f| f.read_to_end(&mut bytes).map_err(|e| (e, "read")));
    let mut settings = match read {
        Ok(_) => parse_settings(&String::from_utf8_lossy(&bytes)),
        Err((e, _)) if missing(&e) => RemoteSettings::default(),
        Err((e, op)) => RemoteSettings {
            problems: vec![format!(
                "could not be read: {}",
                squeal_policy::node_error(&e, op, &path)
            )],
            ..Default::default()
        },
    };
    settings.path = path;
    if primary && fallback {
        settings.problems.push(BOTH_FILES_PROBLEM.into());
    }
    settings
}

pub fn parse_settings(text: &str) -> RemoteSettings {
    let mut out = RemoteSettings::default();
    let input = match squeal_json::parse(text) {
        Ok(Value::Object(c)) => c,
        Ok(other) => {
            let got = if other.as_array().is_some() {
                "an array".into()
            } else {
                squeal_json::to_string(&other)
            };
            out.problems
                .push(format!("must be a JSON object, got {got}"));
            return out;
        }
        Err(e) => {
            let why = squeal_policy::json_parse_error(&text.encode_utf16().collect::<Vec<_>>())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| e.to_string());
            out.problems.push(format!("not valid JSON ({why})"));
            return out;
        }
    };
    let mut stacked = Entries::default();
    let mut left_out = Vec::new();
    for (key, value) in input.iter() {
        let key = key.to_string_lossy();
        let expected = match key.as_ref() {
            "pools" => "an object from pool name to pool",
            "repositories" => "an object from repository root path or remote URL to a lane",
            _ => {
                out.problems.push(format!("unknown key \"{key}\""));
                continue;
            }
        };
        let Some(entries) = value.as_object() else {
            out.problems.push(format!(
                "\"{key}\" must be {expected}, got {}",
                squeal_json::to_string(value)
            ));
            continue;
        };
        for (name, v) in entries.iter() {
            let at = format!("\"{key}[{name}]\"");
            let made = if key == "pools" {
                let pool_name = name.to_string_lossy();
                pool_of(&pool_name, v)
                    .map(|(pool, note)| {
                        out.pools.insert(name.clone(), pool);
                        note
                    })
                    .inspect_err(|_| left_out.push(pool_name.into_owned()))
            } else {
                let root = repository_key(name);
                if let Some(c) = v.as_object().filter(|c| c.get("stack").is_some()) {
                    stacked.insert(root, c);
                    continue;
                }
                lane_of(v).map(|(lane, note)| {
                    out.repositories.insert(root, lane);
                    note
                })
            };
            match made {
                Ok(Some(note)) => out.problems.push(format!("{at} {note}")),
                Err(why) => out.problems.push(format!("{at} {why}; it is left out")),
                Ok(None) => (),
            }
        }
    }
    for (key, c) in stacked.0 {
        match stack_of(c, &out.pools, &left_out) {
            Ok(stack) => out.stacks.insert(key, stack),
            Err(why) => out
                .problems
                .push(format!("\"repositories[{key}]\" {why}; it is left out")),
        }
    }
    out
}

/// Node resolves dot segments *before* following links. Keep unmatched paths and
/// opaque URL keys in JS units: a lone surrogate is not a replacement character.
fn repository_key(key: &JsString) -> JsString {
    const SLASH: u16 = b'/' as u16;
    const DOT: u16 = b'.' as u16;
    if key.units().next() != Some(SLASH) {
        return key.clone();
    }
    let units: Vec<_> = key.units().collect();
    let mut parts = Vec::new();
    for part in units.split(|&u| u == SLASH) {
        match part {
            [] | [DOT] => (),
            [DOT, DOT] => parts.truncate(parts.len().saturating_sub(1)),
            _ => parts.push(part),
        }
    }
    let mut resolved = vec![SLASH];
    resolved.extend(parts.join(&SLASH));
    let path = JsString::from_utf16(resolved);
    path.as_str()
        .and_then(|s| fs::canonicalize(s).ok())
        .map_or(path, |p| p.to_string_lossy().into_owned().into())
}

/// The caller supplies an absolute repository root.
pub fn normalize(path: &Path) -> String {
    repository_key(&path.to_string_lossy().as_ref().into()).to_string()
}

pub(crate) fn find_entry<T>(
    root: &Path,
    common_dir: &Path,
    find: impl Fn(&str) -> Option<T>,
) -> Option<(String, T)> {
    let root = normalize(root);
    if let Some(v) = find(&root) {
        return Some((root, v));
    }
    remote_urls(common_dir)
        .into_iter()
        .find_map(|url| find(&url).map(|v| (url, v)))
}

fn section(line: &str) -> Option<&str> {
    let inner = line.strip_prefix('[')?.trim_start_matches(is_js_whitespace);
    let at = inner.find(|c| matches!(c, ']' | '"') || is_js_whitespace(c))?;
    let rest = inner[at..].trim_start_matches(is_js_whitespace);
    let after = if let Some(name) = rest.strip_prefix('"') {
        if at == inner.len() - rest.len() {
            return None;
        }
        name.split_once('"')?.1.trim_start_matches(is_js_whitespace)
    } else {
        rest
    };
    (at > 0 && after.starts_with(']')).then_some(&inner[..at])
}

pub fn remote_urls(common_dir: &Path) -> Vec<String> {
    let Ok(bytes) = fs::read(common_dir.join("config")) else {
        return vec![];
    };
    let mut remote = false;
    let mut urls = Vec::new();
    for line in String::from_utf8_lossy(&bytes).split('\n').map(js_trim) {
        if let Some(name) = section(line) {
            remote = name.eq_ignore_ascii_case("remote");
            continue;
        }
        if remote
            && let Some((key, value)) = line.split_once('=')
            && js_trim(key).eq_ignore_ascii_case("url")
        {
            let s = js_trim(value);
            if !s.is_empty() && !s.contains(['\r', '\u{2028}', '\u{2029}']) {
                urls.push(
                    s.strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or(s)
                        .into(),
                );
            }
        }
    }
    urls
}
