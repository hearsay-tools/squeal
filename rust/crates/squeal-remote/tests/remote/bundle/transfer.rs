use super::{env, script};
use squeal_remote::{
    bundle::*,
    provider::{RemotePlaces, SshTarget},
    ssh::RunOptions,
    tar::*,
};
use std::{fs, os::unix::fs::symlink, path::Path};

#[test]
fn exact_ustar_as_written_by_tar_ts() {
    let long = format!("{}/{}", "é".repeat(65), "b".repeat(100));
    let archive = tar_of(&[
        TarFile {
            path: "cli/squeal.mjs",
            bytes: &[120; 513],
        },
        TarFile {
            path: &long,
            bytes: b"deep\n",
        },
        TarFile {
            path: "empty",
            bytes: b"",
        },
    ])
    .unwrap();
    assert_eq!(
        squeal_keys::digest::sha256_hex(&[&archive]),
        "74fddc1404a1f0e7fcd8b8c943310abbd9ab7ac05db5948982005595835e5752"
    );
    assert!(
        tar_of(&[TarFile {
            path: &"é".repeat(51),
            bytes: b""
        }])
        .unwrap_err()
        .contains("too long")
    );
    assert_eq!(tar_of(&[]).unwrap(), vec![0; 1024]);
}

fn dist(root: &Path) -> Bundle {
    fs::create_dir_all(root.join("cli")).unwrap();
    fs::create_dir_all(root.join("nested/deep")).unwrap();
    fs::write(root.join("hook.mjs"), "hook").unwrap();
    fs::write(root.join("cli/squeal.mjs"), "console.log('squeal');").unwrap();
    fs::write(root.join("nested/deep/x"), [42; 700]).unwrap();
    symlink("x", root.join("nested/deep/link")).unwrap();
    read_bundle(&root.join("cli/squeal.mjs")).unwrap()
}

#[test]
fn copy_check_and_repair_with_actual_node_and_tar() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let env = env(root);
    let bundle = dist(&root.join("dist"));
    assert_eq!(bundle.files, ["cli/squeal.mjs", "nested/deep/x"]);
    assert_eq!(bundle.cli, "cli/squeal.mjs");
    assert!(read_bundle(Path::new("src/cli/index.ts")).is_none());
    let target = SshTarget {
        destination: "box".into(),
        ssh: Some(script(
            root,
            "ssh",
            r#"for cmd; do :; done
exec sh -c "$cmd""#,
        )),
        ..Default::default()
    };
    let mut places = RemotePlaces {
        node: "node".into(),
        cache: "remote 'cache'".into(),
        tree: None,
    };
    let run =
        |p: &RemotePlaces| ensure_bundle(&env, &target, p, "1", &bundle, RunOptions::new(30000));
    let first = run(&places).unwrap();
    assert!(first.copied);
    assert_eq!(first.check.bundle, "absent");
    assert!(
        first
            .check
            .git
            .unwrap()
            .unwrap()
            .to_string_lossy()
            .starts_with("git version")
    );
    let copy = root.join(bundle_dir(&places, "1"));
    assert_eq!(fs::read(copy.join("nested/deep/x")).unwrap(), [42; 700]);
    assert!(!run(&places).unwrap().copied);
    fs::write(copy.join(&bundle.cli), "broken").unwrap();
    let fixed = run(&places).unwrap();
    assert_eq!(fixed.check.bundle, "differs");
    assert!(fixed.copied);
    assert_eq!(
        fs::read_to_string(copy.join(&bundle.cli)).unwrap(),
        "console.log('squeal');"
    );
    fs::write(copy.join(&bundle.cli), "old").unwrap();
    fs::write(bundle.root.join(&bundle.cli), "changed after checksum").unwrap();
    assert!(
        run(&places)
            .unwrap_err()
            .contains("could not copy Squeal to box")
    );
    assert_eq!(fs::read_to_string(copy.join(&bundle.cli)).unwrap(), "old");
    places.node = "/no/such/node".into();
    let why = run(&places).unwrap_err();
    assert!(
        why.contains("could not check Squeal on box") && why.contains("no/such/node"),
        "{why}"
    );
}
