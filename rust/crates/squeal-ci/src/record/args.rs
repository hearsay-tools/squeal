use super::*;
use crate::select::read_manifest;
use squeal_json::array;
use std::collections::{HashMap, HashSet};

pub const RECORD_USAGE: &str = "usage: squeal ci record [--out <dir>] [--shard <i>/<n>] [--select <manifest> [--project <name>]...] -- <command> [args...]\n";
#[derive(Debug)]
pub struct RecordArgs {
    pub out: Option<String>,
    pub select: Option<String>,
    pub shard: Option<(i64, i64)>,
    pub projects: Vec<String>,
    pub command: Vec<String>,
}
fn shard_of(s: &str) -> Result<(i64, i64), String> {
    let parse = |v: &str| {
        v.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| v.parse::<i64>().ok())
            .flatten()
    };
    s.split_once('/')
        .and_then(|(i, n)| Some((parse(i)?, parse(n)?)))
        .filter(|&(i, n)| i >= 1 && i <= n)
        .ok_or_else(|| format!("--shard {s}: write <i>/<n> with 1 <= i <= n"))
}
pub fn parse_record(args: &[String]) -> Result<RecordArgs, String> {
    let mut values: HashMap<&str, Vec<String>> = HashMap::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--" {
            let command = iter.cloned().collect::<Vec<_>>();
            if command.is_empty() {
                return Err("no command after --".into());
            }
            for k in ["--out", "--select", "--shard"] {
                if values.get(k).is_some_and(|v| v.len() > 1) {
                    return Err(format!("{k} is given more than once"));
                }
            }
            let projects = values.remove("--project").unwrap_or_default();
            let mut one = |k: &str| values.remove(k).and_then(|mut s| s.pop());
            let select = one("--select");
            if select.is_none() && !projects.is_empty() {
                return Err("--project filters a --select manifest: name it".into());
            }
            return Ok(RecordArgs {
                out: one("--out"),
                select,
                shard: one("--shard").as_deref().map(shard_of).transpose()?,
                projects,
                command,
            });
        }
        let (k, v) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let noun = match k {
            "--out" => "directory",
            "--select" => "manifest",
            "--shard" => "shard",
            "--project" => "project",
            _ => return Err(format!("unknown argument \"{arg}\"")),
        };
        let v = v
            .or_else(|| iter.next().map(String::as_str))
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .ok_or_else(|| format!("{k} names no {noun}"))?;
        values.entry(k).or_default().push(v.to_owned());
    }
    Err("no command: put it after --".into())
}
/// A malformed manifest runs everything. A contradictory shard is a usage error.
pub fn manifest_for(args: &RecordArgs, cwd: &Path) -> Result<(Value, Option<String>), String> {
    let Some(spec) = &args.select else {
        return Ok((Value::Null, None));
    };
    let path = normalize(&cwd.join(spec));
    let read = fs::read_to_string(&path)
        .map_err(|e| {
            format!(
                "it does not read ({})",
                squeal_policy::node_error(&e, "open", &path)
            )
        })
        .and_then(|s| read_manifest(&s));
    match read {
        Err(e) => {
            let split = args.shard.map_or_else(String::new, |(i, n)| {
                format!(", split by hash for shard {i}/{n}")
            });
            Ok((
                Value::Null,
                Some(format!("--select {spec}: {e}; every spec runs{split}")),
            ))
        }
        Ok(plan) => {
            let count = items(&plan["shards"]).len() as i64;
            if let Some((i, n)) = args.shard
                && count != 0
                && count != n
            {
                return Err(format!(
                    "--shard {i}/{n} disagrees with the manifest's {count} shards"
                ));
            }
            Ok((plan, None))
        }
    }
}
pub(super) fn slice(root: &Path, a: &RecordArgs, plan: &Value) -> Option<Value> {
    if a.select.is_none() || plan.is_null() && a.shard.is_none() {
        return None;
    }
    let mut scope = HashSet::new();
    let mut drop = vec![];
    let mut assigned = vec![];
    for p in items(&plan["projects"]) {
        let name = text(&p["project"]);
        if p["runner"] != "vitest"
            || !a.projects.is_empty() && !a.projects.iter().any(|s| s == name)
        {
            continue;
        }
        scope.insert(name);
        if p["full"].as_bool() == Some(false) {
            for path in strings(&p["kept"]) {
                drop.push(format!("{name}\0{path}"));
            }
        }
    }
    if a.shard.is_some() {
        for s in items(&plan["shards"]) {
            for f in items(&s["files"]) {
                let name = text(&f["project"]);
                if scope.contains(name) {
                    assigned.push(array![
                        format!("{name}\0{}", text(&f["path"])),
                        s["index"].clone()
                    ]);
                }
            }
        }
    }
    Some(
        object! {"root"=>root.display().to_string(),"shard"=>a.shard.map(|(i,n)|object!{"index"=>i,"count"=>n}),"drop"=>drop,"assigned"=>assigned},
    )
}
