use squeal_json::{JsString, MAX_SAFE_INTEGER, Value, object};
use squeal_keys::js::js_trim;
use squeal_policy::facts::PolicyFacts;
use std::path::Path;

pub const USAGE: &str = "squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]";
const MOMENTS: [&str; 5] = ["edit", "pause", "stop", "commit", "manual"];

#[derive(Default)]
pub(crate) struct Spec {
    pub cuts: Vec<(JsString, Option<JsString>)>,
    pub without: Vec<JsString>,
    pub groups: Vec<(String, String)>,
}
impl Spec {
    pub fn empty(&self) -> bool {
        self.cuts.is_empty() && self.without.is_empty() && self.groups.is_empty()
    }
    pub fn promotes(&self, name: &str) -> bool {
        self.groups
            .iter()
            .any(|(n, at)| n == name && at != "manual")
    }
    pub fn json(&self) -> Value {
        let cuts = self
            .cuts
            .iter()
            .map(|(from, to)| object! {"from"=>from,"to"=>to.as_ref()})
            .collect::<Vec<_>>();
        let groups = self
            .groups
            .iter()
            .map(|(name, at)| object! {"name"=>name,"at"=>at})
            .collect::<Vec<_>>();
        object! {"cuts"=>cuts,"withoutInputs"=>&self.without,"groups"=>groups}
    }
}

/// Arguments before resolving paths and group names (which require a worktree).
pub struct Options {
    pub json: bool,
    pub(crate) paths: Vec<String>,
    pub(crate) offset: usize,
    limit: usize,
    cuts: Vec<(String, Option<String>)>,
    without: Vec<JsString>,
    groups: Vec<(String, String)>,
}
impl Options {
    pub fn parse<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let mut json = false;
        let mut limit = None;
        let mut offset = 0;
        let mut paths = Vec::new();
        let mut cuts = Vec::new();
        let mut without = Vec::new();
        let mut groups = Vec::new();
        while let Some(arg) = args.next() {
            if arg == "--json" {
                json = true;
                continue;
            }
            if !arg.starts_with("--") {
                paths.push(arg.to_owned());
                continue;
            }
            let (option, inline) = arg
                .split_once('=')
                .map_or((arg, None), |(k, v)| (k, Some(v)));
            let v = inline.or_else(|| args.next()).unwrap_or_default();
            match option {
                "--limit" | "--offset" => {
                    let least = usize::from(option == "--limit");
                    let Some(n) = v.parse::<usize>().ok().filter(|n| {
                        v.bytes().all(|c| c.is_ascii_digit())
                            && *n >= least
                            && *n <= MAX_SAFE_INTEGER as usize
                    }) else {
                        return Err(format!(
                            "{option} takes a whole number of entries, {least} or more, not \"{v}\""
                        ));
                    };
                    if least == 1 {
                        limit = Some(n)
                    } else {
                        offset = n
                    }
                }
                "--cut" | "--group" | "--without-input" if js_trim(v).is_empty() => {
                    return Err(format!("{option} takes a value, not \"{v}\""));
                }
                "--cut" => {
                    let (from, to) = v.split_once(':').map_or((v, None), |(a, b)| (a, Some(b)));
                    if from.is_empty() || to == Some("") {
                        return Err(format!(
                            "--cut takes <from> or <from>:<to>, both paths, not \"{v}\""
                        ));
                    }
                    cuts.push((from.to_string(), to.map(str::to_string)));
                }
                "--without-input" => without.push(v.into()),
                "--group" => {
                    let Some((name, at)) = v
                        .split_once('=')
                        .filter(|(n, a)| !n.is_empty() && MOMENTS.contains(a))
                    else {
                        return Err(format!(
                            "--group takes <name>=<moment>, the moment one of {}, not \"{v}\"",
                            MOMENTS.join(", ")
                        ));
                    };
                    groups.push((name.to_string(), at.to_string()));
                }
                _ => return Err(format!("unknown option \"{arg}\"")),
            }
        }
        Ok(Self {
            json,
            paths,
            offset,
            limit: limit.unwrap_or(if json { usize::MAX } else { 10 }),
            cuts,
            without,
            groups,
        })
    }
    pub(crate) fn resolve(
        &self,
        root: &Path,
        cwd: &Path,
        policy: &PolicyFacts,
    ) -> Result<Spec, String> {
        let mut spec = Spec {
            cuts: vec![],
            without: self.without.clone(),
            groups: self.groups.clone(),
        };
        for (from, to) in &self.cuts {
            let resolve = |p: &str| {
                relative(root, cwd, p).ok_or_else(|| {
                    format!(
                        "--cut path \"{p}\" is outside the worktree {}",
                        root.display()
                    )
                })
            };
            let a = resolve(from)?;
            let b = to.as_deref().map(resolve).transpose()?;
            if a.is_empty() || b.as_deref() == Some("") {
                let p = if a.is_empty() {
                    from.as_str()
                } else {
                    to.as_deref().unwrap_or_default()
                };
                return Err(format!("--cut path \"{p}\" names the worktree, not a file"));
            }
            spec.cuts.push((a.into(), b.map(JsString::from)));
        }
        for (name, _) in &spec.groups {
            match policy.groups().iter().find(|g| g.name == name.as_str()) {
                Some(g) if g.select_kind() == "lint" => {
                    return Err(format!(
                        "--group \"{name}\" is a lint group; it moves test groups only"
                    ));
                }
                None => {
                    let names = policy
                        .groups()
                        .iter()
                        .filter(|g| g.select_kind() != "lint")
                        .map(|g| g.name.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(format!(
                        "--group \"{name}\" names no test group; the test groups are {names}"
                    ));
                }
                _ => {}
            }
        }
        Ok(spec)
    }
    pub(crate) fn page<'a, T>(&self, list: &'a [T]) -> (&'a [T], i64) {
        let rest = list.get(self.offset..).unwrap_or_default();
        (
            &rest[..self.limit.min(rest.len())],
            rest.len().saturating_sub(self.limit) as i64,
        )
    }
}

pub(crate) fn relative(root: &Path, cwd: &Path, path: &str) -> Option<String> {
    let abs = squeal_store::layout::normalize(&cwd.join(path));
    Some(abs.strip_prefix(root).ok()?.to_string_lossy().into_owned())
}
