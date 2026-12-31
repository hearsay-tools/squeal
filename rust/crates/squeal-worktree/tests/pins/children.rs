use super::*;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::time::{Duration, Instant};

#[test]
fn two_live_roots_share_neither_a_probe_answer_nor_the_child_environment() {
    let scratch = Scratch::new();
    let common = scratch.0.join("shared/node");
    install(
        &common,
        r#"
        [ "$1" = --version ] || [ "$1" = -p ] || exit 1
        [ "$(pwd)" = "$HOME/work" ] || exit 2
        [ "$TMPDIR" = "$HOME/tmp" ] && [ "$TEMP" = "$TMP" ] && [ "$TMP" = "$TMPDIR" ] || exit 3
        [ "$PATH" = "$HOME/tools" ] && [ -z "${CARGO_MANIFEST_DIR+x}" ] || exit 4
        printf '%s' "$RAW" > "$TMPDIR/raw"
        echo "v$ANSWER"
        [ "$1" = --version ] || echo "$0"
    "#,
    );
    let register = |name: &str, version: &str| {
        let home = scratch.0.join(name);
        let root = home.join("work");
        let temp = home.join("tmp");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&temp).unwrap();
        fs::write(root.join(".node-version"), version).unwrap();
        let vars = [
            ("PATH".into(), home.join("tools").into()),
            ("HOME".into(), home.into()),
            ("ANSWER".into(), version.into()),
            (
                "RAW".into(),
                OsString::from_vec(vec![0xff, name.as_bytes()[0]]),
            ),
            ("PWD".into(), "/wrong".into()),
            ("TMPDIR".into(), "/wrong".into()),
        ]
        .into();
        WorktreeEnv::new(
            root,
            temp,
            "/fallback".into(),
            "/git".into(),
            Some(common.clone()),
            vars,
        )
        .unwrap()
    };
    let a = register("one", "99.1.2");
    let b = register("two", "99.1.3");
    let other = PinnedNode::Pinned {
        binary: common.clone(),
        version: "99.1.3".into(),
    };
    std::thread::scope(|scope| {
        let first = scope.spawn(|| a.pinned_node());
        let second = scope.spawn(|| b.pinned_node());
        assert_eq!(first.join().unwrap(), pinned(&common));
        assert_eq!(second.join().unwrap(), other);
    });
    assert_eq!(a.pinned_node(), pinned(&common));
    assert_eq!(b.pinned_node(), other);
    assert_eq!(fs::read(a.temp().join("raw")).unwrap(), b"\xffo");
    assert_eq!(fs::read(b.temp().join("raw")).unwrap(), b"\xfft");
}

#[test]
fn path_probes_use_argv0_and_root_skip_aliases_and_return_the_executable_not_the_shim() {
    let s = Scratch::new();
    s.write(".node-version", "v99.1.2");
    let own = s.0.join("own/node");
    install(&own, "echo own >> count; echo v24.0.0");
    let wrong = s.0.join("wrong/node");
    install(&wrong, "echo wrong >> count; echo v99.1.2; echo relative");
    symlink(s.0.join("wrong"), s.0.join("alias")).unwrap();
    install(
        &s.0.join("bad/node"),
        "echo v99.1.2; echo \"$HOME/not-installed/node\"",
    );
    let shim = s.0.join("shim");
    install(
        &shim,
        r#"
        [ "$1" = -p ] && [ "$2" = 'process.version + "\n" + process.execPath' ] || exit 1
        [ "$0" = "$HOME/bin/node" ] || exit 2
        [ -f .node-version ] || exit 3
        echo "v99.1.2"
        echo "$PWD/real/node"
    "#,
    );
    fs::create_dir(s.0.join("bin")).unwrap();
    symlink(shim, s.0.join("bin/node")).unwrap();
    let target = s.0.join("real/node");
    install(&target, RIGHT);
    let dirs = ["own", "wrong", "alias", "bad", "bin"].map(|d| s.0.join(d));
    let path = std::env::join_paths(dirs).unwrap();
    let env = s.env(Some(own), &[("PATH", path.into())]);
    assert_eq!(env.pinned_node(), pinned(&target));
    assert_eq!(
        fs::read_to_string(s.0.join("count")).unwrap(),
        "own\nwrong\n"
    );
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        env.pinned_node(),
        unpinned(UnpinnedReason::Missing, Some("v99.1.2"))
    );
}

#[test]
fn one_deadline_covers_retained_stdout_closed_stdout_ignored_term_and_overflow() {
    let s = Scratch::new();
    s.write(".node-version", "99.1.2");
    let path = s.0.join(NVM);
    let env = s.env(None, &[]);
    let missing = unpinned(UnpinnedReason::Missing, Some("99.1.2"));
    for script in [
        "echo v99.1.2; /bin/sleep 15 & exit 0",
        "echo v99.1.2; exec 1>&-; trap '' TERM; exec /bin/sleep 15",
        "trap '' TERM; exec /bin/sleep 15",
        "echo v99.1.2; printf '%20000s' ''",
    ] {
        install(&path, script);
        let start = Instant::now();
        assert_eq!(
            env.pinned_node_until(start + Duration::from_millis(150)),
            missing
        );
        assert!(start.elapsed() < Duration::from_secs(3), "{script}");
    }
    install(&path, RIGHT);
    assert_eq!(env.pinned_node_until(Instant::now()), missing);
    assert_eq!(env.pinned_node(), pinned(&path));
}
