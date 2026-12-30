//! Which packages of a walk can be a file of the project (032-1227).
//!
//! An import by an alias that finds no file, `@/later` for `src/later.ts`, is no
//! path in the walk: the runner names a package `@` that is nowhere. So this
//! name says nothing of the file, which can be there in another worktree, or can
//! come.
use squeal_json::Value;

/// The names that an alias of the project's settings takes. None: any name.
pub(super) struct Aliases(Option<Vec<String>>);

impl Aliases {
    /// Of `WalkSettings::settings`, as `src/runners/vitest/shared-walk.ts` makes it.
    pub fn of(settings: &str) -> Self {
        let all = squeal_json::parse(settings).ok();
        Self(all.and_then(|all| names(&all)))
    }

    /// Whether an import of this package can have gone through an alias.
    pub fn take(&self, package: &str) -> bool {
        let below = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'));
        self.0.as_ref().is_none_or(|names| {
            let mut names = names.iter();
            names.any(|name| name == package || below(package, name) || below(name, package))
        })
    }
}

fn names(settings: &Value) -> Option<Vec<String>> {
    let Value::Array(parts) = settings else {
        return None;
    };
    let mut names = vec![];
    for part in parts.iter().filter(|p| matches!(p, Value::Object(_))) {
        let Value::Array(aliases) = &part["alias"] else {
            return None;
        };
        for alias in aliases {
            let (find, to) = (alias[0].as_str()?, alias[1].as_str()?);
            if to.contains("/node_modules/") {
                continue;
            }
            // An expression can take any name.
            if find.starts_with('/') {
                return None;
            }
            names.push(find.trim_end_matches('/').to_owned());
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_takes_its_own_names() {
        let own = r#"[{"alias":[["@","src"],["~/","."],["app/x","src/x"],["@s/p","packages/p"],
            ["/^\\/?@vite\\/env/","/node_modules/vite/dist/client/env.mjs"]]},"public",null]"#;
        let own = Aliases::of(own);
        for name in ["@", "~", "app", "@s/p"] {
            assert!(own.take(name), "{name}");
        }
        for name in ["@s/q", "react", "ap", "apps", "@other/x"] {
            assert!(!own.take(name), "{name}");
        }
        for any in [
            r#"[{"alias":[["/^#(.*)/","src/$1"]]}]"#,
            r#"[{"alias":{"@":"src"}}]"#,
            r#"[{"alias":[["@"]]}]"#,
            "{}",
            "",
        ] {
            assert!(Aliases::of(any).take("react"), "{any}");
        }
        assert!(!Aliases::of(r#"[{"alias":[]}]"#).take("react"));
    }
}
