//! Prefer the store's actual project/file pairs, then the project's own Vitest listing.
use super::*;
use squeal_states::{
    model::Validity,
    states::{class_of, read_worktree_states},
};
use squeal_store::{
    StoreKind,
    layout::{StorePaths, resolve_common_dir, worktree_id_for},
    repos,
};
use std::{
    collections::BTreeSet,
    io::Read,
    process::Stdio,
    time::{Duration, Instant},
};

pub(super) struct Listing {
    pub source: &'static str,
    pub paths: Vec<String>,
    pub entries: BTreeSet<(String, String)>,
    pub current: usize,
}
impl Listing {
    pub fn projects(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|(_, name)| self.source == "vitest" && !name.is_empty())
            .map(|(_, name)| name.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}
fn store(root: &Path) -> Option<Listing> {
    let id = worktree_id_for(root).ok()?;
    let paths = StorePaths::of(&resolve_common_dir(root).ok()??);
    squeal_store::read(&paths.store, StoreKind::Main, |snapshot| {
        let rows = repos::test_file_keys(snapshot, &id)?;
        if rows.is_empty() {
            return Ok(None);
        }
        let states = read_worktree_states(snapshot, &id)?;
        let mut current = 0;
        let mut entries = BTreeSet::new();
        for row in rows {
            let own = states.file(&row.test_file.id()).map(|f| &f.checks);
            current += usize::from(class_of(Some(&row), own) == Validity::Current);
            entries.insert((row.test_file.path, row.test_file.project));
        }
        Ok(Some(listed("store", entries, current)))
    })
    .ok()
    .flatten()
}
fn listed(source: &'static str, entries: BTreeSet<(String, String)>, current: usize) -> Listing {
    let mut paths = entries.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
    paths.dedup();
    Listing {
        source,
        paths,
        entries,
        current,
    }
}

/// Drain pipes while the child runs. Never wait for a grandchild holding a pipe open.
pub(super) fn probe(cmd: &mut Command, seconds: u64, stderr: bool) -> Option<String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let (send, recv) = std::sync::mpsc::channel();
    for (i, mut pipe) in [
        Box::new(child.stdout.take()?) as Box<dyn Read + Send>,
        Box::new(child.stderr.take()?),
    ]
    .into_iter()
    .enumerate()
    {
        let send = send.clone();
        std::thread::spawn(move || {
            let mut buf = String::new();
            let result = (&mut pipe).take(64 * 1024 * 1024).read_to_string(&mut buf);
            let _ = send.send((i, result.map(|_| buf)));
        });
    }
    let limit = Duration::from_secs(seconds);
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    let mut err = String::new();
    for _ in 0..2 {
        let (i, result) = recv
            .recv_timeout(limit.saturating_sub(start.elapsed()))
            .ok()?;
        if i == 0 {
            out = result.ok()?;
        } else if stderr {
            err = result.ok()?;
        }
    }
    Some(out + &err)
}
fn vitest(root: &Path, policy: &Value, exclude: &InputMatcher) -> Option<Listing> {
    let bin = root
        .ancestors()
        .map(|a| a.join("node_modules/.bin/vitest"))
        .find(|b| b.exists())?;
    let mut cmd = Command::new(bin);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("VITEST") {
            cmd.env_remove(key);
        }
    }
    cmd.current_dir(root)
        .args(["list", "--filesOnly", "--json"])
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");
    let stdout = probe(&mut cmd, 15, false)?;
    let pos = re!(r"(?m)^\[").find(&stdout)?.start();
    let rows = parse(&stdout[pos..]).ok()?;
    let mut entries = BTreeSet::new();
    let patterns = strings(&policy["excludeProjects"])
        .into_iter()
        .filter_map(|p| {
            regex::Regex::new(&format!("(?i)^{}$", regex::escape(p).replace("\\*", ".*"))).ok()
        })
        .collect::<Vec<_>>();
    for row in rows.as_array()? {
        let file = row["file"].as_str()?;
        let project = s(&row["projectName"]);
        if !project.is_empty() && patterns.iter().any(|re| re.is_match(project)) {
            continue;
        }
        let normalized = squeal_text::posix::normalize(file);
        if let Ok(rel) = Path::new(&normalized).strip_prefix(root) {
            let path = rel.to_str()?;
            if !path.is_empty() && !path.starts_with("..") && !exclude.matches(path) {
                entries.insert((path.into(), project.into()));
            }
        }
    }
    Some(listed("vitest", entries, 0))
}

pub(super) fn read(root: &Path, tracked: &[String], policy: &Value) -> Listing {
    if let Some(l) = store(root) {
        return l;
    }
    let exclude = InputMatcher::new(list(&policy["exclude"]).iter().filter_map(Value::as_js_str))
        .expect("settled policy");
    if let Some(l) = vitest(root, policy, &exclude) {
        return l;
    }
    let text = ["vitest.config", "vite.config"]
        .into_iter()
        .flat_map(|stem| {
            ["ts", "mts", "cts", "js", "mjs", "cjs"].map(|ext| format!("{stem}.{ext}"))
        })
        .find_map(|file| fs::read_to_string(root.join(file)).ok())
        .unwrap_or_default();
    let mut includes = vec![];
    let mut excludes = vec!["**/node_modules/**", "**/dist/**"];
    for caps in re!(r"\b(include|exclude)\s*:\s*\[([^\]]*)\]").captures_iter(&text) {
        let dest = if &caps[1] == "include" {
            &mut includes
        } else {
            &mut excludes
        };
        for literal in re!(r#"["'`]([^"'`]*)["'`]"#).captures_iter(caps.get(2).unwrap().as_str()) {
            dest.push(literal.get(1).unwrap().as_str());
        }
    }
    let source = if includes.is_empty() {
        includes.push("**/*.{test,spec}.?(c|m)[jt]s?(x)");
        "default"
    } else {
        "config-text"
    };
    let compile = |globs: Vec<&str>| {
        globs
            .into_iter()
            .filter_map(|g| {
                matcher(
                    &re!(r"\?\(([^)]*)\)").replace_all(g, |c: &regex::Captures<'_>| {
                        format!("{{,{}}}", c[1].replace('|', ","))
                    }),
                )
                .ok()
            })
            .collect::<Vec<_>>()
    };
    let (inc, exc) = (compile(includes), compile(excludes));
    let paths = tracked
        .iter()
        .filter(|p| {
            inc.iter().any(|g| g.matches(p))
                && !exc.iter().any(|g| g.matches(p))
                && !exclude.matches(p)
        })
        .cloned()
        .collect();
    Listing {
        source,
        paths,
        entries: BTreeSet::new(),
        current: 0,
    }
}
