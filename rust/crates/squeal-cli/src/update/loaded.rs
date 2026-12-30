//! 032-446, ADR 0006 decision 6: a stable hook, waiter, hook runner shell or
//! command that is already running keeps its old code and can write a store
//! after every file is switched. Its argv names the entry it runs from one of
//! the stable trees the switch replaces. That is evidence for a bounded
//! refusal, never for a signal. Mirrors install.sh's `loaded`.
mod argv;
use super::{
    Io, Paths, Result,
    active::{Active, Host, Kind},
    codex, container,
    harness::children,
    install::{Node, Plan, Target},
};
use argv::{Interpreter, code_args, interpreter};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

pub(super) struct Stable {
    trees: Vec<PathBuf>,
    launcher: PathBuf,
    /// Entries already native before this run: never a stable writer.
    settled: BTreeSet<PathBuf>,
}

impl Paths {
    pub fn stable(&self, io: &Io<'_>) -> Result<Stable> {
        let mut plan = Plan::new();
        let mut trees = children(&self.native.join("rollback/0.1.812"))?;
        for (dir, harness) in self.plugin_paths(io, &mut trees)? {
            self.wrappers(&mut plan, &dir, harness)?;
            trees.push(dir);
        }
        for name in ["pi", "opencode"] {
            trees.extend(children(&self.data.join(name))?);
        }
        plan.insert(self.launcher.clone(), Target::Launcher);
        let mut settled = BTreeSet::new();
        let binary = self.native.join("current/bin/squeal");
        for (path, target) in plan {
            if matches!(target, Target::Restore) {
                if codex::settled(&path, &binary)? {
                    settled.insert(path);
                }
                continue;
            }
            let after = self.after(target);
            if Node::read(&path).is_ok_and(|node| node == after) {
                settled.insert(path);
            }
        }
        for tree in trees.clone() {
            if let Ok(real) = tree.canonicalize()
                && real != tree
            {
                trees.push(real);
            }
        }
        Ok(Stable {
            trees,
            launcher: self.launcher.clone(),
            settled,
        })
    }
}

fn delimiter(c: char) -> bool {
    c.is_whitespace() || c == '\'' || c == '"'
}

impl Stable {
    /// The first stable entry `text` names at a word start.
    fn entry(&self, text: &str) -> Option<PathBuf> {
        let mut first: Option<(usize, PathBuf)> = None;
        let starts = |at: usize, eq: bool| {
            text[..at]
                .chars()
                .next_back()
                .is_none_or(|c| delimiter(c) || (eq && c == '='))
        };
        for tree in &self.trees {
            let prefix = format!("{}/", tree.display());
            for (at, _) in text.match_indices(&prefix) {
                let word = text[at + prefix.len()..]
                    .split(delimiter)
                    .next()
                    .unwrap_or("");
                let code = matches!(word, "hooks/run" | "bin/squeal" | "bin/squeal-launcher")
                    || word
                        .strip_prefix("dist/")
                        .is_some_and(|rest| !rest.is_empty());
                if code && starts(at, true) && first.as_ref().is_none_or(|(a, _)| at < *a) {
                    first = Some((at, PathBuf::from(format!("{prefix}{word}"))));
                }
            }
        }
        let launcher = self.launcher.to_string_lossy();
        for (at, _) in text.match_indices(launcher.as_ref()) {
            let ends = text[at + launcher.len()..]
                .chars()
                .next()
                .is_none_or(delimiter);
            if ends && starts(at, false) && first.as_ref().is_none_or(|(a, _)| at < *a) {
                first = Some((at, self.launcher.clone()));
            }
        }
        first.map(|(_, path)| path)
    }
}

impl Host {
    /// Stable writers now, as `PID n: ...` lines. Before the confirmed stop
    /// the `census` owns its daemons and their children (runner hosts), also
    /// the ones in containers.
    pub fn loaded(&self, stable: &Stable, census: &[Active]) -> Result<Vec<(i64, String)>> {
        let table = self.ps.process_table(None, None)?;
        let me = f64::from(squeal_presence::host::uid());
        let parents: BTreeMap<i64, i64> = table
            .iter()
            .filter(|r| r.uid == Some(me))
            .map(|r| (r.pid as i64, r.ppid as i64))
            .collect();
        let chain = |mut pid: i64| {
            let mut seen = vec![];
            while parents.contains_key(&pid) && !seen.contains(&pid) {
                seen.push(pid);
                pid = parents[&pid];
            }
            seen
        };
        // The caller is this process and its own ancestors, never their siblings.
        let callers = chain(i64::from(std::process::id()));
        let covered = |pid| {
            let pids = chain(pid);
            pids.iter()
                .any(|p| census.iter().any(|c| c.pid == *p && c.container.is_none()))
        };
        let held: BTreeSet<_> = parents
            .keys()
            .filter(|pid| covered(**pid))
            .filter_map(|pid| container::entered(&self.ps.cmdline(*pid as f64)?))
            .collect();
        // Not a session that someone started by hand in that container.
        let hosted = |pid| {
            let mut above = chain(pid).into_iter();
            above.any(|p| {
                let argv = self.ps.cmdline(p as f64);
                argv.is_some_and(|argv| argv.iter().any(|a| a == "runner-host"))
            })
        };
        let mut found = vec![];
        for &pid in parents.keys() {
            if callers.contains(&pid) || covered(pid) {
                continue;
            }
            let Some(argv) = self.ps.cmdline(pid as f64) else {
                continue;
            };
            let text = argv.join(" ");
            if !cfg!(target_os = "linux") && stable.entry(&text).is_none() {
                continue;
            }
            let Some(kind) = interpreter(pid) else {
                continue;
            };
            // Exact argv on Linux. Darwin's ps joins it, and a TS daemon's
            // title is one string: every word counts there.
            let exact = cfg!(target_os = "linux")
                && kind != Interpreter::Unknown
                && (argv.len() > 1 || argv.first().is_some_and(|a| !a.contains(' ')));
            let code = exact
                .then(|| code_args(kind == Interpreter::Node, &argv))
                .flatten();
            let id = container::of(pid).ok().flatten();
            if id
                .as_ref()
                .is_some_and(|id| held.contains(id) && hosted(pid))
            {
                continue;
            }
            // A container can use our entry at a path outside every tree
            // known to the host. Compare only code arguments, never data.
            let mounted = id.as_ref().and_then(|_| {
                let lookup = |arg: &str| self.entries.mounted(pid, arg.as_ref());
                match &code {
                    Some(args) => args.iter().find_map(|arg| lookup(arg)),
                    None => argv.iter().find_map(|arg| lookup(arg)),
                }
            });
            let entry = mounted.cloned().or_else(|| match code {
                Some(code) => code.into_iter().find_map(|a| stable.entry(a)),
                None => stable.entry(&text),
            });
            let Some(entry) = entry.filter(|e| !stable.settled.contains(e)) else {
                continue;
            };
            if id.is_some() && mounted.is_none() && container::foreign(pid, &entry).unwrap_or(false)
            {
                continue;
            }
            found.push((pid, line(pid, &entry, &stable.launcher, id.as_deref())));
        }
        Ok(found)
    }

    /// Short stable hooks end within their 2 s harness timeout. A waiter or a
    /// slow Stop can run for an hour: refuse with advice instead of waiting.
    /// The final check also lists any TS daemon, however it started.
    pub fn drain(&self, stable: &Stable, census: &[Active], early: bool) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let mut found = self.loaded(stable, census)?;
            let late = if early { vec![] } else { self.discover()? };
            for p in census.iter().filter(|p| early && p.container.is_some()) {
                if self.alive(p)? {
                    add(&mut found, p);
                }
            }
            late.iter().for_each(|p| add(&mut found, p));
            if found.is_empty() {
                return Ok(());
            }
            if Instant::now() >= end {
                return Err(refusal(&found, early).into());
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn add(found: &mut Vec<(i64, String)>, p: &Active) {
    if p.kind != Kind::Native && !found.iter().any(|(pid, _)| *pid == p.pid) {
        found.push((p.pid, p.line()));
    }
}

fn line(
    pid: i64,
    entry: &std::path::Path,
    launcher: &std::path::Path,
    container: Option<&str>,
) -> String {
    let name = entry
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = entry.to_string_lossy();
    let what = if entry == launcher || path.contains("/bin/squeal") {
        "launcher".into()
    } else if name == "run" {
        "hook runner".into()
    } else if name == "waiter.mjs" {
        "idle waiter".into()
    } else if path.contains("/dist/cli/") {
        "command".into()
    } else {
        let event = name
            .strip_suffix(".mjs")
            .or_else(|| name.strip_suffix(".cjs"))
            .or_else(|| name.strip_suffix(".js"));
        format!("hook {}", event.unwrap_or(&name))
    };
    #[cfg(target_os = "linux")]
    let place = std::fs::read_link(format!("/proc/{pid}/cwd"))
        .map_or(String::new(), |cwd| format!(" in {}", cwd.display()));
    #[cfg(not(target_os = "linux"))]
    let place = String::new();
    let place = container.map_or(place, |id| format!(" {}", container::name(id)));
    format!("PID {pid}: Squeal 0.1 {what} ({path}){place}")
}

pub(super) fn refusal(found: &[(i64, String)], early: bool) -> String {
    let lines: Vec<&str> = found.iter().map(|(_, line)| line.as_str()).collect();
    format!(
        "Squeal 0.1 processes are still running and could write after the switch:\n  {}\nEnd those sessions or let them finish, then retry. Squeal does not stop them. {}{}",
        lines.join("\n  "),
        if lines
            .iter()
            .any(|l| l.contains(" in container ") || l.contains(" in another container "))
        {
            "For a daemon in a container, run `squeal stop` there. "
        } else {
            ""
        },
        if early {
            "Nothing changed."
        } else {
            "The previous installation was restored."
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entries_start_words_inside_trees() {
        let stable = Stable {
            trees: vec!["/c/my plugins/s".into()],
            launcher: "/h/bin/squeal".into(),
            settled: BTreeSet::new(),
        };
        let text = "squeal repo daemon @1 /c/my plugins/s/dist/cli/squeal.mjs daemon /r";
        assert_eq!(
            stable.entry(text),
            Some("/c/my plugins/s/dist/cli/squeal.mjs".into())
        );
        assert_eq!(
            stable.entry("--import=/c/my plugins/s/dist/x.cjs"),
            Some("/c/my plugins/s/dist/x.cjs".into())
        );
        assert_eq!(stable.entry("x/c/my plugins/s/dist/a.mjs"), None);
        assert_eq!(stable.entry("/c/my plugins/s/dist/"), None);
        assert_eq!(stable.entry("/c/my plugins/s/README"), None);
        assert_eq!(
            stable.entry("sh /h/bin/squeal status"),
            Some("/h/bin/squeal".into())
        );
        assert_eq!(stable.entry("/h/bin/squeal2"), None);
    }
}
