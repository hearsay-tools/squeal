//! The status sections the policy gives: `configProblems` (`configProblemsOf` in
//! `src/core/status/config-problems.ts`), `ignoredConfig` (`ignoredConfigOf` in
//! `ignored-config.ts`) and `vitestExcluded` with `vitestExcludedFiles` (`vitestExcluded` in
//! `snapshot.ts`, with `vitestDetected` of `src/core/daemon/runner.ts`).

use std::fs;
use std::path::Path;

use squeal_json::{JsString, Object, Value};

use crate::LoadedPolicy;

/// `configProblemsOf`: the loader's problems, `None` for a valid or missing file.
pub fn config_problems(loaded: &LoadedPolicy) -> Option<&[JsString]> {
    (!loaded.problems.is_empty()).then_some(loaded.problems.as_slice())
}

/// A key of `squeal.config.json` a runtime of the worktree does not apply (`IgnoredConfigRule`).
#[derive(Debug, Clone, PartialEq)]
pub enum IgnoredConfigRule {
    /// A key this runtime's loader does not know: `by: "command"`. `daemon_version` is the live
    /// daemon's version when it differs from this runtime's, since that daemon may apply it.
    Unknown {
        key: JsString,
        version: String,
        daemon_version: Option<String>,
    },
    /// A key the live daemon is older than: `by: "daemon"`.
    Older {
        key: &'static str,
        version: String,
        added_in: &'static str,
        cost: &'static str,
    },
}

impl IgnoredConfigRule {
    /// The rule as status JSON writes it.
    pub fn to_value(&self) -> Value {
        let mut rule = Object::new();
        match self {
            Self::Unknown {
                key,
                version,
                daemon_version,
            } => {
                rule.insert("key", key);
                rule.insert("by", "command");
                rule.insert("version", version);
                if let Some(daemon) = daemon_version {
                    rule.insert("daemonVersion", daemon);
                }
            }
            Self::Older {
                key,
                version,
                added_in,
                cost,
            } => {
                rule.insert("key", *key);
                rule.insert("by", "daemon");
                rule.insert("version", version);
                rule.insert("addedIn", *added_in);
                rule.insert("cost", *cost);
            }
        }
        Value::Object(rule)
    }
}

/// `ADDED`: the keys whose loss has a known cost, with the version that added each.
const ADDED: [(&str, &str, &str); 1] = [(
    "runtimeFiles",
    "0.1.369",
    "extra re-runs: a change to a runtime file it names re-runs the tests that read it",
)];

/// `ignoredConfigOf(root, daemon, own)`: the unknown keys, then each key of `ADDED` the file
/// sets apart from its default while the live daemon (`daemon`, its recorded version, `None`
/// with none) is older than the version that added it. `own` is this runtime's version.
pub fn ignored_config(
    loaded: &LoadedPolicy,
    daemon: Option<&str>,
    own: &str,
) -> Vec<IgnoredConfigRule> {
    let differs = daemon.filter(|daemon| *daemon != own).map(str::to_owned);
    let mut rules: Vec<IgnoredConfigRule> = loaded
        .unknown_keys
        .iter()
        .map(|key| IgnoredConfigRule::Unknown {
            key: key.clone(),
            version: own.to_owned(),
            daemon_version: differs.clone(),
        })
        .collect();
    let Some(daemon) = daemon else {
        return rules;
    };
    for (key, added_in, cost) in ADDED {
        if !is_newer_version(added_in, daemon) {
            continue;
        }
        // Every key of `ADDED` defaults to `[]`: it differs from its default when not empty.
        let set = loaded
            .policy
            .get(key)
            .and_then(Value::as_array)
            .is_none_or(|list| !list.is_empty());
        if set {
            rules.push(IgnoredConfigRule::Older {
                key,
                version: daemon.to_owned(),
                added_in,
                cost,
            });
        }
    }
    rules
}

/// `isNewerVersion(version, than)` (`src/core/daemon/version.ts`): both `x.y.z`, compared by part.
pub fn is_newer_version(version: &str, than: &str) -> bool {
    let (Some(a), Some(b)) = (version_parts(version), version_parts(than)) else {
        return false;
    };
    a.iter()
        .zip(&b)
        .find(|(x, y)| x != y)
        .is_some_and(|(x, y)| x > y)
}

/// `/^(\d+)\.(\d+)\.(\d+)$/` and `Number` of each part.
fn version_parts(version: &str) -> Option<[f64; 3]> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let number = |p: &str| p.parse::<f64>().ok();
    Some([number(parts[0])?, number(parts[1])?, number(parts[2])?])
}

/// What `vitestExcluded` adds to status: the Vitest projects and file globs the policy excludes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VitestExcluded {
    /// `vitestExcluded`: `vitest.excludeProjects`, when not empty.
    pub projects: Vec<JsString>,
    /// `vitestExcludedFiles`: `vitest.exclude`, when not empty.
    pub files: Vec<JsString>,
}

/// `vitestExcluded(root)`: both lists, unless `nodeTest` lists a project and Vitest is not
/// detected at `root`, so the daemon builds no Vitest runner (spec 003 D7).
pub fn vitest_excluded(root: &Path, loaded: &LoadedPolicy) -> VitestExcluded {
    let list = |key: &str| -> Vec<JsString> {
        let vitest = loaded.policy.get("vitest");
        let items = vitest.and_then(|v| v.get(key)).and_then(Value::as_array);
        items
            .map(|items| items.iter().filter_map(Value::as_js_str).cloned().collect())
            .unwrap_or_default()
    };
    let (projects, files) = (list("excludeProjects"), list("exclude"));
    if projects.is_empty() && files.is_empty() {
        return VitestExcluded::default();
    }
    let node_test = loaded
        .policy
        .get("nodeTest")
        .and_then(Value::as_array)
        .is_some_and(|l| !l.is_empty());
    if node_test && !vitest_detected(root) {
        return VitestExcluded::default();
    }
    VitestExcluded { projects, files }
}

/// Whether the worktree at `root` uses Vitest: a Vitest config file at the root, a root Vite
/// config that names Vitest, or `vitest` among the root manifest's `dependencies` or
/// `devDependencies`. TypeScript's `vitestDetected` takes any root Vite config (spec 003 D7 as
/// amended 2026-12-22, #381: Rust only).
pub fn vitest_detected(root: &Path) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    let config = entries.filter_map(Result::ok).any(|entry| {
        let name = entry.file_name();
        name.to_str().is_some_and(|name| {
            is_config(
                name,
                &["vitest.config.", "vitest.workspace.", "vitest.projects."],
            ) || is_config(name, &["vite.config."]) && names_vitest(&entry.path())
        })
    });
    config || lists_vitest(&read_manifest(&root.join("package.json")))
}

/// Whether `name` is one of `stems` with a `[cm]?[jt]s` extension.
fn is_config(name: &str, stems: &[&str]) -> bool {
    stems.iter().any(|stem| {
        name.strip_prefix(stem).is_some_and(|ext| {
            let ext = ext.strip_prefix(['c', 'm']).unwrap_or(ext);
            ext == "js" || ext == "ts"
        })
    })
}

/// Whether the Vite config at `path` names Vitest, as an import of `vitest/config` or a
/// reference to its types does. A Vite config alone builds an app. One that cannot be read
/// counts, so no Vitest suite is left out unseen.
fn names_vitest(path: &Path) -> bool {
    fs::read(path).map_or(true, |bytes| {
        String::from_utf8_lossy(&bytes).contains("vitest")
    })
}

/// `readManifest(path)`: the parsed JSON, `Null` when it is missing or not JSON.
fn read_manifest(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|bytes| squeal_json::parse(&String::from_utf8_lossy(&bytes)).ok())
        .unwrap_or(Value::Null)
}

/// `listsVitest(manifest)`.
fn lists_vitest(manifest: &Value) -> bool {
    ["dependencies", "devDependencies"].iter().any(|field| {
        manifest
            .get(field)
            .and_then(|deps| deps.get("vitest"))
            .is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::vitest_detected;
    use std::fs;

    /// `vitest_detected` in a root that holds `files`.
    fn detected(name: &str, files: &[(&str, &str)]) -> bool {
        let root =
            std::env::temp_dir().join(format!("squeal-vitest-{}-{name}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for (file, text) in files {
            fs::write(root.join(file), text).unwrap();
        }
        let answer = vitest_detected(&root);
        fs::remove_dir_all(&root).unwrap();
        answer
    }

    #[test]
    fn a_vite_build_config_alone_is_not_vitest() {
        let build = "import { defineConfig } from \"vite\";\nexport default defineConfig({});\n";
        let manifest = "{\"devDependencies\":{\"vite\":\"8\"}}";
        for file in ["vite.config.ts", "vite.config.mjs"] {
            assert!(!detected(
                "build",
                &[(file, build), ("package.json", manifest)]
            ));
        }
    }

    #[test]
    fn a_vite_config_that_names_vitest_is_vitest() {
        for text in [
            "import { defineConfig } from \"vitest/config\";\nexport default defineConfig({});\n",
            "/// <reference types=\"vitest\" />\nexport default { test: {} };\n",
        ] {
            assert!(detected("named", &[("vite.config.ts", text)]));
        }
    }

    #[test]
    fn a_vitest_config_or_dependency_is_vitest_beside_a_vite_build_config() {
        let vite = ("vite.config.ts", "export default {};\n");
        assert!(detected(
            "config",
            &[vite, ("vitest.config.ts", "export default {};\n")]
        ));
        let manifest = "{\"devDependencies\":{\"vitest\":\"5\"}}";
        assert!(detected("dependency", &[vite, ("package.json", manifest)]));
    }
}
