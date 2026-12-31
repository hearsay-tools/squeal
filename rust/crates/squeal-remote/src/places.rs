//! Which files of a project a machine runs, and what git, setup and install left
//! there. The key of a test that reads the settings of the repository has them from
//! the place where it runs (032-1263).
use crate::{settings::RemoteTier, tree_install::LOCKFILES};
use squeal_json::{JsString, Value, object, parse, to_string};
use squeal_keys::digest::{sha256_hex, sha256_text};
use squeal_policy::LoadedPolicy;
pub use squeal_wire::runner::Places;
use std::path::Path;

/// While these are the same, the machine is as its last session left it, and its
/// files are where they were.
fn made(root: &Path, policy: &LoadedPolicy) -> String {
    let said = |name| policy.policy.get(name).expect("settled policy");
    let (remote, requires) = (said("remote"), said("requires"));
    let setup = remote["setup"].as_str();
    let hash = |name: &str| match std::fs::read(root.join(name)) {
        Ok(bytes) => sha256_hex(&[&bytes]),
        Err(_) => "none".into(),
    };
    let files = setup.into_iter().chain(LOCKFILES);
    let mut text: Vec<_> = files.map(|f| format!("{f}\0{}", hash(f))).collect();
    text.extend([remote, requires].map(to_string));
    sha256_text(&text.join("\0"))
}

/// What the policy and the lane say needs no machine, so it is never an old answer.
pub(crate) fn placed(mut places: Places, lanes: &[RemoteTier], policy: &LoadedPolicy) -> Places {
    places.here = globs(policy, "alwaysLocal");
    if !RemoteTier::ALL.iter().all(|tier| lanes.contains(tier)) {
        places.either = vec!["**".into()];
    }
    places
}
pub(crate) fn globs(policy: &LoadedPolicy, name: &str) -> Vec<JsString> {
    let remote = policy.policy.get("remote").expect("settled remote policy");
    let globs = remote[name].as_array().into_iter().flatten();
    globs.filter_map(Value::as_js_str).cloned().collect()
}

/// The text that `known` takes.
pub(crate) fn text(places: &Places, root: &Path, policy: &LoadedPolicy) -> String {
    to_string(&object! {"made" => made(root, policy), "places" => places.json()})
}
/// While the machine sleeps or is lost. Without what a session left, or with another
/// setup, its settings are not known.
pub fn known(
    kept: Option<&str>,
    root: &Path,
    lanes: &[RemoteTier],
    policy: &LoadedPolicy,
) -> Places {
    let made = made(root, policy);
    let row = kept.and_then(|text| parse(text).ok());
    let row = row.filter(|row| row["made"].as_str() == Some(made.as_str()));
    let places = row.map_or_else(Places::default, |row| Places::read(&row["places"]));
    placed(places, lanes, policy)
}

#[test]
fn what_a_session_left_holds_while_nothing_makes_it_anew() {
    let root = std::env::temp_dir().join(format!("squeal-places-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
    let policy = |remote: &str| {
        write("squeal.config.json", &format!(r#"{{"remote":{remote}}}"#));
        squeal_policy::load_policy(&root)
    };
    let setup = r#"{"setup":"init.sh"}"#;
    write("init.sh", "one");
    write("pnpm-lock.yaml", "one");
    let left = Places {
        settings: Some("hash".into()),
        files: vec!["a.test.ts".into()],
        ..Places::default()
    };
    let kept = text(&left, &root, &policy(setup));
    let says = |remote: &str| known(Some(&kept), &root, RemoteTier::ALL, &policy(remote));
    assert_eq!(says(setup), left);
    for name in ["init.sh", "pnpm-lock.yaml"] {
        write(name, "two");
        assert_eq!(says(setup), Places::default(), "{name}");
        write(name, "one");
    }
    let here = Places {
        here: vec!["*.ts".into()],
        ..Places::default()
    };
    let moved = r#"{"setup":"init.sh","alwaysLocal":["*.ts"]}"#;
    assert_eq!(says(moved), here);
    assert_eq!(says(setup), left);
    // Not all runs are there.
    let some = known(Some(&kept), &root, &[RemoteTier::Edit], &policy(setup));
    assert_eq!(some.either, ["**".into()]);
    assert_eq!(
        known(None, &root, RemoteTier::ALL, &policy(setup)),
        Places::default()
    );
    std::fs::remove_dir_all(root).unwrap();
}
