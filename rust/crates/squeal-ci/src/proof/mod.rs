//! `squeal ci proof` (`src/core/ci/proof*.ts`, `src/cli/ci-proof.ts`).
mod guard;
mod report;
use crate::{
    codec::read_proof_bundle,
    git_names::{byte_names, decoded_name, git, git_bytes},
    withheld::strings,
};
use guard::{CONFIG, Config, Guard, config};
use report::{Comparison, Report};
use squeal_json::{JsString, Value, object, to_string_pretty};
use squeal_policy::InputMatcher;
use std::{collections::HashSet, fs, io::Write, path::Path};

pub const PROOF_USAGE: &str = "usage: squeal ci proof [--head <commit>] --against <commit>... [--ignore <glob>...] [--no-config-ignore] [--export <file|ref>...] [--json] [--github-output] [--exit-code]\n";
struct Args<'a> {
    head: &'a str,
    against: Vec<&'a str>,
    exports: Vec<&'a str>,
    ignore: InputMatcher,
    config: bool,
    json: bool,
    github: bool,
    exit: bool,
}
fn parse(args: &[String]) -> Result<Args<'_>, String> {
    let mut head = vec![];
    let mut against = vec![];
    let mut exports = vec![];
    let mut ignore = vec![];
    let mut config = true;
    let mut json = false;
    let mut github = false;
    let mut exit = false;
    let mut rest = args.iter().map(String::as_str);
    while let Some(arg) = rest.next() {
        let (k, v) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        if matches!(k, "--head" | "--against" | "--ignore" | "--export") {
            let val = v
                .or_else(|| rest.next())
                .filter(|s| !s.is_empty() && !s.starts_with("--"))
                .ok_or_else(|| format!("{k} takes a value"))?;
            match k {
                "--head" => head.push(val),
                "--against" => against.push(val),
                "--ignore" => ignore.push(JsString::from(val)),
                _ => exports.push(val),
            }
        } else {
            match arg {
                "--json" => json = true,
                "--github-output" => github = true,
                "--exit-code" => exit = true,
                "--no-config-ignore" => config = false,
                _ => return Err(format!("unknown argument \"{arg}\"")),
            }
        }
    }
    if head.len() > 1 {
        return Err("--head is given more than once".into());
    }
    if against.is_empty() {
        return Err("names no --against commit".into());
    }
    Ok(Args {
        head: head.first().copied().unwrap_or("HEAD"),
        against,
        exports,
        ignore: guard::matcher(&ignore).map_err(|e| format!("--ignore: {e}"))?,
        config,
        json,
        github,
        exit,
    })
}
fn commit(root: &Path, rev: &str) -> Option<String> {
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
}
fn from_ref(root: &Path, spec: &str) -> Result<Value, String> {
    let file = "squeal-results.json.gz";
    let bytes = git_bytes(root, &["cat-file", "blob", &format!("{spec}:{file}")])
        .map_err(|_| format!("{spec} holds no {file}"))?;
    let b = read_proof_bundle(&bytes).map_err(|e| format!("{spec}: {e}"))?;
    let name = spec.rsplit('/').next().unwrap_or_default();
    if matches!(name.len(), 40 | 64)
        && name.bytes().all(|b| b.is_ascii_hexdigit())
        && b["header"]["commit"] != name
    {
        let got = b["header"]["commit"].as_str().unwrap_or("null");
        return Err(format!(
            "{spec} holds the export of {:.8}, not of {:.8}",
            got, name
        ));
    }
    Ok(b)
}
fn load(root: &Path, cwd: &Path, s: &str) -> Result<Value, String> {
    let p = cwd.join(s);
    if p.is_file() {
        let bytes = fs::read(p).map_err(|e| format!("cannot read {s}: {e}"))?;
        read_proof_bundle(&bytes).map_err(|e| format!("{s}: {e}"))
    } else if commit(root, s).is_none() {
        Err(format!("{s} is neither a file nor a ref here"))
    } else {
        from_ref(root, s)
    }
}
fn carry(b: &Value) -> bool {
    b["header"]
        .get("carry")
        .is_some_and(|c| c.as_bool() != Some(false))
}
struct Evidence {
    given: Vec<Value>,
    carried: HashSet<String>,
    config: Config,
    head: String,
}
impl Evidence {
    fn candidate(
        &self,
        root: &Path,
        against: &str,
        args: &Args,
    ) -> Result<Comparison, (&'static str, String)> {
        let sha = commit(root, against).ok_or(("unavailable", "not a commit here".into()))?;
        let refusal = ("refused", "its export is a carry export".into());
        if self.carried.contains(&sha) {
            return Err(refusal);
        }
        let other = config(root, &sha, &mut vec![])
            .map_err(|e| ("refused", format!("{CONFIG} cannot guard ({e})")))?;
        let own = from_ref(root, &format!("{}/{sha}", self.config.prefix)).ok();
        if own.as_ref().is_some_and(carry) {
            return Err(refusal);
        }
        let mut guard = Guard::default();
        for b in self.given.iter().chain(&own) {
            guard.include(b);
        }
        let diff = git_bytes(
            root,
            &[
                "diff-tree",
                "-r",
                "--no-renames",
                "--name-only",
                "-z",
                &sha,
                &self.head,
            ],
        )
        .map_err(|e| ("unavailable", e))?;
        let (ignored, remaining) = byte_names(&diff)
            .into_iter()
            .map(decoded_name)
            .partition(|p| {
                (args.ignore.matches(p)
                    || args.config && self.config.ignore.as_ref().is_some_and(|m| m.matches(p)))
                    && !guard.protects(p)
                    && !self
                        .config
                        .inputs
                        .iter()
                        .chain(&other.inputs)
                        .any(|m| m.matches(p))
            });
        Ok(Comparison {
            commit: sha,
            remaining,
            ignored,
            export: own.is_some() || !self.given.is_empty(),
        })
    }
}
fn prove(cwd: &Path, args: &Args, r: &mut Report) -> Result<(), String> {
    let root = squeal_store::layout::find_worktree_root(cwd)
        .ok_or_else(|| format!("{} is not inside a git worktree", cwd.display()))?;
    let head = commit(&root, args.head)
        .ok_or_else(|| format!("--head {} is not a commit here", args.head))?;
    r.head = Some(head.clone());
    let config = config(&root, &head, &mut r.warnings)
        .map_err(|e| format!("{CONFIG} at --head cannot guard ({e})"))?;
    let mut ev = Evidence {
        given: vec![],
        carried: HashSet::new(),
        head,
        config,
    };
    for &s in &args.exports {
        match load(&root, cwd, s) {
            Err(e) => r.warnings.push(format!("--export {e}; not used")),
            Ok(b) if carry(&b) => {
                r.warnings.push(format!(
                    "--export {s} is a carry export, not full-suite evidence; refused"
                ));
                if let Some(c) = b["header"]["commit"].as_str() {
                    ev.carried.insert(c.into());
                }
            }
            Ok(b) => ev.given.push(b),
        }
    }
    for &a in &args.against {
        match ev.candidate(&root,a,args){Ok(c)=>r.consider(a,c),Err((status,reason))=>r.candidates.push(object!{"against"=>a,"commit"=>Value::Null,"status"=>status,"diffCount"=>Value::Null,"reason"=>reason})}
    }
    Ok(())
}
pub fn run_cli(args: &[String], cwd: &Path) -> (i32, String, String) {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            return (
                2,
                String::new(),
                format!("squeal ci proof: {e}\n{PROOF_USAGE}"),
            );
        }
    };
    let cwd = crate::parts::physical_cwd(cwd);
    let cwd = cwd.as_path();
    let mut r = Report::default();
    if let Err(e) = prove(cwd, &a, &mut r) {
        r.warnings.push(format!("{e}; nothing proven"));
    }
    let v = r.verdict();
    let mut err = String::new();
    let mut say = |s: &str| err.push_str(&format!("squeal ci proof: {s}\n"));
    for w in strings(&v["warnings"]) {
        say(&w);
    }
    let proven = v["proven"].as_bool() == Some(true);
    if a.github {
        if let Ok(file) = std::env::var("GITHUB_OUTPUT")
            && !file.is_empty()
        {
            let output = format!(
                "proven={proven}\nmatched_commit={}\ndiff_count={}\n",
                v["matchedCommit"].as_str().unwrap_or_default(),
                v["diffCount"].as_i64().unwrap_or_default()
            );
            if let Err(e) = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(cwd.join(&file))
                .and_then(|mut f| f.write_all(output.as_bytes()))
            {
                say(&format!("--github-output: cannot append to {file} ({e})"));
            }
        } else {
            say("--github-output: GITHUB_OUTPUT is not set; wrote no outputs");
        }
    }
    (
        i32::from(a.exit && !proven),
        if a.json {
            format!("{}\n", to_string_pretty(&v))
        } else {
            report::text(&v)
        },
        err,
    )
}
