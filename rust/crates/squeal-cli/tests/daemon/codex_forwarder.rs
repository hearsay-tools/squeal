use super::{Repo, end, seed};
use squeal_daemon::{consumers, writer};
use squeal_json::{Value, object, to_string};
use squeal_store::{StoreKind, layout::worktree_id_for};
use std::{fs, time::Duration};

#[test]
fn codex_forwarder_exit_does_not_expire_the_session() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let dist = repo.runtime.join("plugins/cache/hearsay/squeal/1.0.4/dist");
    fs::create_dir_all(&dist).unwrap();
    let hook = |name: &str, event: &str| {
        // Already installed beta.4 forwarder, with only the executable relocated.
        let exe = to_string(&Value::from(env!("CARGO_BIN_EXE_squeal")));
        let script = dist.join(format!("{name}.mjs"));
        let code = format!(
            "import {{ spawnSync }} from 'node:child_process';\n\
             process.exitCode = spawnSync({exe}, ['hook','codex','{name}'], {{stdio:'inherit'}}).status ?? 1;\n"
        );
        fs::write(&script, code).unwrap();
        let input = repo.runtime.join("input.json");
        let payload = object! {
            "cwd" => ".",
            "session_id" => "session",
            "hook_event_name" => event,
            "source" => "startup"
        };
        fs::write(&input, to_string(&payload)).unwrap();
        let out = repo
            .command("node")
            .arg("--disable-warning=ExperimentalWarning")
            .arg(script)
            .env("SQUEAL_HOOK_DEBUG", "1")
            .stdin(fs::File::open(input).unwrap())
            .output()
            .unwrap();
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{event}: {out:?}"
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(hook("session-start", "SessionStart").contains("SQUEAL · registered"));
    let (layout, _) = repo.ready();
    let id = worktree_id_for(&repo.root).unwrap();
    let session = || {
        let mut rows = writer::snapshot_until(&layout, StoreKind::Main, end(), |tx| {
            consumers::candidates(tx, &id)
        })
        .unwrap();
        assert_eq!(rows.len(), 1);
        rows.pop().unwrap()
    };
    let start = session();
    assert_eq!(start.process.unwrap().pid, std::process::id());
    // Cross the daemon's three-second owner scan with no Node child alive.
    std::thread::sleep(Duration::from_millis(3350));
    assert!(session().pin == start.pin);
    assert!(!hook("post-tool-use", "PostToolUse").contains("SQUEAL · registered"));
    assert!(session().pin == start.pin);
}
