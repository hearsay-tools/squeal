//! Spec 029 D1. Keep vendor decisions in the provider registry and its private implementations.
use std::{fs, path::Path};

// Collect module paths and vendor strings separately. In particular, `//` in a URL is not
// a comment, and a quoted example in a comment is not a vendor decision.
fn string_literal(source: &str) -> Option<(&str, &str)> {
    if let Some(raw) = source.strip_prefix('r') {
        let body = raw.trim_start_matches('#');
        let text = body.strip_prefix('"')?;
        let hashes = &raw[..raw.len() - body.len()];
        return text.split_once(&format!("\"{hashes}"));
    }
    let text = source.strip_prefix('"')?;
    let mut escaped = false;
    let end = text.find(|c| {
        let close = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        close
    })?;
    Some((&text[..end], &text[end + 1..]))
}

// Only direct children of the group name providers, not aliases or nested imports.
fn imports(rest: &str, kind: &str) -> bool {
    let named = |s: &str| s.split([' ', ':', ',', '}']).next() == Some(kind);
    let Some(group) = rest.strip_prefix('{') else {
        return named(rest);
    };
    let mut depth = 1;
    let mut start = 0;
    for (i, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            ',' | '}' if depth == 1 => {
                if named(&group[start..i]) {
                    return true;
                }
                if c == '}' {
                    break;
                }
                start = i + 1;
            }
            '}' => depth -= 1,
            _ => (),
        }
    }
    false
}

fn violations(path: &Path, mut source: &str) -> Vec<String> {
    let folder = path
        .strip_prefix("settings/providers")
        .or_else(|_| path.strip_prefix("providers"))
        .ok();
    if folder == Some(Path::new("mod.rs")) {
        return vec![];
    }
    let owner = folder.and_then(|p| Path::new(p.iter().next()?).file_stem()?.to_str());
    let mut code = String::new();
    let mut out = vec![];
    let mut separated = false;
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    while !source.is_empty() {
        if source.starts_with("//") {
            separated = true;
            source = source.split_once('\n').map_or("", |(_, rest)| rest);
        } else if source.starts_with("/*") {
            separated = true;
            source = source.split_once("*/").unwrap().1;
        } else if source.starts_with("'\"'") {
            source = &source[3..];
        } else if let Some((literal, rest)) = string_literal(source) {
            let vendor = literal
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|word| {
                    word.eq_ignore_ascii_case("agent37") || word.eq_ignore_ascii_case("proxmox")
                });
            let core = path.starts_with("settings")
                || matches!(
                    path.to_str(),
                    Some("provider.rs" | "pools.rs" | "machine_share.rs")
                );
            if owner.is_none() && (vendor || (core && literal == "command")) {
                out.push(format!("{}: {literal}", path.display()));
            }
            source = rest;
        } else {
            let c = source.chars().next().unwrap();
            if c.is_whitespace() {
                separated = true;
            } else {
                if separated && ident(c) && code.ends_with(ident) {
                    code.push(' ');
                }
                separated = false;
                code.push(c);
            }
            source = &source[c.len_utf8()..];
        }
    }
    if owner.is_none() && code.contains("MANAGED_PROVIDERS") {
        out.push(format!("{} hardcodes provider traits", path.display()));
    }
    for statement in code.split(';') {
        if owner.is_some() && statement.contains("super::*") {
            out.push(format!("{}: wildcard provider import", path.display()));
        }
        for kind in ["ssh", "command", "proxmox", "agent37"] {
            if owner == Some(kind) {
                continue;
            }
            let through = |base: &str| {
                statement
                    .match_indices(base)
                    .any(|(i, _)| imports(&statement[i + base.len()..], kind))
            };
            if through("providers::") || (owner.is_some() && through("super::")) {
                out.push(format!("{} imports {kind}", path.display()));
            }
        }
    }
    out
}

#[test]
fn core_uses_only_the_registry_and_providers_stay_independent() {
    fn visit(root: &Path, path: &Path) {
        for entry in fs::read_dir(path).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                visit(root, &p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                let issues = violations(
                    p.strip_prefix(root).unwrap(),
                    &fs::read_to_string(&p).unwrap(),
                );
                assert!(issues.is_empty(), "{issues:?}");
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    visit(&root, &root);
}

#[test]
fn rules_detect_bad_imports_and_vendor_strings_but_not_comments_or_shared_code() {
    assert_eq!(
        violations(Path::new("pools.rs"), r##"let bad = r#"command"#;"##),
        ["pools.rs: command"]
    );
    assert_eq!(
        violations(
            Path::new("lane.rs"),
            r#"
        use crate::settings::providers::provider_of;
        use crate::settings::providers::ssh::acquire;
        use crate::settings::providers::{agent37, provider_of};
        // "agent37" in a comment
        /* "proxmox" in a block */
        let kind = "ssh";
        let a = "Agent37 instance";
        let b = "proxmox:";
        let url = "https://example"; // proxmox
    "#
        ),
        [
            "lane.rs: Agent37 instance",
            "lane.rs: proxmox:",
            "lane.rs imports ssh",
            "lane.rs imports agent37"
        ]
    );
    assert_eq!(
        violations(
            Path::new("providers/agent37/mod.rs"),
            r#"
        use super::{bootstrap, config};
        use super::proxmox::acquire;
        use super::ssh;
        let own = "agent37";
    "#
        ),
        [
            "providers/agent37/mod.rs imports proxmox",
            "providers/agent37/mod.rs imports ssh"
        ]
    );
}

#[test]
fn aliases_do_not_hide_provider_imports() {
    let source = "use super::proxmox as other;
        use crate::settings::providers::{proxmox as p, provider_of};
        use super :: proxmox_extra as proxmox;
        use super::{provider_of as proxmox, config};
        use super::{url::{secure, proxmox}, config};";
    assert_eq!(
        violations(Path::new("settings/providers/agent37.rs"), source),
        ["settings/providers/agent37.rs imports proxmox"; 2]
    );
}

#[test]
fn a_nested_group_does_not_hide_the_next_provider() {
    mod providers {
        mod url {
            pub fn secure() {}
            pub fn proxy() {}
        }
        mod proxmox {
            pub fn example() {}
        }
        pub mod agent37 {
            macro_rules! fixture {
                ($import:item) => {
                    $import
                    pub const SOURCE: &str = stringify!($import);
                };
            }
            fixture! { use super::{url::{secure, proxy}, proxmox as p}; }
            pub fn example() {
                secure();
                proxy();
                p::example();
            }
        }
    }
    providers::agent37::example();
    assert_eq!(
        violations(
            Path::new("settings/providers/agent37.rs"),
            providers::agent37::SOURCE
        ),
        ["settings/providers/agent37.rs imports proxmox"]
    );
}
