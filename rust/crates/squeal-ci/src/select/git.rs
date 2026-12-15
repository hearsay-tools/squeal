//! Bounded reads of the commit tree, never of the working copy. Keep binary
//! stdout intact for gzip and -z records and clear inherited Git redirection.
pub(super) use super::transport::bytes;
use super::{
    Args,
    compare::Tree,
    config::{self, Config},
    load::{Context, Export},
    say,
};
use squeal_keys::js::js_trim;
use std::{collections::HashMap, env, path::Path};

pub(super) struct Input {
    pub tree: Option<Tree>,
    pub exports: Vec<Export>,
    pub fallback: Vec<String>,
    pub pin: Option<String>,
}
pub(super) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = bytes(root, args, 60, false)?;
    let text = String::from_utf8_lossy(&out);
    Ok(text.strip_suffix('\n').unwrap_or(&text).into())
}
pub(super) fn commit(root: &Path, rev: &str) -> Option<String> {
    if rev.starts_with('-') {
        return None;
    }
    git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .ok()
    .filter(|c| !c.is_empty())
}
fn blob(root: &Path, oid: &str) -> Option<String> {
    bytes(root, &["cat-file", "blob", oid], 60, false)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}
pub(super) fn config_at(root: &Path, commit: &str) -> Config {
    let Ok(listed) = git(root, &["ls-tree", "-z", commit, "--", config::FILE]) else {
        return Config::parse(Some(""));
    };
    let oid = listed.split('\t').next().and_then(|s| s.split(' ').nth(2));
    let raw = oid.map(|id| blob(root, id).unwrap_or_default());
    Config::parse(raw.as_deref())
}
pub(super) fn tree(root: &Path, commit: String) -> Result<Tree, String> {
    let listed = git(root, &["ls-tree", "-r", "-t", "-z", "--full-tree", &commit])?;
    let mut paths = Vec::new();
    let mut files = HashMap::new();
    let mut trees = HashMap::new();
    for record in listed.split('\0') {
        let Some((head, path)) = record.split_once('\t') else {
            continue;
        };
        let mut fields = head.split(' ').skip(1);
        let (Some(kind), Some(oid)) = (fields.next(), fields.next()) else {
            continue;
        };
        if kind == "tree" {
            trees.insert(format!("{path}/"), oid.into());
        } else if files.insert(path.to_owned(), oid.to_owned()).is_none() {
            paths.push(path.to_owned());
        }
    }
    if let Ok(top) = git(root, &["rev-parse", &format!("{commit}^{{tree}}")]) {
        trees.insert("./".into(), top);
    }
    let config = Config::parse(
        files
            .get(config::FILE)
            .and_then(|oid| blob(root, oid))
            .as_deref(),
    );
    Ok(Tree {
        commit,
        paths,
        files,
        trees,
        config,
    })
}

pub(super) fn read(root: &Path, cwd: &Path, args: &Args, err: &mut String) -> Input {
    let to = args.one("--to").unwrap_or("HEAD");
    let tree = commit(root, to)
        .ok_or_else(|| format!("--to {to} is not a commit here"))
        .and_then(|c| tree(root, c));
    let tree = match tree {
        Ok(t) => t,
        Err(why) => {
            return Input {
                tree: None,
                exports: vec![],
                fallback: vec![format!("no-commit: {why}")],
                pin: None,
            };
        }
    };
    let pin = [".node-version", ".nvmrc"]
        .iter()
        .find_map(|p| blob(root, tree.files.get(*p)?))
        .map(|s| js_trim(&s).to_owned())
        .filter(|s| !s.is_empty());
    let branch = env::var("GITHUB_BASE_REF")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "HEAD".into());
    let default = format!("origin/{branch}");
    let name = args.one("--base").unwrap_or(&default);
    let base = commit(root, name);
    let mut fallback = vec![];
    let mut line = Vec::new();
    if let Some(base) = &base {
        if let Some(merged) = git(root, &["merge-base", base, &tree.commit])
            .ok()
            .filter(|s| !s.is_empty())
        {
            let walk = git(
                root,
                &["rev-list", "--first-parent", "--max-count=50", &merged],
            )
            .unwrap_or_default();
            line = walk.lines().map(String::from).collect();
        } else {
            fallback.push("shallow-history".into());
        }
    } else {
        say(err, &format!("base {name} is not a commit here"));
    }
    let mut ctx = Context {
        root,
        tree: &tree,
        base: base.as_deref(),
        line: &line,
        err,
        fallback: &mut fallback,
    };
    let mut exports = Vec::new();
    let given = args.all("--export");
    if !given.is_empty() {
        for spec in given {
            exports.push(ctx.given(cwd, spec));
        }
    } else if base.is_none() {
        fallback.push(format!("no-base: {name}"));
    } else if ctx.fallback.is_empty()
        && let Some(found) = ctx.discover()
    {
        exports.push(found);
    }
    Input {
        tree: Some(tree),
        exports,
        fallback,
        pin,
    }
}
