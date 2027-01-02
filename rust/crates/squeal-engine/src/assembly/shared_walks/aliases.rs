//! Which packages of a walk can be a file of the project (032-1227).
//!
//! An import by an alias that finds no file, `@/later` for `src/later.ts`, is no
//! path in the walk: the runner names a package `@` that is nowhere. So this
//! name says nothing of the file, which can be there in another worktree, or can
//! come. An alias for `util/x` gives the built-in `util` instead, and one for
//! `./x` or `/x` the path that this would be without it.
use squeal_json::Value;

/// Vite adds these to every project, for its own client. Any other alias into
/// `node_modules` can lead to a package of the workspace, which is linked there.
const VITES: [&str; 2] = [r"/^\/?@vite\/env/", r"/^\/?@vite\/client/"];

/// What an import that goes through an alias begins with, and what can follow.
#[derive(Debug, PartialEq, Eq)]
struct Alias(String, End);

#[derive(Debug, PartialEq, Eq)]
enum End {
    Nothing,
    Folder,
    Anything,
}

/// The names that the aliases of a project's settings take. None: any name.
pub(super) struct Aliases(Option<Vec<Alias>>);

impl Aliases {
    /// Of `WalkSettings::settings`, as `src/runners/vitest/shared-walk.ts` makes it.
    pub fn of(settings: &str) -> Self {
        let all = squeal_json::parse(settings).ok();
        Self(all.and_then(|all| aliases(&all)))
    }

    /// Whether an import of this package can have gone through an alias. The
    /// package is whole parts of the import, from its first on.
    pub fn take(&self, package: &str) -> bool {
        let below = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'));
        self.0.as_ref().is_none_or(|all| {
            all.iter().any(|Alias(start, end)| {
                start == package
                    || below(start, package)
                    || match end {
                        End::Nothing => false,
                        End::Folder => below(package, start),
                        End::Anything => package.starts_with(&**start),
                    }
            })
        })
    }

    /// `take` for what the runner tells as a module of Node, without `node:`.
    pub fn take_builtin(&self, name: &str) -> bool {
        self.take(name) || self.take(&format!("node:{name}"))
    }

    /// Whether an import that reads as a path can have gone through an alias.
    pub fn take_paths(&self) -> bool {
        let path = |Alias(start, _): &Alias| start.is_empty() || start.starts_with(['.', '/']);
        self.0.as_ref().is_none_or(|all| all.iter().any(path))
    }
}

pub(super) fn is_vites_own(alias: &Value) -> bool {
    let (find, to) = (alias[0].as_str(), alias[1].as_str());
    find.is_some_and(|find| VITES.contains(&find))
        && to.is_some_and(|to| to.contains("/node_modules/"))
}

/// Of the same settings. The one list among them names the plugins of the project
/// that can have put another resolver into one of Vite (032-1413).
pub(super) fn is_doubted(settings: &str) -> bool {
    match squeal_json::parse(settings) {
        Ok(Value::Array(parts)) => parts
            .iter()
            .any(|p| matches!(p, Value::Array(names) if !names.is_empty())),
        _ => true,
    }
}

fn aliases(settings: &Value) -> Option<Vec<Alias>> {
    let Value::Array(parts) = settings else {
        return None;
    };
    let mut all = vec![];
    for part in parts.iter().filter(|p| matches!(p, Value::Object(_))) {
        let Value::Array(aliases) = &part["alias"] else {
            return None;
        };
        for alias in aliases {
            let find = alias[0].as_str()?;
            alias[1].as_str()?;
            if is_vites_own(alias) {
                continue;
            }
            let Alias(start, end) = match find.strip_prefix('/') {
                Some(expression) => start_of(expression)?,
                None => Alias(find.trim_end_matches('/').to_owned(), End::Folder),
            };
            // The runner cuts the query off an import before it names the package.
            all.push(match start.split_once('?') {
                Some((name, _)) => Alias(name.to_owned(), End::Nothing),
                None => Alias(start, end),
            });
        }
    }
    Some(all)
}

/// Of an expression without its first `/`: the text that every import it takes
/// begins with. None: there may be none, or this cannot tell.
fn start_of(expression: &str) -> Option<Alias> {
    let (text, flags) = expression.rsplit_once('/')?;
    // One branch alone would have the `^`, and in a group it does no harm.
    if !matches!(flags, "" | "u" | "v") || is_split(text) {
        return None;
    }
    let mut start = String::new();
    let mut open = text.strip_prefix('^')?.chars();
    while let Some(c) = open.next() {
        match c {
            '$' if open.as_str().is_empty() => return Some(Alias(start, End::Nothing)),
            // The character before it may be missing.
            '?' | '*' | '{' => {
                start.pop();
                break;
            }
            '\\' => match open.next() {
                Some(c) if c.is_ascii_punctuation() => start.push(c),
                _ => break,
            },
            '.' | '+' | '(' | ')' | '[' | ']' | '}' | '$' | '^' => break,
            c => start.push(c),
        }
    }
    (!start.is_empty()).then_some(Alias(start, End::Anything))
}

/// Has a `|` outside of all groups. Whatever is not clear counts as one.
fn is_split(text: &str) -> bool {
    let (mut depth, mut chars) = (0, text.chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            // One in a class would not count, nor do the brackets there.
            '[' => return text.contains('|'),
            '(' => depth += 1,
            ')' => depth -= 1,
            '|' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_takes_its_own_names() {
        let own = r#"[{"alias":[["@","src"],["~/","."],["app/x","src/x"],["@s/p","packages/p"],
            ["/^\\/?@vite\\/env/","/node_modules/vite/dist/client/env.mjs"],
            ["/^\\/?@vite\\/client/","/node_modules/vite/dist/client/client.mjs"],
            ["opt","/node_modules/own"],
            ["/^@o\\/kit\\/plugin$/","kit/plugin.ts"],["/^@o\\/add-([a-z0-9-]+)$/","plugins/$1/index.ts"]]},
            "public",null]"#;
        let own = Aliases::of(own);
        for name in ["@", "~", "app", "@s/p", "@o/kit", "@o/add-one", "@o", "opt"] {
            assert!(own.take(name), "{name}");
        }
        for name in [
            "@s/q", "react", "ap", "apps", "@other/x", "@o/ki", "@o/kit-x", "@o/ad", "@o/other",
        ] {
            assert!(!own.take(name), "{name}");
        }
        let query = r#"[{"alias":[["ui?local","src"],["@s/p/x?a/","src"],["/^kit\\?(.+)$/","src/$1"],
            ["/^opt.raw$/","src"]]}]"#;
        let query = Aliases::of(query);
        for name in ["ui", "@s/p", "kit", "opt"] {
            assert!(query.take(name), "{name}");
        }
        for name in ["uis", "u", "@s/q", "kits"] {
            assert!(!query.take(name), "{name}");
        }
        for any in [
            r#"[{"alias":[["/(.*)/","src/$1"]]}]"#,
            r#"[{"alias":{"@":"src"}}]"#,
            r#"[{"alias":[["@"]]}]"#,
            r#"[{"alias":[["/^\\/?@vite\\/env/","src/env.ts"]]}]"#,
            "{}",
            "",
        ] {
            assert!(Aliases::of(any).take("react"), "{any}");
        }
        assert!(!Aliases::of(r#"[{"alias":[]}]"#).take("react"));
    }

    #[test]
    fn an_alias_takes_a_module_of_node_or_a_path() {
        let of = |find: &str| {
            let find = squeal_json::Value::from(find);
            Aliases::of(&format!(r#"[{{"alias":[[{find},"src"]]}}]"#))
        };
        for find in [
            "util",
            "util/",
            "node:util",
            "util/x",
            r"/^util\/(.*)$/",
            "/util/",
        ] {
            assert!(of(find).take_builtin("util"), "{find}");
        }
        for find in ["utils", "@", "node:fs", r"/^utils\//"] {
            assert!(!of(find).take_builtin("util"), "{find}");
        }
        for find in [
            "/",
            "",
            "./x",
            "../x",
            "/src",
            r"/^\.\/a/",
            r"/^\/src\//",
            "/x/",
        ] {
            assert!(of(find).take_paths(), "{find}");
        }
        for find in ["@", "~/", "@s/p", "src", r"/^@\/(.*)$/"] {
            assert!(!of(find).take_paths(), "{find}");
        }
        let vites =
            r#"[{"alias":[["/^\\/?@vite\\/env/","/node_modules/vite/dist/client/env.mjs"]]}]"#;
        assert!(!Aliases::of(vites).take_paths());
    }

    #[test]
    fn an_expression_gives_the_text_that_it_surely_begins_with() {
        let of = |text: &str| start_of(text).map(|Alias(start, end)| (start, end));
        let some = |start: &str, end| Some((start.to_owned(), end));
        assert_eq!(of(r"^@o\/kit$/"), some("@o/kit", End::Nothing));
        assert_eq!(of(r"^@o\/kit/"), some("@o/kit", End::Anything));
        assert_eq!(of(r"^#(.*)$/"), some("#", End::Anything));
        assert_eq!(of(r"^a\.b(x|y)$/u"), some("a.b", End::Anything));
        assert_eq!(of("^abc?d$/"), some("ab", End::Anything));
        assert_eq!(of("^ab{0,2}/"), some("a", End::Anything));
        assert_eq!(of("^ab*/"), some("a", End::Anything));
        assert_eq!(of("^ab+c/"), some("ab", End::Anything));
        assert_eq!(of("^a$b/"), some("a", End::Anything));
        assert_eq!(of(r"^a\w/"), some("a", End::Anything));
        for none in [
            "ab/", "^(a)/", "^a?/", ".*/", "^/", "^a|b/", "^[a|b]/", "^a[(]|b/", "^ab/i", "^a",
            "^a/g",
        ] {
            assert_eq!(of(none), None, "{none}");
        }
    }
}
