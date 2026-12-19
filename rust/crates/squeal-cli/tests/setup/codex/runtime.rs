//! The CLI uses its production transport with curl replaced on the isolated PATH.
use super::{PathBuf, Repo, fixed_plugin, fs, home, output, parse};
use squeal_json::Value;

const APPLY: &[&str] = &[
    "setup",
    "--yes",
    "--harness",
    "codex",
    "--block",
    "none",
    "--no-trust",
    "--no-warmup",
];
const CURL: &str = r#"#!/bin/sh
for arg do url=$arg; done
printf '%s\n' "$url" >> "$HOME/requests"
if test -f "$HOME/offline"; then printf 503; exit 0; fi
cat "$HOME/${url##*/}" || exit 7
printf 200
"#;

struct Fixture {
    repo: Repo,
    plugin: PathBuf,
    data: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let repo = Repo::new();
        let home = home(&repo);
        let plugin = home.join(".codex/plugins/cache/hearsay/squeal/1.0.4");
        fixed_plugin(&plugin);
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        for (name, script) in [
            ("curl", CURL),
            ("node", "#!/bin/sh\necho v22.19.0\n"),
            ("codex", "#!/bin/sh\nexit 1\n"),
        ] {
            assert!(
                repo.command("/bin/sh")
                    .args([
                        "-c",
                        r#"printf '%s' "$1" > "$2" && chmod 755 "$2""#,
                        "sh",
                        script
                    ])
                    .arg(bin.join(name))
                    .status()
                    .unwrap()
                    .success()
            );
        }
        let data = home.join(".codex/plugins/data/squeal-hearsay");
        Self { repo, plugin, data }
    }
    fn release(&self, version: &str, mode: &str) {
        assert!(
            self.repo
                .command("python3")
                .args(["-I", "-c", include_str!("release.py"), version, mode])
                .arg(&self.plugin)
                .status()
                .unwrap()
                .success()
        );
    }
    fn requests(&self) -> String {
        fs::read_to_string(home(&self.repo).join("requests")).unwrap_or_default()
    }
    fn run(&self, args: &[&str], code: i32) -> String {
        let mut cmd = self.repo.command(env!("CARGO_BIN_EXE_squeal"));
        cmd.env(
            "PATH",
            format!("{}:/usr/bin:/bin", home(&self.repo).join("bin").display()),
        )
        .env("SQUEAL_TEST_NOW_MS", "5000")
        .args(args);
        let (actual, out, err) = output(&mut cmd);
        assert_eq!(actual, code, "{args:?}\n{out}\n{err}");
        if code == 0 {
            assert_eq!(err, "");
        }
        out + &err
    }
    fn cli(&self, action: &str, extra: &[&str], code: i32) -> String {
        self.run(
            &[
                &[
                    "codex-runtime",
                    action,
                    "--plugin-root",
                    self.plugin.to_str().unwrap(),
                ][..],
                extra,
            ]
            .concat(),
            code,
        )
    }
    fn state(&self, name: &str) -> Value {
        parse(&fs::read_to_string(self.data.join("runtime").join(name)).unwrap()).unwrap()
    }
}

#[test]
fn setup_retains_complete_seed_without_requests_or_pins() {
    let f = Fixture::new();
    f.release("0.1.5", "seed");
    assert!(f.run(APPLY, 0).contains("Codex runtime 0.1.5 ready (seed)"));
    assert_eq!(f.state("current.json")["version"], "0.1.5");
    assert!(f.cli("ensure", &[], 0).contains("ready (current)"));
    assert!(!f.data.join("runtime/sessions").exists());
    assert_eq!(f.requests(), "");
}

#[test]
fn setup_records_failed_transport_then_repairs_and_reselects() {
    let f = Fixture::new();
    let offline = home(&f.repo).join("offline");
    fs::write(&offline, "").unwrap();
    assert!(
        f.run(APPLY, 1)
            .contains("(http, transient); Codex runtime none stays selected")
    );
    assert!(!f.data.join("runtime/current.json").exists());
    let state = f.state("update.json");
    assert_eq!(state["outcome"], "failed");
    assert_eq!(state["failure"]["code"], "http");
    assert_eq!(state["nextCheckAt"], "1970-01-01T00:05:05.000Z");
    assert_eq!(f.cli("update", &["--background"], 0), "");
    assert_eq!(f.requests().lines().count(), 1);
    fs::remove_file(offline).unwrap();
    f.release("0.1.10", "ok");
    assert!(
        f.run(APPLY, 0)
            .contains("Codex runtime 0.1.10 ready (current)")
    );
    assert_eq!(f.state("current.json")["version"], "0.1.10");
    let s = parse(&f.cli("status", &["--json"], 0)).unwrap();
    assert_eq!(s["selected"], "0.1.10");
    assert_eq!(s["update"], f.state("update.json"));
    assert_eq!(s["update"]["outcome"], "updated");
    let latest = "https://api.github.com/repos/hearsay-tools/squeal/releases/latest";
    let asset = "https://github.com/hearsay-tools/squeal/releases/download/squeal--v0.1.10/squeal-codex-runtime.json";
    assert_eq!(
        f.requests(),
        format!("{latest}\n{latest}\n{asset}\n{asset}.gz\n")
    );
}

#[test]
fn explicit_update_uses_exact_tag_refuses_downgrade_and_preserves_pins() {
    let f = Fixture::new();
    let other = home(&f.repo).join("other");
    let data = other.to_str().unwrap();
    let pins = other.join("runtime/sessions");
    fs::create_dir_all(&pins).unwrap();
    fs::write(
        pins.join("old.json"),
        r#"{"schema":1,"sessionId":"id","version":"0.1.2"}"#,
    )
    .unwrap();
    f.release("0.1.10", "ok");
    assert!(
        f.cli("update", &["--data", data, "--tag=squeal--v0.1.10"], 0)
            .contains("0.1.10, was none")
    );
    f.release("0.1.9", "ok");
    assert!(
        f.cli("update", &["--data", data, "--tag", "squeal--v0.1.9"], 0)
            .contains("not newer")
    );
    let status = f.cli("status", &["--data", data], 0);
    assert!(status.contains("0.1.10: ready"));
    assert!(status.contains("sessions pinned to: 0.1.2; missing: 0.1.2"));
    assert_eq!(f.requests().lines().count(), 3);
    assert!(!f.data.exists());
}

#[test]
fn bad_release_never_displaces_the_selected_seed() {
    let f = Fixture::new();
    f.release("0.1.5", "seed");
    f.cli("ensure", &[], 0);
    for (mode, code) in [
        ("tag", "descriptor"),
        ("digest", "integrity"),
        ("file", "runtime"),
        ("path", "runtime"),
        ("mode", "runtime"),
        ("gzip", "artifact"),
    ] {
        f.release("0.1.6", mode);
        f.cli("update", &[], 1);
        assert_eq!(f.state("update.json")["failure"]["code"], code, "{mode}");
        assert_eq!(f.state("current.json")["version"], "0.1.5");
        assert!(!f.data.join("versions/0.1.6").exists());
    }
}

#[test]
fn usage_and_busy_background_updates_make_no_requests() {
    let f = Fixture::new();
    f.cli("status", &["--data=relative"], 2);
    f.cli("ensure", &["--json"], 2);
    f.cli("update", &["--tag=bad"], 2);
    f.cli("ensure", &[], 1);
    let ctl = f.data.join("runtime");
    fs::create_dir_all(&ctl).unwrap();
    let db = rusqlite::Connection::open(ctl.join("update.lock.sqlite")).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert_eq!(f.cli("update", &["--background"], 0), "");
    assert_eq!(f.requests(), "");
    assert!(!ctl.join("update.json").exists());
}

#[test]
fn selection_contention_preserves_current_and_retry_reuses_verified_tree() {
    let f = Fixture::new();
    f.release("0.1.5", "seed");
    f.cli("ensure", &[], 0);
    f.release("0.1.6", "ok");
    let db = rusqlite::Connection::open(f.data.join("runtime/current.json.sqlite")).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    f.cli("update", &[], 1);
    let state = f.state("update.json");
    assert_eq!(state["failure"]["code"], "selection-busy");
    assert_eq!(state["selected"], "0.1.5");
    assert_eq!(f.state("current.json")["version"], "0.1.5");
    drop(db);
    f.cli("update", &[], 0);
    assert_eq!(f.state("current.json")["version"], "0.1.6");
    assert_eq!(f.requests().matches(".json.gz").count(), 1);
}

#[test]
fn oversized_descriptor_fails_before_download_or_selection() {
    let f = Fixture::new();
    f.release("0.1.10", "ok");
    fs::write(
        home(&f.repo).join("squeal-codex-runtime.json"),
        vec![b' '; 65537],
    )
    .unwrap();
    f.cli("update", &[], 1);
    assert_eq!(f.state("update.json")["failure"]["code"], "too-large");
    assert_eq!(f.requests().lines().count(), 2);
    assert!(!f.data.join("runtime/current.json").exists());
}
