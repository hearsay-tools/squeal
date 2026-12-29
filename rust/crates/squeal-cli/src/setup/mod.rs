//! Read-only facts first, then answer the open questions and validate before writes.
macro_rules! re {
    ($pattern:literal) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        &*RE
    }};
}
pub(crate) mod args;
pub(crate) mod block;
mod candidates;
mod config;
mod containers;
mod flow;
mod format;
mod gates;
pub(crate) mod harnesses;
mod jest;
mod listing;
mod outputs;
mod plan;
mod projects;
mod questions;
use crate::Io;
pub(crate) use flow::apply;
use squeal_json::{Object, Value, parse, to_string_pretty};
use squeal_policy::InputMatcher;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const USAGE:&str="Usage: squeal setup [--yes] [--harness <claude-code|codex|antigravity|none>]... [--block <file|none>]...
         [--gate <id>=<reword|keep>]... [--slow <glob|none>]... [--input <test glob>=<input glob|none>]...
         [--exclude <test glob>]... [--no-trust] [--no-warmup]
       squeal setup --plan [--json]
       squeal setup --check [--json]
       squeal setup --allow-container <target>... [--compose-project <name>]
";

pub(crate) fn root(io: &mut Io<'_>, cmd: &str) -> Option<PathBuf> {
    squeal_store::layout::find_worktree_root(&io.cwd).or_else(|| {
        let _ = writeln!(
            io.stderr,
            "squeal {cmd}: {} is not inside a git worktree",
            io.cwd.display()
        );
        None
    })
}

pub fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    match command(args, io) {
        Ok(code) => code,
        Err(e) => {
            let _ = write!(io.stderr, "squeal setup: {e}\n\n{USAGE}");
            2
        }
    }
}
fn command(args: &[String], io: &mut Io<'_>) -> Result<u8, String> {
    if args
        .iter()
        .any(|a| a.starts_with("--allow-container") || a.starts_with("--compose-project"))
    {
        return containers::allow(args, io);
    }
    let has = |key| args.iter().any(|a| a == key);
    let readonly = has("--plan") || has("--check");
    let choices = if readonly {
        if let Some(arg) = args
            .iter()
            .find(|a| !matches!(a.as_str(), "--plan" | "--check" | "--json"))
        {
            return Err(format!("unknown argument \"{arg}\""));
        }
        if has("--plan") && has("--check") {
            return Err("takes --plan or --check, not both".into());
        }
        args::Choices::default()
    } else {
        args::choices(args, true)?
    };
    let Some(root) = root(io, "setup") else {
        return Ok(1);
    };
    let look = crate::status_wait::look::first(&root);
    let mut plan = match plan::read(&root, &choices.harnesses, true, io) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal setup: {e}");
            return Ok(1);
        }
    };
    if !readonly {
        look.lead(io.stdout);
        return Ok(flow::run(&root, plan, choices, io));
    }
    let v = &mut plan.json;
    if has("--json") {
        look.tell(v);
        let _ = writeln!(io.stdout, "{}", to_string_pretty(v));
    } else {
        look.lead(io.stdout);
        let _ = write!(io.stdout, "{}", format::text(v));
    }
    Ok(u8::from(has("--check") && !list(&v["outdated"]).is_empty()))
}

pub(crate) fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn yes(v: &Value) -> bool {
    v.as_bool() == Some(true)
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn strings(v: &Value) -> Vec<&str> {
    list(v).iter().filter_map(Value::as_str).collect()
}
fn fields(v: &Value) -> impl Iterator<Item = (&str, &Value)> {
    v.as_object()
        .into_iter()
        .flat_map(Object::iter)
        .filter_map(|(k, v)| Some((k.as_str()?, v)))
}
fn insert(v: &mut Value, key: &str, val: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(key, val);
    }
}
fn unique<T: PartialEq>(out: &mut Vec<T>, v: T) {
    if !out.contains(&v) {
        out.push(v);
    }
}
pub(crate) fn read_json(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| parse(&t).ok())
        .unwrap_or(Value::Null)
}
fn dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}
fn join(dir: &str, file: &str) -> String {
    squeal_text::posix::normalize(&if dir.is_empty() {
        file.to_owned()
    } else {
        format!("{dir}/{file}")
    })
}
fn matcher(glob: &str) -> Result<InputMatcher, String> {
    InputMatcher::new([&glob.into()])
        .map_err(|e| e.to_string().trim_start_matches("squeal: ").to_owned())
}
fn matches(glob: &str, path: &str) -> bool {
    matcher(glob).is_ok_and(|m| m.matches(path))
}
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let result = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args[0]))?;
    if result.status.success()
        || (result.status.code() == Some(1)
            && matches!(args[0], "diff" | "check-ignore" | "config"))
    {
        Ok(String::from_utf8_lossy(&result.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&result.stderr).trim().to_owned())
    }
}

/// Avoid partial rewrites of existing user files. Never follow a final symlink.
pub(crate) fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_file_name(format!(".squeal-{}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        if path.is_symlink() {
            return Err(std::io::Error::other("refusing to overwrite a symlink"));
        }
        let mut file = fs::File::create_new(&tmp)?;
        let mut replace = || {
            if let Ok(meta) = path.metadata() {
                file.set_permissions(meta.permissions())?;
            }
            file.write_all(text.as_bytes())?;
            fs::rename(&tmp, path)
        };
        replace().inspect_err(|_| {
            let _ = fs::remove_file(tmp);
        })
    };
    write().map_err(|e| format!("could not write {}: {e}", path.display()))
}
