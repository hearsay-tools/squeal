//! Spec 027 D4: policy declares a target; only the user's file can authorize it.
use super::{ContainerOptions, Refusal, State};
use squeal_json::{Value, parse, quote, to_string};
use squeal_keys::js::{is_js_whitespace, js_trim};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct ConsentSettings {
    pub path: PathBuf,
    pub problems: Vec<String>,
    allow: BTreeMap<String, Value>,
}

fn token(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.chars().any(|c| is_js_whitespace(c) || c.is_control())
}

fn check(entry: &Value) -> Result<(), String> {
    let fields = entry
        .as_object()
        .ok_or_else(|| format!("must be an object, got {}", to_string(entry)))?;
    for (name, _) in fields.iter() {
        if !matches!(
            name.as_str(),
            Some("enabled" | "targets" | "composeProject" | "networkOverride")
        ) {
            return Err(format!("has unknown key {}", squeal_json::quote_js(name)));
        }
    }
    if entry["enabled"].as_bool().is_none() {
        return Err("\"enabled\" must be true or false".into());
    }
    if entry["targets"] != "all"
        && !entry["targets"].as_array().is_some_and(|targets| {
            !targets.is_empty()
                && targets.iter().all(|t| {
                    t.as_str()
                        .is_some_and(|n| token(n) && !n.contains(['/', '\\']))
                })
        })
    {
        return Err("\"targets\" must be \"all\" or a non-empty array of target names".into());
    }
    for key in ["composeProject", "networkOverride"] {
        if entry
            .get(key)
            .is_some_and(|v| !v.as_str().is_some_and(token))
        {
            return Err(format!(
                "\"{key}\" must be a name with no space, control character or leading \"-\""
            ));
        }
    }
    Ok(())
}

fn normalized(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

fn remote_urls(text: &str) -> impl Iterator<Item = &str> {
    let mut remote = false;
    text.lines().filter_map(move |line| {
        let line = js_trim(line);
        if let Some(section) = line.strip_prefix('[') {
            remote = section.split_once(']').is_some_and(|(header, _)| {
                let mut words = js_trim(header).splitn(2, is_js_whitespace);
                words
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case("remote"))
                    && words.next().is_none_or(|v| {
                        js_trim(v)
                            .strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                            .is_some_and(|s| !s.contains('"'))
                    })
            });
            return None;
        }
        let (key, value) = line.split_once('=')?;
        let url = js_trim(value);
        (remote && js_trim(key).eq_ignore_ascii_case("url") && !url.is_empty()).then(|| {
            url.strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(url)
        })
    })
}

impl ConsentSettings {
    pub fn load(env: &WorktreeEnv) -> Self {
        let dir = env
            .vars()
            .get(OsStr::new("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| env.home().join(".config"));
        let mut settings = Self {
            path: dir.join("squeal/containers.json"),
            problems: vec![],
            allow: BTreeMap::new(),
        };
        let text = match super::read_regular(&settings.path, 1 << 20) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return settings,
            Err(e) => {
                settings.problems.push(format!("could not be read: {e}"));
                return settings;
            }
        };
        if let Err(e) = settings.read(&text) {
            settings.problems.push(e)
        }
        settings
    }

    fn read(&mut self, text: &str) -> Result<(), String> {
        let value = parse(text).map_err(|e| {
            let message = squeal_policy::json_parse_error(&text.encode_utf16().collect::<Vec<_>>())
                .unwrap_or_else(|| e.to_string().into());
            format!("not valid JSON ({})", message.to_string_lossy())
        })?;
        let config = value.as_object().ok_or_else(|| {
            let got = if value.as_array().is_some() {
                "an array".into()
            } else {
                to_string(&value)
            };
            format!("must be a JSON object, got {got}")
        })?;
        for (field, _) in config.iter() {
            if field != "allow" {
                self.problems
                    .push(format!("unknown key {}", squeal_json::quote_js(field)))
            }
        }
        let Some(allow) = value.get("allow") else {
            return Ok(());
        };
        let entries=allow.as_object().ok_or_else(||format!(
            "\"allow\" must be an object from repository root path or remote URL to a consent, got {}",to_string(allow)
        ))?;
        for (key, entry) in entries.iter() {
            let Some(name) = key.as_str() else {
                self.problems.push("invalid repository name".into());
                continue;
            };
            if let Err(problem) = check(entry) {
                self.problems
                    .push(format!("\"allow[{name}]\" {problem}; it is left out"));
                continue;
            }
            let key = if Path::new(name).is_absolute() {
                normalized(Path::new(name)).to_string_lossy().into_owned()
            } else {
                name.to_owned()
            };
            self.allow.insert(key, entry.clone());
        }
        Ok(())
    }

    pub fn note(&self) -> Option<String> {
        (!self.problems.is_empty()).then(|| {
            format!(
                "{}: {}; the defaults apply in their place",
                self.path.display(),
                self.problems.join("; ")
            )
        })
    }

    fn lookup(&self, root: &Path, common_dir: &Path) -> Option<&Value> {
        if let Some(entry) = self.allow.get(normalized(root).to_str()?) {
            return Some(entry);
        }
        if !common_dir.is_absolute() {
            return None;
        }
        let config = super::read_regular(&common_dir.join("config"), 1 << 20).ok()?;
        remote_urls(&config).find_map(|url| self.allow.get(url))
    }

    fn lookup_allowed(&self, root: &Path, common_dir: &Path, target: &str) -> Option<&Value> {
        self.lookup(root, common_dir).filter(|entry| {
            let targets = &entry["targets"];
            let named = targets
                .as_array()
                .is_some_and(|ts| ts.iter().any(|t| t == &target));
            entry["enabled"] == Value::Bool(true) && (targets == &"all" || named)
        })
    }

    pub fn allows(&self, root: &Path, common_dir: &Path, target: &str) -> bool {
        self.lookup_allowed(root, common_dir, target).is_some()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Target {
    pub image: String,
    pub network: Option<String>,
    pub compose: Option<String>,
    pub workdir: String,
    pub env: BTreeMap<String, String>,
    pub config: Value,
}

pub(super) fn admit(env: &WorktreeEnv, opts: &ContainerOptions) -> Result<Target, Refusal> {
    let name = &opts.target;
    let settings = ConsentSettings::load(env);
    let deny = |message: String| Refusal::new(State::Unconsented, name, message);
    let consent = settings.lookup_allowed(env.root(), &opts.common_dir, name);
    let Some(consent) = consent else {
        let mut note = format!(
            "project {} runs in container target {}, which this machine has not allowed: its files stay unknown. \
             Run `squeal setup --allow-container {name}` to allow it in {}. \
             Allowing it lets Squeal run docker, and access to the Docker socket is root-equivalent on this host.",
            quote(&opts.project),
            quote(name),
            settings.path.display()
        );
        if let Some(problem) = settings.note() {
            note.push_str(&format!(" ({problem})"));
        }
        return Err(Refusal {
            state: State::Unconsented,
            note,
        });
    };
    let policy = squeal_policy::load_bounded_policy(env.root()).map_err(|e| deny(e.to_string()))?;
    let config = policy
        .policy
        .get("containers")
        .and_then(|c| c.get(name))
        .ok_or_else(|| deny("no longer declared in squeal.config.json".into()))?;
    let compose = consent["composeProject"].as_str();
    let field = |key: &str| -> Result<Option<String>, Refusal> {
        let from = if key == "network" {
            consent.get("networkOverride")
        } else {
            None
        };
        let Some(value) = from.or_else(|| config.get(key)) else {
            return Ok(None);
        };
        let value = value
            .as_str()
            .ok_or_else(|| deny(format!("invalid {key}")))?;
        if value.contains("{composeProject}") && compose.is_none() {
            return Err(deny(format!(
                "{key} {} needs \"composeProject\" in containers.json, which this repository's entry does not set",
                quote(value)
            )));
        }
        Ok(Some(
            value.replace("{composeProject}", compose.unwrap_or_default()),
        ))
    };
    let mut variables = BTreeMap::new();
    for (k, v) in config["env"].as_object().unwrap().iter() {
        let (Some(k), Some(v)) = (k.as_str(), v.as_str()) else {
            return Err(deny("invalid environment".into()));
        };
        variables.insert(k.to_owned(), v.to_owned());
    }
    Ok(Target {
        network: field("network")?,
        image: field("image")?.unwrap(),
        compose: compose.map(str::to_owned),
        workdir: config["workdir"]
            .as_str()
            .unwrap_or(
                env.root()
                    .to_str()
                    .ok_or_else(|| deny("invalid root path".into()))?,
            )
            .to_owned(),
        env: variables,
        config: config.clone(),
    })
}
