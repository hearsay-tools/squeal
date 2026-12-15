//! D13. Publish a parentless results commit and prune only refs whose
//! placement is known, in the same push. No local refs name the object.
mod dates;
mod placement;
use crate::{
    codec::read_bundle,
    parts::now,
    select::transport::{NAME, bytes, call, carry, sha},
};
use squeal_json::Value;
use squeal_store::layout::{find_worktree_root, normalize};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::Path,
};

pub const PUBLISH_USAGE: &str = "usage: squeal ci publish <export> [--keep <n>]\n";
const LOCAL: u64 = 30;
const NETWORK: u64 = 120;

type Refs = BTreeMap<String, String>;

fn parse(args: &[String]) -> Result<(&str, usize), String> {
    let mut tokens = args.iter().map(String::as_str);
    let mut keep = 100;
    let mut files = Vec::new();
    while let Some(arg) = tokens.next() {
        if arg == "--keep" || arg.starts_with("--keep=") {
            let digits = arg
                .strip_prefix("--keep=")
                .or_else(|| tokens.next())
                .unwrap_or_default();
            if digits.is_empty()
                || digits.starts_with('0')
                || !digits.bytes().all(|c| c.is_ascii_digit())
            {
                return Err("--keep takes a whole number of main commits, at least 1".into());
            }
            keep = digits.parse().unwrap_or(usize::MAX);
        } else if arg.starts_with("--") {
            return Err(format!("unknown option \"{arg}\""));
        } else {
            files.push(arg);
        }
    }
    match files.as_slice() {
        [] => Err("names no export".into()),
        [file] => Ok((file, keep)),
        _ => Err("takes one export".into()),
    }
}

/// Arguments following `ci publish`. Return exit status, stdout and stderr.
pub fn run_cli(args: &[String], cwd: &Path) -> (i32, String, String) {
    let (file, keep) = match parse(args) {
        Ok(v) => v,
        Err(e) => {
            return (
                2,
                String::new(),
                format!("squeal ci publish: {e}\n{PUBLISH_USAGE}"),
            );
        }
    };
    let cwd = crate::parts::physical_cwd(cwd);
    let cwd = cwd.as_path();
    match publish(cwd, file, keep) {
        Ok(out) => (0, out, String::new()),
        Err(why) => (
            1,
            String::new(),
            format!("squeal ci publish: {why}; published nothing\n"),
        ),
    }
}

fn publish(cwd: &Path, file: &str, keep: usize) -> Result<String, String> {
    if let Ok(event) = env::var("GITHUB_EVENT_NAME")
        && matches!(event.as_str(), "pull_request" | "pull_request_target")
    {
        return Err(format!(
            "a {event} run never publishes (GITHUB_EVENT_NAME={event}): code a pull request brings must not write results refs"
        ));
    }
    let root = find_worktree_root(cwd)
        .ok_or_else(|| format!("{} is not inside a git worktree", cwd.display()))?;
    let path = normalize(&cwd.join(file));
    let data = fs::read(&path).map_err(|e| {
        format!(
            "cannot read {}: {}",
            path.display(),
            squeal_policy::node_error(&e, "open", &path)
        )
    })?;
    let bundle = read_bundle(&data)?;
    if carry(&bundle) {
        return Err("the export is a carry export (ci export --carry or --select)".into());
    }
    let header = &bundle["header"];
    let id = header["commit"]
        .as_str()
        .ok_or("the export names no commit (an unborn HEAD)")?;
    if !sha(id) || !held(&root, id) {
        return Err(format!(
            "this checkout does not hold commit {id}; publish from a checkout of it"
        ));
    }
    let policy = squeal_policy::load_policy(&root);
    let prefix = policy
        .policy
        .get("shared")
        .and_then(|s| s["ref"].as_str())
        .unwrap_or("refs/squeal");
    let clock = now();
    let result = result_commit(&root, id, header, &data)
        .map_err(|why| format!("cannot store the export: {why}"))?;
    let existing = remote_exports(&root, prefix)
        .map_err(|why| format!("cannot list origin's results refs: {why}"))?;
    let plan = placement::place(&root, prefix, id, &existing, keep, clock);
    let name = format!("{prefix}/{id}");
    let pushed = push(&root, prefix, &name, &result, &plan, &existing)
        .map_err(|why| format!("cannot push {name}: {why}"))?;
    Ok(plan.report(&name, keep, &pushed))
}

fn held(root: &Path, id: &str) -> bool {
    bytes(
        root,
        &["cat-file", "-e", &format!("{id}^{{commit}}")],
        LOCAL,
        false,
    )
    .is_ok()
}
fn local(root: &Path, args: &[&str]) -> Result<String, String> {
    let data = bytes(root, args, LOCAL, false)?;
    Ok(String::from_utf8_lossy(&data).trim_end_matches('\n').into())
}
fn label(id: &str, source: &Value) -> String {
    let short = &id[..8];
    if source["kind"] == "local" {
        return format!("local export at {short}");
    }
    let run = source["runId"].as_str().unwrap_or("?");
    let repo = source["repository"]
        .as_str()
        .unwrap_or("an unnamed repository");
    format!("CI run {run} on {repo} at {short}")
}
fn result_commit(root: &Path, id: &str, header: &Value, bytes: &[u8]) -> Result<String, String> {
    let store = |args: &[&str], data: &[u8], env: &[(String, String)]| -> Result<String, String> {
        let answer = call(root, args, LOCAL, false, Some(data), env)?.success()?;
        Ok(String::from_utf8_lossy(&answer).trim().into())
    };
    let blob = store(&["hash-object", "-w", "--stdin"], bytes, &[])?;
    let tree = store(
        &["mktree"],
        format!("100644 blob {blob}\t{NAME}\n").as_bytes(),
        &[],
    )?;
    let created = match header["createdAt"] {
        Value::Real(ms) => ms,
        Value::Int(ms) => ms as f64,
        _ => return Err("missing export time".into()),
    };
    let date = format!("{} +0000", (created / 1000.).floor());
    let mut identity = Vec::new();
    for role in ["AUTHOR", "COMMITTER"] {
        identity.push((format!("GIT_{role}_NAME"), "Squeal".into()));
        identity.push((format!("GIT_{role}_EMAIL"), "squeal@invalid".into()));
        identity.push((format!("GIT_{role}_DATE"), date.clone()));
    }
    let message = format!(
        "Squeal results for {id}\n\n{}\n",
        label(id, &header["source"])
    );
    store(
        &["commit-tree", "--no-gpg-sign", &tree],
        message.as_bytes(),
        &identity,
    )
}

fn remote_exports(root: &Path, prefix: &str) -> Result<Refs, String> {
    let prefix = format!("{prefix}/");
    let listing = bytes(
        root,
        &["ls-remote", "origin", &format!("{prefix}*")],
        NETWORK,
        true,
    )?;
    let mut refs = Refs::new();
    for line in String::from_utf8_lossy(&listing).lines() {
        if let Some((oid, name)) = line.split_once('\t')
            && let Some(id) = name.strip_prefix(&prefix)
            && sha(id)
            && sha(oid)
        {
            refs.insert(id.into(), oid.into());
        }
    }
    Ok(refs)
}

fn push(
    root: &Path,
    prefix: &str,
    name: &str,
    result: &str,
    plan: &placement::Plan,
    existing: &Refs,
) -> Result<HashSet<String>, String> {
    let mut args = vec!["push".into(), "--porcelain".into(), "--no-verify".into()];
    for id in &plan.orphans {
        args.push(format!("--force-with-lease={prefix}/{id}:{}", existing[id]));
    }
    args.push("origin".into());
    args.push(format!("+{result}:{name}"));
    for id in plan.old.iter().chain(&plan.orphans) {
        args.push(format!(":{prefix}/{id}"));
    }
    let argv = args.iter().map(String::as_str).collect::<Vec<_>>();
    let answer = call(root, &argv, NETWORK, true, None, &[])?;
    // One rejected deletion must not turn a successful publish into a failure.
    let mut updated = HashSet::new();
    for line in String::from_utf8_lossy(&answer.stdout).lines() {
        let mut fields = line.split('\t');
        if let (Some(flag), Some(pair)) = (fields.next(), fields.next())
            && flag.len() == 1
            && flag != "!"
            && let Some((_, dest)) = pair.split_once(':')
        {
            updated.insert(dest.to_owned());
        }
    }
    if !updated.contains(name) {
        return Err(answer.error.unwrap_or_else(|| "git exited 0".into()));
    }
    Ok(updated
        .into_iter()
        .filter_map(|s| Some(s.rsplit_once('/')?.1.to_owned()))
        .collect())
}
