use super::*;
use squeal_remote::tree_wire::InstallAnswer;
use std::thread;

fn install(h: &mut TreeHost) -> InstallAnswer {
    h.install(&tools(h.root()), &mut |_| {}, None).unwrap()
}

#[test]
fn one_install_per_lock_and_the_failing_command_keeps_its_output() {
    let d = tempdir().unwrap();
    let state = d.path().join("trees/mine");
    let r = state.join("root");
    let mut first = host(&r);
    assert!(!install(&mut first).ran);
    script(
        &state.join("bin/npm"),
        "test -s ../install.lock; echo start >> ../calls; mkdir -p node_modules; echo end >> ../calls",
    );
    attach(&mut first, "A", &[("package-lock.json", "one")]);
    let mut beside = host(&r);
    put(&state, "install.lock", "999999999 dead\n");
    let answers = thread::scope(|s| {
        let a = s.spawn(|| install(&mut first));
        let b = install(&mut beside);
        [a.join().unwrap(), b]
    });
    assert_eq!(answers.iter().filter(|a| a.ran).count(), 1);
    assert_eq!(
        fs::read_to_string(state.join("calls")).unwrap(),
        "start\nend\n"
    );
    assert!(!state.join("install.lock").exists());
    first
        .write(&pack_files(&[file("package-lock.json", "two")]))
        .unwrap();
    assert_eq!(install(&mut first).command.unwrap(), "npm ci");
    script(
        &state.join("bin/npm"),
        "echo 'ENOTFOUND registry' >&2; exit 3",
    );
    first
        .write(&pack_files(&[file("package-lock.json", "three")]))
        .unwrap();
    let mut out = String::new();
    let err = first
        .install(&tools(&r), &mut |text| out.push_str(text), None)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("npm ci failed on the remote (exit code 3): ENOTFOUND")
    );
    assert_eq!(out, "ENOTFOUND registry\n");
    assert!(!state.join("install.lock").exists());
}

#[test]
fn repair_provisions_pinned_manager_and_exports_path_on_warm_attach() {
    let d = tempdir().unwrap();
    let state = d.path().join("trees/mine");
    let r = state.join("root");
    let mut h = host(&r);
    let path = h.env_path().to_owned();
    let before = std::env::var_os("PATH");
    script(
        &state.join("bin/npm"),
        r#"echo "$*" >> "$HOME/manager-calls"
mkdir -p "$5/node_modules/.bin"
cp "$HOME/bin/template" "$5/node_modules/.bin/pnpm""#,
    );
    script(
        &state.join("bin/template"),
        "echo ran >> ../calls; mkdir -p node_modules",
    );
    attach(
        &mut h,
        "A",
        &[
            ("package.json", r#"{"packageManager":"pnpm@9.15.0"}"#),
            ("pnpm-lock.yaml", "lock"),
        ],
    );
    script(&r.join("node_modules/.bin/pnpm"), "exit 99");
    put(
        &state,
        "installed.json",
        &format!(
            "{{\"locks\":{{\"pnpm-lock.yaml\":\"{}\"}},\"modules\":true}}",
            tree_blob(b"lock")
        ),
    );
    let a = install(&mut h);
    assert!(a.ran && a.again);
    assert_eq!(a.command.unwrap(), "pnpm install --frozen-lockfile");
    assert!(!r.join("node_modules/.bin/pnpm").exists());
    let expected = format!(
        "{}:{}:{}",
        d.path()
            .join("trees/pm/pnpm-9.15.0/node_modules/.bin")
            .display(),
        path.display(),
        tools(&r).node_dir.display()
    );
    assert_eq!(h.env_path(), expected.as_str());
    let mut later = host(&r);
    assert!(!install(&mut later).ran);
    assert_eq!(later.env_path(), h.env_path());
    assert_eq!(fs::read_to_string(state.join("calls")).unwrap(), "ran\n");
    assert_eq!(
        fs::read_to_string(state.join("manager-calls"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    assert_eq!(std::env::var_os("PATH"), before);
}

#[test]
fn setup_lock_and_success_are_machine_wide_and_identity_is_explicit() {
    let d = tempdir().unwrap();
    let cache = d.path().join("squeal");
    let marks = cache.join("setup");
    let a = host(&cache.join("trees/one/root"));
    let b = host(&cache.join("trees/two/root"));
    for h in [&a, &b] {
        script(
            &h.root().join("setup"),
            "test -s ../../../setup/last-success.lock; echo setup >> ../../../ran",
        );
    }
    put(&marks, "last-success.lock", "999999999 dead\n");
    let run = |h: &TreeHost| h.setup("setup", &mut |_| {}, None).unwrap();
    let (a1, b1) = thread::scope(|s| {
        let other = s.spawn(|| run(&a));
        let now = run(&b);
        (other.join().unwrap(), now)
    });
    assert_eq!(a1.failed, None);
    assert_eq!(b1.failed, None);
    assert_ne!(a1.ran, b1.ran);
    assert_eq!(fs::read_to_string(cache.join("ran")).unwrap(), "setup\n");
    assert!(!marks.join("last-success.lock").exists());
    let identity = squeal_wire::Host {
        pid: 42,
        node_version: "v-test".into(),
        platform: "darwin".into(),
        arch: "arm64".into(),
    };
    let core = a
        .core_environment(&identity, &names(&["PATH", "NO_SUCH_NAME"]))
        .unwrap();
    assert_eq!(core.node_version, "v-test");
    assert_eq!(core.arch, "arm64");
    assert_eq!(core.env.len(), 1);
    assert_eq!(
        core.env.get("PATH").unwrap().as_str(),
        a.env_path().to_str()
    );
}
