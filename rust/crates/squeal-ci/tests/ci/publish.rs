//! Never use the caller's checkout or network: even the default branch and
//! prunable refs belong to this temporary bare remote.
use super::select::kit::{Repo, bundle, git, header, set};
use squeal_ci::publish::run_cli;
use squeal_json::{Value, object};
use std::{fs, path::Path, process::Command};

fn publish(root: &Path, args: &[&str]) -> (i32, String, String) {
    run_cli(
        &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        root,
    )
}

#[test]
fn rejects_bad_options_before_opening_the_export() {
    let tmp = tempfile::tempdir().unwrap();
    for (args, why) in [
        (vec![], "names no export"),
        (vec!["a", "b"], "takes one export"),
        (
            vec!["--keep=01", "a"],
            "--keep takes a whole number of main commits, at least 1",
        ),
        (vec!["--bad"], "unknown option \"--bad\""),
    ] {
        assert_eq!(
            publish(tmp.path(), &args),
            (
                2,
                String::new(),
                format!(
                    "squeal ci publish: {why}\nusage: squeal ci publish <export> [--keep <n>]\n"
                )
            )
        );
    }
}

// The CI job can itself be a pull request. Exercise real event handling in a
// subprocess, never by changing env shared with other tests.
fn isolated(event: &str) -> bool {
    if std::env::var_os("SQUEAL_PUBLISH_TEST").is_some() {
        return true;
    }
    let thread = std::thread::current();
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", thread.name().unwrap()])
        .env("SQUEAL_PUBLISH_TEST", "1")
        .env("GITHUB_EVENT_NAME", event)
        .env("SQUEAL_TEST_NOW_MS", "1740000000000")
        .output()
        .unwrap();
    assert!(
        result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    false
}

fn setup() -> Repo {
    let r = Repo::new(&[("a", "base")]);
    r.git(&["init", "-q", "--bare", "-b", "main", "../remote.git"]);
    r.git(&["remote", "add", "origin", "../remote.git"]);
    r.git(&["push", "-q", "origin", "main"]);
    r
}
fn remote(r: &Repo, args: &[&str]) -> String {
    git(&r.root.join("../remote.git"), args)
}
fn dated(r: &Repo, id: &str, ms: i64) {
    let mut b = bundle(id, vec![]);
    let mut h = header(id);
    set(&mut h, "createdAt", ms);
    set(
        &mut h,
        "source",
        object! {"kind"=>"github","runId"=>"746","repository"=>"sample/repo"},
    );
    set(&mut b, "header", h);
    r.export(&b);
}
fn send(r: &Repo, keep: usize) -> String {
    let (code, out, err) = publish(&r.root, &["../export.gz", "--keep", &keep.to_string()]);
    assert_eq!(code, 0, "{err}");
    assert!(err.is_empty());
    out
}

#[test]
fn pull_requests_are_refused_even_before_worktree_and_file_checks() {
    if std::env::var_os("SQUEAL_PUBLISH_TEST").is_none() {
        isolated("pull_request");
        isolated("pull_request_target");
        return;
    }
    let event = std::env::var("GITHUB_EVENT_NAME").unwrap();
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(
        publish(tmp.path(), &["x"]),
        (
            1,
            String::new(),
            format!(
                "squeal ci publish: a {event} run never publishes (GITHUB_EVENT_NAME={event}): code a pull request brings must not write results refs; published nothing\n"
            )
        )
    );
}

#[test]
fn refuses_invalid_carry_and_unavailable_commit_without_pushing() {
    if !isolated("push") {
        return;
    }
    let r = setup();
    let refuse = |why: &str| {
        let (code, out, err) = publish(&r.root, &["../export.gz"]);
        assert_eq!(code, 1);
        assert!(out.is_empty());
        assert!(err.contains(why), "{err}");
    };
    fs::write(r.root.join("../export.gz"), b"text").unwrap();
    refuse("not a gzipped JSON file");
    r.export(&bundle(&"a".repeat(40), vec![]));
    refuse("this checkout does not hold commit");
    let mut b = bundle(&r.base, vec![]);
    let mut h = header(&r.base);
    set(&mut h, "carry", Value::Null);
    set(&mut b, "header", h);
    r.export(&b);
    refuse("the export is a carry export");
    assert!(remote(&r, &["for-each-ref", "refs/squeal"]).is_empty());
}

#[test]
fn deterministic_parentless_commit_replaces_the_ref_and_prunes_main() {
    if !isolated("push") {
        return;
    }
    let r = setup();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"shared":{"ref":"refs/results"}}"#,
    )
    .unwrap();
    let name = format!("refs/results/{}", r.base);
    dated(&r, &r.base, 1_730_000_000_999);
    let out = send(&r, 100);
    assert_eq!(
        out,
        format!("Published {name}; deleted 0 refs beyond the newest 100 main commits.\n")
    );
    let oid = remote(&r, &["rev-parse", &name]);
    assert_eq!(remote(&r, &["rev-list", "--parents", "-n", "1", &oid]), oid);
    assert_eq!(
        remote(&r, &["ls-tree", "--name-only", &oid]),
        "squeal-results.json.gz"
    );
    assert_eq!(
        remote(&r, &["log", "-1", "--format=%an %ae %ct%n%B", &oid]),
        format!(
            "Squeal squeal@invalid 1730000000\nSqueal results for {}\n\nCI run 746 on sample/repo at {}",
            r.base,
            &r.base[..8]
        )
    );
    assert!(r.git(&["for-each-ref", "refs/results"]).is_empty());
    if let Some(node) = std::env::var_os("SQUEAL_SELECT_ORACLE") {
        let cli = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        );
        let expected = Command::new(node)
            .current_dir(&r.root)
            .args([
                "--disable-warning=ExperimentalWarning",
                cli,
                "ci",
                "publish",
                "../export.gz",
            ])
            .output()
            .unwrap();
        assert!(
            expected.status.success(),
            "{}",
            String::from_utf8_lossy(&expected.stderr)
        );
        assert_eq!(expected.stdout, out.as_bytes());
        assert_eq!(remote(&r, &["rev-parse", &name]), oid);
    }
    dated(&r, &r.base, 1_730_000_001_000);
    send(&r, 100);
    assert_ne!(remote(&r, &["rev-parse", &name]), oid);
    let next = r.commit(&[("a", "new")]);
    dated(&r, &next, 1_730_000_002_000);
    assert_eq!(
        send(&r, 1),
        format!("Published refs/results/{next}; deleted 1 ref beyond the newest 1 main commits.\n")
    );
    assert_eq!(
        remote(&r, &["for-each-ref", "--format=%(refname)", "refs/results"]),
        format!("refs/results/{next}")
    );
}

#[test]
fn ages_only_off_line_refs_when_both_walks_and_filter_are_known() {
    if !isolated("push") {
        return;
    }
    let r = setup();
    let newer = r.commit(&[("a", "new")]);
    r.git(&["push", "-q", "origin", "main"]);
    dated(&r, &newer, 1_700_000_000_000);
    send(&r, 100);
    let newer_name = format!("refs/squeal/{newer}");
    let old_name = format!("refs/squeal/{}", "a".repeat(40));
    let young_name = format!("refs/squeal/{}", "b".repeat(40));
    remote(&r, &["update-ref", &old_name, &newer_name]);
    dated(&r, &r.base, 1_740_000_000_000 - 86_400_000);
    let no_filter = send(&r, 100);
    assert!(
        no_filter.contains("origin offers no blob-free fetch"),
        "{no_filter}"
    );
    remote(
        &r,
        &[
            "update-ref",
            &young_name,
            &format!("refs/squeal/{}", r.base),
        ],
    );
    remote(&r, &["config", "uploadpack.allowFilter", "true"]);
    let before = r.git(&["config", "--local", "--list"]);
    let report = send(&r, 100);
    assert!(report.contains("Deleted 1 orphan ref:"), "{report}");
    assert!(report.contains("Kept 1 ref it cannot place:"), "{report}");
    let refs = remote(&r, &["for-each-ref", "--format=%(refname)", "refs/squeal"]);
    assert!(!refs.contains(&old_name));
    assert!(refs.contains(&young_name));
    assert!(refs.contains(&newer_name));
    assert_eq!(before, r.git(&["config", "--local", "--list"]));
    remote(&r, &["symbolic-ref", "HEAD", "refs/heads/gone"]);
    assert!(send(&r, 100).contains("origin names no default branch"));
}
