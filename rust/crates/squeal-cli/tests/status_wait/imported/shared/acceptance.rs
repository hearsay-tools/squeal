//! The publisher refuses some broken bundles, so install the exact blob under
//! a local results ref as a repository writer could do.
use super::*;
use squeal_ci::{
    codec::{gzip, read_bundle},
    endpoints::committed_inputs,
    transfer::at_keys_ci,
};
use squeal_json::to_string;

fn fixture(change: impl FnOnce(&Repo, &Value, String) -> String) -> (Repo, Repo) {
    fixture_of("", change)
}
pub(super) fn fixture_of(
    look: &str,
    change: impl FnOnce(&Repo, &Value, String) -> String,
) -> (Repo, Repo) {
    let (from, remote, file) = ready(look);
    let bundle = read_bundle(&fs::read(file).unwrap()).unwrap();
    let text = change(&from, &bundle, to_string(&bundle));
    let commit = bundle["header"]["commit"].as_str().unwrap();
    let name = "squeal-results.json.gz";
    fs::write(from.root.join(name), gzip(text.as_bytes())).unwrap();
    from.git(&["add", "-f", name]);
    from.git(&["commit", "-qm", "fixture"]);
    from.git(&[
        "push",
        "-q",
        "origin",
        &format!("HEAD:refs/squeal/{commit}"),
    ]);
    let receiving = clone(&remote);
    (from, receiving)
}
/// Made in another environment, which has another hash. Its keys must be proven.
pub(super) fn elsewhere(from: &Repo, b: &Value, s: String) -> String {
    let env = b["environments"][0]["hash"].as_str().unwrap();
    let commit = b["header"]["commit"].as_str().unwrap();
    let file = &b["testFiles"][0];
    let blobs = committed_inputs(&from.root, commit).unwrap();
    let other = at_keys_ci(&from.root, &blobs, file, env, "other").unwrap();
    s.replace(file["key"].as_str().unwrap(), &other)
        .replace(env, "other")
}
#[test]
fn dirty_header_is_fine_but_changed_inputs_are_not() {
    let (from, r) = fixture(|_, _, s| s.replace(r#""dirty":false"#, r#""dirty":true"#));
    let mut child = r.start();
    current(&r);
    assert_eq!(
        r.count("SELECT count(*) FROM imports WHERE json_extract(header,'$.dirty')"),
        1
    );
    r.stop();
    assert!(child.wait().unwrap().success());
    let changed = clone(&from.home.join("remote.git"));
    fs::write(changed.root.join("x.test.mjs"), format!("{TEST}\n// local")).unwrap();
    changed.git(&["commit", "-qam", "local"]);
    misses(&changed);
}
fn misses(r: &Repo) {
    let mut child = r.start();
    r.has_none("incompatible");
    until(|| r.count("SELECT count(*) FROM imports") == 1);
    r.status(&["x.test.mjs"], 3);
    r.stop();
    assert!(child.wait().unwrap().success());
}
#[test]
fn environment_mismatch_cannot_rekey_a_proven_pass() {
    for field in ["nodeVersion", "platform"] {
        let (_from, r) = fixture(|from, b, s| {
            elsewhere(from, b, s)
                .replace(&format!("\"{field}\":\""), &format!("\"{field}\":\"other-"))
        });
        misses(&r);
        assert_eq!(
            r.count("SELECT count(*) FROM import_rekeys WHERE refused='environment'"),
            1,
            "{field}"
        );
    }
}
#[test]
fn a_foreign_format_explains_itself_in_status() {
    let (_from, r) = fixture(|_, _, s| s.replace(r#""keyFormat":21"#, r#""keyFormat":20"#));
    let mut child = r.start();
    until(|| r.status(&[], 0)["shared"]["squeal"]["ci"]["keyFormat"] == 20);
    r.has_none("foreign");
    assert_eq!(r.count("SELECT count(*) FROM imports"), 0);
    r.stop();
    assert!(child.wait().unwrap().success());
}
#[test]
fn a_failure_a_carry_or_the_wrong_commit_never_reach_the_store() {
    for (old, new) in [
        (r#""outcome":"pass""#, r#""outcome":"fail""#),
        (r#""header":{"#, r#""header":{"carry":true,"#),
        (r#""commit":""#, r#""commit":"other-"#),
    ] {
        let (_from, r) = fixture(|_, _, s| s.replace(old, new));
        let mut child = r.start();
        // The main file can exist before its schema is committed.
        r.has_none("refused");
        until(|| {
            r.count("SELECT count(*) FROM meta WHERE key LIKE 'notes.%' AND value LIKE '%refused refs/squeal/%'")>0
        });
        assert_eq!(r.count("SELECT count(*) FROM results"), 0);
        assert_eq!(r.count("SELECT count(*) FROM imports"), 0);
        r.stop();
        assert!(child.wait().unwrap().success());
    }
}
