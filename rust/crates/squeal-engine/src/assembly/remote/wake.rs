//! Before the first listing, match declared and runner inputs without starting an adapter.
use super::*;
use squeal_json::JsString;
use squeal_policy::InputMatcher;

pub(super) fn relevant(config: &Config) -> impl Fn(&[u8]) -> bool {
    let policy = &config.loaded.policy;
    let inputs = policy.get("inputs").unwrap();
    let mut groups = vec![];
    if let Some(map) = inputs.as_object() {
        groups.extend(map.iter().map(|(_, v)| v))
    } else {
        groups.push(inputs)
    }
    let mut rules = groups
        .into_iter()
        .map(|globs| {
            InputMatcher::new(
                globs
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_js_str),
            )
        })
        .collect::<Vec<_>>();
    let kinds = settings::REMOTE_RUNNERS.iter();
    for kind in kinds.filter(|kind| host::facts::runner(**kind).wake_globs) {
        for p in policy
            .get(kind.key())
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let cwd = p["cwd"]
                .as_str()
                .unwrap_or("")
                .trim_start_matches("./")
                .trim_end_matches('/');
            let globs = p["include"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|name| {
                    let name = name.trim_start_matches("./");
                    JsString::from(if cwd.is_empty() || cwd == "." {
                        name.into()
                    } else {
                        format!("{cwd}/{name}")
                    })
                })
                .collect::<Vec<_>>();
            rules.push(InputMatcher::new(&globs));
        }
    }
    move |path| {
        let Ok(path) = str::from_utf8(path) else {
            return true;
        };
        let name = path.rsplit('/').next().unwrap();
        let ext = name.rsplit_once('.').map(|(_, e)| e);
        matches!(
            ext,
            Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "py")
        ) || matches!(
            name,
            "squeal.config.json"
                | "vitest.workspace.json"
                | "jest.config.json"
                | "pytest.ini"
                | "pyproject.toml"
                | "setup.cfg"
                | "tox.ini"
                | "package.json"
                | "package-lock.json"
                | "npm-shrinkwrap.json"
                | "pnpm-lock.yaml"
                | "yarn.lock"
                | "bun.lock"
                | "bun.lockb"
                | "poetry.lock"
                | "uv.lock"
                | "Pipfile.lock"
        ) || name.starts_with("tsconfig") && name.ends_with(".json")
            || name.starts_with("requirements") && name.ends_with(".txt")
            || path
                .split('/')
                .any(|p| matches!(p, "node_modules" | ".venv"))
            || rules
                .iter()
                .any(|r| r.as_ref().map_or(true, |m| m.matches(path)))
    }
}
