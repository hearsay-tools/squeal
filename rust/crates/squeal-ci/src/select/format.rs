//! D37-38. The shard view narrows the manifest's `shards`, never its totals.
use super::{Args, FORMAT, Plan, Project, args::Shards, say};
use squeal_json::{object, to_string, to_string_pretty};
use squeal_keys::js::sorted_unique;
use std::{env, fs::OpenOptions, io::Write, path::Path};

pub(super) fn trim_dir(cwd: &str) -> &str {
    let dir = cwd
        .strip_prefix("./")
        .map_or(cwd, |s| s.trim_start_matches('/'))
        .trim_end_matches('/');
    if dir == "." { "" } else { dir }
}
fn relative<'a>(path: &'a str, cwd: &str) -> &'a str {
    let dir = trim_dir(cwd);
    if dir.is_empty() {
        return path;
    }
    path.strip_prefix(dir)
        .and_then(|p| p.strip_prefix('/'))
        .unwrap_or(path)
}

pub(super) fn unsafe_argument(runner: &str, path: &str, cwd: &str) -> bool {
    match runner {
        "node-test" => {
            let token = relative(path, cwd);
            token.starts_with('-')
                || token.contains('\\')
                || token
                    .split_once('{')
                    .and_then(|(_, s)| s.split_once(','))
                    .is_some_and(|(_, s)| s.contains('}'))
        }
        "pytest" => path.starts_with('-') || path.contains('['),
        "jest" => path.starts_with('-'),
        _ => false,
    }
}

fn validate(plan: &Plan, a: &Args) -> Result<(), String> {
    let runners = sorted_unique(plan.projects.iter().map(|p| &p.runner));
    let sharded = !matches!(a.shards, Shards::None) || a.github;
    if runners.len() > 1 && (sharded || a.format() == "args") {
        return Err(format!(
            "the plan holds runners {}; name one with --runner or --project",
            runners.join(", ")
        ));
    }
    if a.relative && plan.projects.len() != 1 {
        return Err(format!(
            "--relative-to-cwd needs one project; the plan holds {}",
            plan.projects.len()
        ));
    }
    if let Some((i, n)) = a.pick
        && plan.bins.len() != n
    {
        return Err(format!(
            "--shard {i}/{n} names {n} shards; the plan has {}",
            plan.bins.len()
        ));
    }
    Ok(())
}

fn manifest(plan: &Plan, a: &Args) -> String {
    let projects = plan.projects.iter().map(Project::json).collect::<Vec<_>>();
    let shards = plan
        .bins
        .iter()
        .enumerate()
        .filter(|(i, _)| a.pick.is_none_or(|(pick, _)| i + 1 == pick))
        .map(|(i, b)| b.json(i + 1, plan.bins.len()))
        .collect::<Vec<_>>();
    let json = object! {
        "format"=>FORMAT,"to"=>object!{"commit"=>plan.commit.as_deref()},
        "exports"=>&plan.exports,"full"=>plan.full(),"reasons"=>&plan.reasons,
        "projects"=>projects,"shards"=>shards,
    };
    to_string_pretty(&json) + "\n"
}

pub(super) fn render(plan: &Plan, a: &Args) -> Result<String, String> {
    validate(plan, a)?;
    if a.format() == "json" {
        return Ok(manifest(plan, a));
    }
    let cwds = sorted_unique(plan.projects.iter().map(|p| p.cwd.as_deref().unwrap_or("")));
    let cwd = cwds.first().map_or("", String::as_str);
    let files: Vec<&str> = match a.pick {
        Some((i, _)) => plan.bins[i - 1]
            .files
            .iter()
            .map(|(_, path)| path.as_str())
            .collect(),
        None => plan
            .projects
            .iter()
            .flat_map(|p| p.selected.iter().map(|f| f.path.as_str()))
            .collect(),
    };
    let mut paths = sorted_unique(
        files
            .into_iter()
            .map(|p| if a.relative { relative(p, cwd) } else { p }),
    );
    if a.format() == "args" {
        let Some(runner) = plan
            .projects
            .first()
            .map(|p| p.runner.as_str())
            .or_else(|| a.one("--runner"))
        else {
            return Ok(String::new());
        };
        if runner == "node-test" && cwds.len() != 1 {
            return Err("--format args: the node-test projects have different cwds; name one with --project".into());
        }
        if let Some(bad) = paths.iter().find(|p| unsafe_argument(runner, p, cwd)) {
            return Err(format!(
                "--format args: {bad} is no safe {runner} argument; run its full command"
            ));
        }
        match runner {
            "node-test"=> for path in &mut paths {
                let mut escaped=String::new();
                for c in relative(path,cwd).chars(){
                    if "*?[]{}()".contains(c) { escaped.extend(['[',c,']']); } else {escaped.push(c);}
                }
                *path=escaped;
            },
            "pytest"=>(),
            "jest"=>if !paths.is_empty(){paths.insert(0,"--runTestsByPath".into());},
            "vitest"=>return Err("--format args refuses vitest: its arguments are substring filters; run the manifest with squeal ci record --select <manifest>".into()),
            _=>return Err(format!("--format args has no form for runner \"{runner}\"; use --format list")),
        }
    }
    let mut out = String::new();
    for path in paths {
        out.push_str(&path);
        out.push(if a.nul { '\0' } else { '\n' });
    }
    Ok(out)
}

pub(super) fn write_outputs(plan: &Plan, cwd: &Path, err: &mut String) {
    let Some(file) = env::var_os("GITHUB_OUTPUT").filter(|p| !p.is_empty()) else {
        say(
            err,
            "--github-output: GITHUB_OUTPUT is not set; wrote no outputs",
        );
        return;
    };
    let path = Path::new(&file);
    let count = plan.bins.len();
    let matrix = to_string(&object! {"shard"=>(1..=count as i64).collect::<Vec<_>>()});
    let commits = plan
        .exports
        .iter()
        .filter(|e| e.get("ignored").is_none())
        .filter_map(|e| e["commit"].as_str())
        .collect::<Vec<_>>()
        .join(",");
    let data = format!(
        "full={}\nselected_count={}\nshard_count={count}\nmatrix={matrix}\nexport_commits={commits}\n",
        plan.full(),
        plan.selected()
    );
    if let Err(e) = OpenOptions::new()
        .append(true)
        .create(true)
        .open(cwd.join(path))
        .and_then(|mut f| f.write_all(data.as_bytes()))
    {
        say(
            err,
            &format!(
                "--github-output: cannot append to {} ({})",
                path.display(),
                squeal_policy::node_error(&e, "open", path)
            ),
        );
    }
}
