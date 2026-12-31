use squeal_worktree::{PinnedNode, UnpinnedReason, WorktreeEnv};
#[path = "pins/children.rs"]
mod children;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

// A fork concurrent with writing a script can inherit its writable fd (ETXTBSY).
static SCRIPTS: Mutex<()> = Mutex::new(());
struct Scratch(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

impl Scratch {
    fn new() -> Self {
        let guard = SCRIPTS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("squeal-pins-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir.canonicalize().unwrap(), guard)
    }

    fn env(&self, session: Option<PathBuf>, overrides: &[(&str, PathBuf)]) -> WorktreeEnv {
        let mut vars: BTreeMap<OsString, OsString> =
            [("N_PREFIX".into(), self.0.join("n-prefix").into())].into();
        for (key, value) in overrides {
            vars.insert((*key).into(), value.into());
        }
        WorktreeEnv::new(
            self.0.clone(),
            self.0.join("temp"),
            self.0.clone(),
            "/usr/bin/git".into(),
            session,
            vars,
        )
        .unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn install(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let next = path.with_extension("next");
    fs::write(&next, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).unwrap();
    fs::rename(next, path).unwrap();
}

fn unpinned(reason: UnpinnedReason, wanted: Option<&str>) -> PinnedNode {
    PinnedNode::Unpinned {
        reason,
        wanted: wanted.map(str::to_owned),
    }
}
fn pinned(binary: &Path) -> PinnedNode {
    PinnedNode::Pinned {
        binary: binary.to_owned(),
        version: "99.1.2".into(),
    }
}
const NVM: &str = ".nvm/versions/node/v99.1.2/bin/node";
// Like Node: `--version`, or with `-p` the version and its own path.
const RIGHT: &str = "echo v99.1.2; [ \"$1\" = --version ] || echo \"$0\"";

#[test]
fn first_non_comment_value_policy_and_reasons() {
    use UnpinnedReason::*;
    let s = Scratch::new();
    let env = s.env(None, &[]);
    s.write(".node-version", "\u{feff} # comment\r\n\t");
    assert_eq!(env.pinned_node(), unpinned(NoPin, None));
    assert!(env.node_launch(&env.pinned_node()).unwrap().is_none());
    s.write("squeal.config.json", r#"{"node":"session"}"#);
    assert_eq!(env.pinned_node(), unpinned(Session, None));
    s.write(".nvmrc", "# comment\r\n \u{feff}v99.1.2 # CI\r\nother");
    assert_eq!(env.pinned_node(), unpinned(Session, Some("v99.1.2")));
    for policy in [r#"{"node":"project"}"#, r#"{"node":true}"#, "{bad"] {
        s.write("squeal.config.json", policy);
        assert_eq!(env.pinned_node(), unpinned(Missing, Some("v99.1.2")));
    }
    for value in [
        "lts/*",
        "26",
        "26.1",
        ">=26.1.0",
        "26.1.0-rc",
        "\u{85}26.1.0",
        "26..0",
        "v26.1.0.1",
    ] {
        s.write(".node-version", value);
        assert_eq!(env.pinned_node(), unpinned(Range, Some(value)));
    }
    for value in ["v20.11.0", "22.18.9"] {
        s.write(".node-version", value);
        assert_eq!(env.pinned_node(), unpinned(TooOld, Some(value)));
    }
    s.write(".node-version", "22.19.0");
    assert_eq!(env.pinned_node(), unpinned(Missing, Some("22.19.0")));
    assert_eq!(
        [NoPin, Range, TooOld, Missing, Session].map(|r| r.as_str()),
        ["none", "range", "too-old", "missing", "session"]
    );
}

#[test]
fn session_is_preferred_when_matching_and_is_the_unchanged_fallback() {
    let s = Scratch::new();
    let own = s.0.join("session/node");
    let manager = s.0.join(NVM);
    install(&own, RIGHT);
    install(&manager, RIGHT);
    let env = s.env(Some(own.clone()), &[("PATH", "/bin".into())]);
    s.write(".node-version", "99.1.2");
    assert_eq!(env.pinned_node(), pinned(&own));
    install(&own, "echo v26.1.0");
    let pin = env.pinned_node();
    assert_eq!(pin, pinned(&manager));
    let launch = env.node_launch(&pin).unwrap().unwrap();
    assert_eq!(launch.program, manager);
    assert_eq!(
        launch.env[OsStr::new("PATH")],
        format!("{}:/bin", manager.parent().unwrap().display()).as_str()
    );
    s.write("squeal.config.json", r#"{"node":"session"}"#);
    let fallback = env.node_launch(&env.pinned_node()).unwrap().unwrap();
    assert_eq!(fallback.program, own);
    assert_eq!(fallback.env[OsStr::new("PATH")], "/bin");
}

/// asdf, mise and volta put a program at this path which reads the project's
/// files at each start. The pin names the Node, not the program that picks one.
#[test]
fn a_session_node_that_starts_another_one_does_not_stand_for_the_pin() {
    let s = Scratch::new();
    let starter = s.0.join("shims/node");
    let real = s.0.join("unlisted/99.1.2/node");
    let other = s.0.join("unlisted/99.1.3/node");
    install(&real, &format!("echo x >> count; {RIGHT}"));
    install(
        &other,
        "echo v99.1.3; [ \"$1\" = --version ] || echo \"$0\"",
    );
    install(
        &starter,
        "exec \"$HOME/unlisted/$(cat .chosen)/node\" \"$@\"",
    );
    s.write(".node-version", "99.1.2");
    s.write(".chosen", "99.1.2");
    let env = s.env(Some(starter), &[("PATH", "/bin:/usr/bin".into())]);
    assert_eq!(env.pinned_node(), pinned(&real));
    let launch = env.node_launch(&env.pinned_node()).unwrap().unwrap();
    assert_eq!(launch.program, real);
    assert_eq!(
        launch.env[OsStr::new("PATH")],
        format!("{}:/bin:/usr/bin", real.parent().unwrap().display()).as_str()
    );
    s.write(".chosen", "99.1.3");
    assert_eq!(env.pinned_node(), pinned(&real));
    let asked = fs::read_to_string(s.0.join("count")).unwrap();
    assert_eq!(asked.lines().count(), 3, "asked once, then remembered");
    fs::remove_file(&real).unwrap();
    let missing = unpinned(UnpinnedReason::Missing, Some("99.1.2"));
    assert_eq!(env.pinned_node(), missing);
}

#[test]
fn default_managers_in_order_then_path() {
    let s = Scratch::new();
    s.write(".nvmrc", "v99.1.2");
    let env = s.env(None, &[("PATH", s.0.join("bin"))]);
    let shim = s.0.join("bin/node");
    install(&shim, "echo v99.1.2; echo \"$0\"");
    let candidates = [
        NVM,
        ".local/share/fnm/node-versions/v99.1.2/installation/bin/node",
        ".fnm/node-versions/v99.1.2/installation/bin/node",
        "Library/Application Support/fnm/node-versions/v99.1.2/installation/bin/node",
        ".volta/tools/image/node/99.1.2/bin/node",
        ".asdf/installs/nodejs/99.1.2/bin/node",
        ".local/share/mise/installs/node/99.1.2/bin/node",
        "n-prefix/n/versions/node/99.1.2/bin/node",
    ];
    for name in candidates {
        install(&s.0.join(name), RIGHT);
    }
    for name in candidates {
        let path = s.0.join(name);
        assert_eq!(env.pinned_node(), pinned(&path));
        fs::remove_file(path).unwrap();
    }
    assert_eq!(env.pinned_node(), pinned(&shim));
}

#[test]
fn manager_overrides() {
    let s = Scratch::new();
    s.write(".node-version", "99.1.2");
    for (name, suffix) in [
        ("NVM_DIR", "versions/node/v99.1.2"),
        ("FNM_DIR", "node-versions/v99.1.2/installation"),
        ("XDG_DATA_HOME", "fnm/node-versions/v99.1.2/installation"),
        ("VOLTA_HOME", "tools/image/node/99.1.2"),
        ("ASDF_DATA_DIR", "installs/nodejs/99.1.2"),
        ("MISE_DATA_DIR", "installs/node/99.1.2"),
        ("XDG_DATA_HOME", "mise/installs/node/99.1.2"),
        ("N_PREFIX", "n/versions/node/99.1.2"),
    ] {
        let prefix = s.0.join("custom");
        let path = prefix.join(suffix).join("bin/node");
        install(&path, RIGHT);
        assert_eq!(s.env(None, &[(name, prefix)]).pinned_node(), pinned(&path));
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn checks_executable_success_version_and_replacement_before_reusing_answers() {
    let s = Scratch::new();
    s.write(".node-version", "99.1.2");
    let path = s.0.join(NVM);
    let env = s.env(None, &[]);
    let missing = unpinned(UnpinnedReason::Missing, Some("99.1.2"));
    install(&path, RIGHT);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(env.pinned_node(), missing);
    install(&path, "echo v99.1.2; exit 1");
    assert_eq!(env.pinned_node(), missing);
    install(&path, "echo x >> count; echo v99.1.2");
    for _ in 0..3 {
        assert_eq!(env.pinned_node(), pinned(&path));
    }
    assert_eq!(fs::read_to_string(s.0.join("count")).unwrap(), "x\n");
    install(&path, "echo x >> count; echo v99.1.3");
    assert_eq!(env.pinned_node(), missing);
    assert_eq!(fs::read_to_string(s.0.join("count")).unwrap(), "x\nx\n");
}
