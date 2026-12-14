use super::super::{
    environment::{Environment, shell_split},
    real, text,
};
use super::{Batch, RunOptions};
use crate::process::group::GroupProcessOptions;
use squeal_json::{Object, to_string};
use squeal_keys::digest::sha256_text;
use std::{ffi::OsStr, path::Path};

fn refused(token: &str) -> Option<&'static str> {
    Some(match token.split('=').next()? {
        "--last-failed" | "--lf" => "--lf",
        "--failed-first" | "--ff" => "--ff",
        "--stepwise" | "--sw" => "--sw",
        "--stepwise-skip" | "--sw-skip" => "--sw-skip",
        "--pdb" => "--pdb",
        "--trace" => "--trace",
        "--snapshot-update" => "--snapshot-update",
        "--looponfail" | "-f" => "--looponfail",
        _ => return None,
    })
}

pub(super) fn refusal(project: &str, flags: &[String]) -> String {
    format!(
        "pytest project {project:?}: Squeal does not run pytest with {}, which change what runs or wait for input; its checks stay unknown until the flag is removed.",
        flags.join(", ")
    )
}

pub(super) fn options(env: &Environment<'_>, opts: &RunOptions<'_>) -> Result<Vec<String>, String> {
    let var = |key: &str| {
        opts.child_env
            .get(key)
            .map(String::as_str)
            .or_else(|| env.vars.get(OsStr::new(key)).and_then(|s| s.to_str()))
            .unwrap_or_default()
    };
    let config = env
        .config
        .as_ref()
        .map(|c| c.args("addopts"))
        .unwrap_or_default();
    // TS inheritedArgs reads the keyed run environment before child overrides.
    let inherited = env
        .vars
        .get(OsStr::new("PYTEST_ADDOPTS"))
        .and_then(|s| s.to_str())
        .and_then(shell_split)
        .unwrap_or_default();
    let mut flags = vec![];
    let mut named = vec![];
    for (tokens, source) in [
        (config, "addopts"),
        (&inherited, "PYTEST_ADDOPTS"),
        (&env.project.args, "args"),
    ] {
        for (i, t) in tokens.iter().enumerate() {
            if let Some(flag) = refused(t) {
                let item = format!("{flag} (in {source})");
                if !flags.contains(&item) {
                    flags.push(item);
                }
            }
            if t == "-p" {
                named.extend(tokens.get(i + 1).map(String::as_str));
            } else if let Some(plugin) = t.strip_prefix("-p") {
                named.push(plugin);
            }
        }
    }
    if !flags.is_empty() {
        return Err(refusal(&env.project.name, &flags));
    }
    named.extend(var("PYTEST_PLUGINS").split(',').map(str::trim));
    let loads = |dist: &str| {
        let mut own = env
            .plugins
            .iter()
            .filter(|p| p.distribution.to_ascii_lowercase().replace(['-', '.'], "_") == dist);
        !own.clone()
            .any(|p| named.contains(&format!("no:{}", p.name).as_str()))
            && own.any(|p| {
                var("PYTEST_DISABLE_PLUGIN_AUTOLOAD").is_empty()
                    || named.contains(&p.name.as_str())
                    || named.contains(&p.module.as_str())
            })
    };
    let mut args = vec!["--maxfail=0".into()];
    if loads("pytest_xdist") {
        args.extend(["-n".into(), "0".into()]);
    }
    if loads("pytest_cov") {
        args.push("--no-cov".into());
    }
    Ok(args)
}

pub(super) struct Command<'a> {
    pub env: &'a Environment<'a>,
    pub opts: &'a RunOptions<'a>,
    pub overrides: Vec<String>,
    pub dir: &'a Path,
    pub runtime: &'a Path,
}
impl Command<'_> {
    pub fn group(&self, batch: &Batch, slot: usize) -> GroupProcessOptions {
        let env = self.env;
        let p = env.project;
        let i = batch.index;
        let mut g = GroupProcessOptions::new(
            env.tree,
            &env.discovery.python,
            self.dir.join(format!("stdout-{i}.log")),
            self.dir.join(format!("stderr-{i}.log")),
        );
        g.cwd = env.cwd.clone();
        g.idle_io = self.opts.idle_io;
        g.nice = self.opts.nice;
        g.args.extend(["-m".into(), "pytest".into(), "-c".into()]);
        if let Some(c) = &env.config {
            g.args.push(c.path.clone().into());
        } else {
            g.args.push(self.dir.join("pytest.ini").into());
            for key in ["rootdir", "confcutdir"] {
                g.args.push(format!("--{key}={}", env.cwd.display()).into());
            }
        }
        g.args.extend([
            "-p".into(),
            "squeal_pytest".into(),
            "--continue-on-collection-errors".into(),
        ]);
        g.args.extend(
            p.args
                .iter()
                .chain(&self.overrides)
                .map(std::ffi::OsString::from),
        );
        g.args.extend([
            "-o".into(),
            format!("cache_dir={}/cache", self.dir.display()).into(),
            format!("--basetemp={}", batch.base.display()).into(),
        ]);
        g.args
            .extend(batch.files.iter().map(|f| std::ffi::OsString::from(&f.arg)));
        g.env.clone_from(&env.vars);
        let token = &sha256_text(&text(&real(env.tree.root())))[..8];
        let id = format!("{token}_{slot}");
        for (key, template) in &p.env {
            if let Some(s) = g.env.get_mut(OsStr::new(key))
                && let Some(value) = s.to_str()
            {
                *s = value
                    .split(':')
                    .map(|entry| {
                        if !template.split(':').any(|v| v == entry) {
                            return entry.to_owned();
                        }
                        entry
                            .replace("{slot}", &slot.to_string())
                            .replace("{slot0}", &slot.saturating_sub(1).to_string())
                            .replace("{worktreeSlot}", &id)
                    })
                    .collect::<Vec<_>>()
                    .join(":")
                    .into();
            }
        }
        for (k, v) in &self.opts.child_env {
            g.env.insert(k.into(), v.into());
        }
        g.env.insert("SQUEAL_SLOT".into(), slot.to_string().into());
        g.env
            .insert("SQUEAL_WORKTREE_SLOT".into(), id.clone().into());
        if p.tox_parallel_env {
            g.env.insert("TOX_PARALLEL_ENV".into(), id.into());
        }
        let path = g.env.entry("PYTHONPATH".into()).or_default();
        if !path.is_empty() {
            path.push(":");
        }
        path.push(self.runtime);
        for key in ["TEMP", "TMPDIR", "TMP"] {
            g.env.insert(key.into(), env.tree.temp().into());
        }
        g.env.insert("PWD".into(), env.cwd.clone().into());
        g.env
            .insert("SQUEAL_PYTEST_ROOT".into(), env.tree.root().into());
        g.env
            .insert("SQUEAL_PYTEST_EVENTS".into(), batch.events.clone().into());
        // CPython otherwise reuses stale bytecode after same-size same-second edits.
        g.env.insert(
            "PYTHONPYCACHEPREFIX".into(),
            self.dir.join("bytecode").into(),
        );
        g.env.remove(OsStr::new("SQUEAL_PYTEST_FILE"));
        g.env.remove(OsStr::new("SQUEAL_PYTEST_CHECKS"));
        let mut focus = Object::new();
        for file in &batch.files {
            if let Some(texts) = self.opts.checks.get(&file.path) {
                focus.insert(file.real.clone(), texts);
            }
        }
        if !focus.is_empty() {
            g.env.insert(
                "SQUEAL_PYTEST_CHECKS".into(),
                to_string(&focus.into()).into(),
            );
        }
        g
    }
}
