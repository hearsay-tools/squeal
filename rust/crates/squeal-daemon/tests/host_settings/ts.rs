//! The Rust settings against TypeScript 0.1.812's daemon on one matrix of git layouts, user
//! configs (absent, malformed, extreme, symlinked spellings, problems), environments (XDG,
//! HOME, the registration's home for an empty HOME) and CPU counts, with and without a stored
//! note. Needs `SQUEAL_NODE` (Node 22.19 or later) and the repository's `src/` tree.

use crate::fixture::*;
use squeal_json::{Value, quote};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct Case {
    pub tree: Tree,
    pub env: Env,
    pub cpus: usize,
    pub last: Option<String>,
}

fn configs(t: &Tmp) -> Vec<String> {
    let main = std::fs::canonicalize(t.path("main")).unwrap();
    std::os::unix::fs::symlink(&main, t.path("main-link")).unwrap();
    let p = |path: &Path| path.display().to_string();
    let link = p(&t.path("main-link"));
    let bare = p(&std::fs::canonicalize(t.path("bare.git")).unwrap());
    let sep = p(&std::fs::canonicalize(t.path("sep.git")).unwrap());
    let sub = p(&t.path("super/m"));
    let main = p(&main);
    vec![
        String::new(), // absent
        format!(
            r#"{{"capacity":{{"hostSlots":64,"backgroundShare":0.5,"projects":{{"{main}":{{"slots":2}},"{link}":{{"slots":1}},"{sub}/":{{"slots":3}}}}}}}}"#
        ),
        "{".into(),
        format!(
            r#"{{"capacity":{{"hostSlots":1e300,"backgroundShare":-0,"projects":{{"{bare}":{{"slots":1e300}},"{sep}":{{"slots":3}}}}}}}}"#
        ),
        format!(
            r#"{{"capacity":{{"hostSlots":0,"backgroundShare":"1","groupSlotScope":"x","projects":{{"rel":{{"slots":1}},"{main}":{{"slots":2.5}},"{bare}":{{"slots":2,"x":1}}}},"y":1}},"runner":{{"hostIdleMinutes":-1}},"z":null}}"#
        ),
        "[]".into(),
        "dir".into(),
    ]
}

fn cases(l: &Layouts) -> Vec<Case> {
    let t = &l.tmp;
    let trees = [
        l.main(),
        l.linked(),
        l.bare(),
        l.separate(),
        l.separate_linked(),
        l.submodule(),
        l.submodule_linked(),
        Tree {
            root: t.path("main-link"),
            common: l.main().common,
        },
        // The common dir through a link: the candidate found is its real path.
        Tree {
            root: l.linked().root,
            common: t.path("main-link/.git"),
        },
    ];
    let configs = configs(t);
    let fallback = t.path("fallback");
    let mut out = Vec::new();
    for (k, text) in configs.iter().enumerate() {
        let file = format!("cfg-{k}/squeal/config.json");
        match text.as_str() {
            "" => {}
            "dir" => std::fs::create_dir_all(t.path(&file)).unwrap(),
            text => drop(t.write(&file, text)),
        }
        for (i, tree) in trees.iter().enumerate() {
            let cpus = [1, 4, 64][(i + k) % 3];
            // XDG names it, or an ignored relative XDG and HOME does.
            let env = if i % 2 == 0 {
                Env::new(&fallback).set(
                    "XDG_CONFIG_HOME",
                    t.path(&format!("cfg-{k}")).to_str().unwrap(),
                )
            } else {
                let home = t.path(&format!("home-{k}"));
                std::fs::create_dir_all(&home).unwrap();
                std::os::unix::fs::symlink(t.path(&format!("cfg-{k}")), home.join(".config")).ok();
                Env::new(&fallback)
                    .set("HOME", home.to_str().unwrap())
                    .set("XDG_CONFIG_HOME", "rel")
            };
            out.push(Case {
                tree: tree.clone(),
                env,
                cpus,
                last: None,
            });
        }
    }
    // An empty HOME: the registration's home stands in (TypeScript: the daemon's `homedir()`).
    t.write("fallback/.config/squeal/config.json", &configs[1]);
    for tree in [l.main(), l.bare()] {
        out.push(Case {
            tree,
            env: Env::new(&fallback).set("HOME", ""),
            cpus: 4,
            last: None,
        });
    }
    out
}

pub fn case_json(c: &Case) -> String {
    let var = |name: &str| {
        c.env
            .vars
            .get(&std::ffi::OsString::from(name))
            .map(|v| v.to_string_lossy().into_owned())
    };
    let mut env = Vec::new();
    for name in ["HOME", "XDG_CONFIG_HOME"] {
        if let Some(v) = var(name) {
            env.push(format!("{}:{}", quote(name), quote(&v)));
        }
    }
    format!(
        r#"{{"root":{},"common":{},"env":{{{}}},"cpus":{},"last":{}}}"#,
        quote(&c.tree.root.to_string_lossy()),
        quote(&c.tree.common.to_string_lossy()),
        env.join(","),
        c.cpus,
        c.last.as_deref().map_or("null".into(), quote),
    )
}

pub fn typescript(cases: &[Case], fallback: &Path) -> Vec<Value> {
    let node = std::env::var_os("SQUEAL_NODE")
        .expect("the ts tests need SQUEAL_NODE, a Node 22.19 or later");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host_settings/settings.mjs");
    let mut child = Command::new(node)
        .env_clear()
        // The daemon's own HOME stands in for an empty one; a conflicting XDG_CONFIG_HOME in the
        // process must not be read.
        .env("HOME", fallback)
        .env("XDG_CONFIG_HOME", "/nonexistent-shell-config")
        .arg("--disable-warning=ExperimentalWarning")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let list: Vec<String> = cases.iter().map(case_json).collect();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("[{}]", list.join(",")).as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    match squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap() {
        Value::Array(items) => items,
        other => panic!("not an array: {other:?}"),
    }
}

fn number(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        other => panic!("not a number: {other:?}"),
    }
}

pub fn compare(cases: &mut [Case], fallback: &Path) -> usize {
    let ts = typescript(cases, fallback);
    assert_eq!(ts.len(), cases.len());
    let mut notes = 0;
    for (c, t) in cases.iter().zip(&ts) {
        same(c, t);
        notes += t["notes"].as_array().map_or(0, Vec::len);
    }
    notes
}

/// The Rust settings of `c` are TypeScript's `t`: repository, slots, share, project and notes.
pub fn same(c: &Case, t: &Value) {
    assert!(t["error"].is_null(), "TypeScript threw: {}", t["error"]);
    let s = settings(&c.tree, &c.env, c.cpus);
    let at = format!("{} with {}", c.tree.root.display(), case_json(c));
    assert_eq!(
        s.repository.to_string_lossy(),
        t["repositoryRoot"].as_str().unwrap(),
        "{at}"
    );
    assert_eq!(s.config.host_slots as f64, number(&t["hostSlots"]), "{at}");
    assert_eq!(
        s.config.background_share,
        number(&t["backgroundShare"]),
        "{at}"
    );
    let project = s
        .config
        .project
        .as_ref()
        .map(|p| (p.id.clone(), p.slots as f64));
    let want = match &t["project"] {
        Value::Null => None,
        p => Some((p["id"].as_str().unwrap().to_owned(), number(&p["slots"]))),
    };
    assert_eq!(project, want, "{at}");
    let said: Vec<String> = t["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_owned())
        .collect();
    let ours: Vec<String> = s
        .note_after(c.last.as_deref())
        .map(str::to_owned)
        .into_iter()
        .collect();
    assert_eq!(ours, said, "{at}");
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_settings_match_typescript_on_every_layout_config_and_environment() {
    let l = Layouts::new("ts");
    let fallback = l.tmp.path("fallback");
    let mut all = cases(&l);
    let notes = compare(&mut all, &fallback);
    assert!(notes >= 20, "the matrix says notes ({notes})");
    // The same cases with the note already stored: nothing is said again.
    for c in &mut all {
        c.last = settings(&c.tree, &c.env, c.cpus).note;
    }
    assert_eq!(compare(&mut all, &fallback), 0);
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_large_common_configs_match_typescript() {
    let l = Layouts::new("ts-large");
    let fallback = l.tmp.path("fallback");
    let sub = l.tmp.path("super/m");
    l.tmp.write(
        "xdg/squeal/config.json",
        &format!(
            r#"{{"capacity":{{"projects":{{"{}":{{"slots":2}}}}}}}}"#,
            sub.display()
        ),
    );
    let env = || Env::new(&fallback).set("XDG_CONFIG_HOME", l.tmp.path("xdg").to_str().unwrap());
    for v in crate::git_config::variants(&l) {
        std::fs::write(l.submodule().common.join("config"), &v.text).unwrap();
        let mut cases: Vec<Case> = [l.submodule_linked(), l.submodule()]
            .into_iter()
            .map(|tree| Case {
                tree,
                env: env(),
                cpus: 4,
                last: None,
            })
            .collect();
        compare(&mut cases, &fallback);
        let s = settings(&cases[0].tree, &cases[0].env, 4);
        assert_eq!(s.config.project.is_some(), v.names_checkout, "{}", v.name);
    }
}
