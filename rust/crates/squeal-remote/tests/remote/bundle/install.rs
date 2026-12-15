use super::script;
use squeal_json::{JsString, Value, object, parse};
use squeal_remote::{package_manager::*, tree_install::*, tree_wire::InstallAnswer};
use squeal_worktree::WorktreeEnv;
use std::{
    ffi::OsStr,
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[test]
fn strict_versions_yarn_generations_and_safe_fallbacks() {
    for v in ["1.2.3", "11.0.0-rc.1", "1.2.3-rc-1", "0.0.0-0.alpha-1"] {
        let manifest = object! {"packageManager"=>format!("pnpm@{v}+sha512.abc")};
        let spec = manager_spec(Manager::Pnpm, &manifest, false);
        assert_eq!(spec.spec, format!("pnpm@{v}"));
        assert_eq!(spec.dir, format!("pnpm-{v}"));
    }
    for v in [
        "01.2.3",
        "1.02.3",
        "1.2.3-01",
        "^9",
        "9.0.0@evil",
        "9.0.0; echo NO",
        "../../x",
        "$(id)",
        "1.2.3-",
        "1.2.3-a..b",
        "1000000000.1.1",
    ] {
        let manifest = object! {"packageManager"=>format!("pnpm@{v}")};
        assert_eq!(
            manager_spec(Manager::Pnpm, &manifest, false).spec,
            "pnpm@latest"
        );
    }
    for (v, want) in [
        ("yarn@1.22.22", "yarn@1.22.22"),
        ("yarn@4.5.0+sha224.x", "@yarnpkg/cli-dist@4.5.0"),
        ("yarn@1.2.3-01", "@yarnpkg/cli-dist@latest"),
    ] {
        assert_eq!(
            manager_spec(Manager::Yarn, &object! {"packageManager"=>v}, true).spec,
            want
        );
    }
    assert_eq!(
        manager_spec(Manager::Yarn, &Value::Null, true).dir,
        "yarn-berry-latest"
    );
}

fn install(
    root: &Path,
    pm: &Path,
    blob: &str,
    keep: bool,
    path: &str,
) -> Result<InstallAnswer, JsString> {
    let env = WorktreeEnv::new(
        root.into(),
        root.into(),
        root.into(),
        root.join("git"),
        None,
        [("PATH".into(), path.into())].into(),
    )
    .unwrap();
    let tools = ManagerTools {
        node_dir: root.join("node"),
        npm: root.join("fake-npm"),
        first: vec![],
    };
    let mut exported = None;
    let answer = install_tree(InstallPlace {
        manager: ManagerPlace {
            env: &env,
            tools: &tools,
            managers: pm,
            output: &mut |_| {},
            cancelled: None,
        },
        record: &root.join("installed.json"),
        locks: &[("pnpm-lock.yaml", blob)].into_iter().collect(),
        keep_modules: keep,
        on_path: &mut |s| exported = Some(s.to_owned()),
    })?;
    assert!(on_path("pnpm", exported.as_deref(), root));
    Ok(answer)
}
fn project(root: &Path) {
    fs::create_dir_all(root).unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"packageManager":"pnpm@9.15.0+sha512.xyz"}"#,
    )
    .unwrap();
    fs::write(root.join("pnpm-lock.yaml"), "lock").unwrap();
    script(
        root,
        "fake-npm",
        r#"echo "$*" >> "$HOME/npm-calls"
mkdir -p "$5/node_modules/.bin"
cp "$HOME/template" "$5/node_modules/.bin/pnpm""#,
    );
    script(
        root,
        "template",
        r#"echo "$*" >> calls
mkdir -p node_modules/.pnpm
echo healthy > node_modules/.pnpm/lock.yaml"#,
    );
}
const BARE: &str = "/bin:/usr/bin";
#[test]
fn pinned_manager_once_and_repair_before_selecting_a_manager() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    project(r);
    let pm = r.join("pm");
    let run = |blob, keep| install(r, &pm, blob, keep, "node_modules/.bin:/bin:/usr/bin").unwrap();
    let first = run("a", false);
    assert_eq!(
        first.json(),
        object! {"ran"=>true,"command"=>"pnpm install --frozen-lockfile"}
    );
    assert_eq!(run("a", false), InstallAnswer::default());
    assert_eq!(run("b", false), first);
    let record = r.join("installed.json");
    let made = parse(&fs::read_to_string(&record).unwrap()).unwrap();
    fs::write(
        &record,
        r#"{"locks":{"pnpm-lock.yaml":"b"},"modules":true}"#,
    )
    .unwrap();
    fs::create_dir_all(r.join("node_modules/.bin")).unwrap();
    script(&r.join("node_modules/.bin"), "pnpm", "exit 99");
    assert!(run("b", false).again);
    assert_eq!(run("b", false), InstallAnswer::default());
    assert_eq!(made, parse(&fs::read_to_string(&record).unwrap()).unwrap());
    let kept = r.join("node_modules/keep");
    for keep in [true, false] {
        fs::write(r.join("node_modules/.pnpm/lock.yaml"), "changed").unwrap();
        fs::write(&kept, "kept").unwrap();
        assert!(run("b", keep).again);
        assert_eq!(kept.exists(), keep);
    }
    let args = fs::read_to_string(r.join("npm-calls")).unwrap();
    assert!(args.starts_with("install --no-audit --no-fund --prefix "));
    assert!(args.ends_with(".part pnpm@9.15.0\n"));
    assert_eq!(args.lines().count(), 1);
    assert_eq!(fs::read_dir(pm).unwrap().count(), 1);
}

#[test]
fn parallel_repair_of_broken_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    let pm = r.join("pm");
    let dir = pm.join("pnpm-9.15.0");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("broken"), "x").unwrap();
    std::thread::scope(|s| {
        for n in ["a", "b"] {
            let p = r.join(n);
            project(&p);
            let pm = &pm;
            s.spawn(move || assert!(install(&p, pm, "a", false, BARE).unwrap().ran));
        }
    });
    assert_eq!(fs::read_dir(pm).unwrap().count(), 1);
    assert!(!dir.join("broken").exists());
}

#[test]
fn local_paths_failures_and_manager_choice() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    project(r);
    let pm = r.join("pm");
    script(r, "fake-npm", "echo 'npm ERR! 404' >&2; exit 1");
    let e = install(r, &pm, "a", false, BARE).unwrap_err();
    assert_eq!(
        e,
        "npm install pnpm@9.15.0 failed on the remote (exit code 1): npm ERR! 404"
    );
    assert_eq!(fs::read_dir(&pm).unwrap().count(), 0);
    for (i, path) in [":/bin:/usr/bin", "/bin:/usr/bin:", "bins:/usr/bin:/bin"]
        .into_iter()
        .enumerate()
    {
        let dir = if i == 2 { r.join("bins") } else { r.into() };
        fs::create_dir_all(&dir).unwrap();
        script(&dir, "pnpm", "echo used >> local");
        assert!(install(r, &pm, &i.to_string(), false, path).unwrap().ran);
    }
    assert_eq!(
        fs::read_to_string(r.join("local")).unwrap().lines().count(),
        3
    );
    fs::write(r.join("yarn.lock"), "# yarn lockfile v1").unwrap();
    fs::write(r.join("package-lock.json"), "{}").unwrap();
    assert_eq!(install_command(r, &Value::Null).unwrap(), "npm ci");
    let yarn = object! {"packageManager"=>"yarn@1.2.3"};
    assert_eq!(
        install_command(r, &yarn).unwrap(),
        "yarn install --frozen-lockfile"
    );
    fs::write(r.join("yarn.lock"), "# modern").unwrap();
    assert_eq!(
        install_command(r, &yarn).unwrap(),
        "yarn install --immutable"
    );
    assert!(!on_path("pnpm", None, r));
    let abort = AtomicBool::new(false);
    let vars = super::env(r);
    let err = run_output(
        Path::new("/bin/sh"),
        &[OsStr::new("-c"), OsStr::new("echo started; sleep 10")],
        r,
        vars.vars(),
        "install",
        &mut |_| abort.store(true, Ordering::Release),
        Some(&abort),
    )
    .unwrap_err();
    assert_eq!(err, "install failed on the remote (aborted): started");
    let err = run_output(
        &r.join("missing"),
        &[],
        r,
        vars.vars(),
        "install",
        &mut |_| {},
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("missing") && err.contains("ENOENT"));
}
