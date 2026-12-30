use squeal_keys::files::ObjectFormat;
use squeal_lint::provider::{oxlint::*, *};
use std::{fs, path::Path};

fn file(path: &str, text: &str) -> LintFile {
    LintFile {
        path: path.into(),
        text: text.into(),
        blob: None,
    }
}
fn provider(path: &Path) -> OxlintProvider {
    OxlintProvider::new(OxlintOptions::new(
        path,
        "node",
        std::env::vars_os().collect(),
        std::env::temp_dir(),
    ))
}

#[test]
fn real_install_lints_named_files() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
    if !package.exists() {
        eprintln!("requires pnpm install");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(
        package.canonicalize().unwrap(),
        root.join("node_modules/oxlint"),
    )
    .unwrap();
    let store = std::sync::Arc::new(std::sync::Mutex::new(
        squeal_lint::store::LintStore::open_scratch(root).unwrap(),
    ));
    let mut ox = provider(root);
    ox.use_lint_store(store.clone());
    let files = [
        file("good.js", "export const a = 1;"),
        file("bad.js", "debugger;"),
        file("ignored.js", "debugger;"),
    ];
    for f in &files {
        fs::write(root.join(&f.path), &f.text).unwrap();
    }
    fs::write(
        root.join(".oxlintrc.json"),
        r#"{"rules":{"no-debugger":"error"},"ignorePatterns":["ignored.js"]}"#,
    )
    .unwrap();
    let declared = ox.open(ObjectFormat::Sha1).unwrap();
    assert_eq!(declared.config_files, [".oxlintrc.json"]);
    let input = ox
        .inputs(&files.iter().map(|f| f.path.clone()).collect::<Vec<_>>())
        .unwrap();
    assert_eq!(input.len(), 2);
    assert!(!input.contains_key("ignored.js"));
    let key = format!("oxlint.cache:{}", root.display());
    let raw = store.lock().unwrap().meta(&key).unwrap().unwrap();
    let cached = squeal_json::parse(&raw).unwrap();
    assert_eq!(cached["linted"]["ignored.js"].as_bool(), Some(false));
    assert!(cached["config"]["printed"].as_object().is_some(), "{raw}");
    let results = ox.lint(&files).unwrap().results;
    assert!(
        matches!(&results["good.js"],LintFileResult::Findings(f) if f.is_empty()),
        "{results:?}"
    );
    assert!(matches!(&results["bad.js"],LintFileResult::Findings(f) if f.len()==1));
    assert!(matches!(
        &results["ignored.js"],
        LintFileResult::Unknown { .. }
    ));
    fs::write(
        root.join(".oxlintrc.json"),
        r#"{"rules":{"no-debugger":"off"}}"#,
    )
    .unwrap();
    ox.refresh(LintRefresh::Instance).unwrap();
    let report = ox.lint(&files).unwrap();
    assert!(matches!(&report.results["bad.js"],LintFileResult::Findings(f) if f.is_empty()));

    // Run the repo's real CLI, changing the named file before the child exits.
    let bin = package
        .parent()
        .unwrap()
        .join(".bin/oxlint")
        .canonicalize()
        .unwrap();
    let wrapper = script(
        root,
        &format!(
            r#"if [ "$2" = --format ]; then
      shift
      '{}' "$@"
      status=$?
      echo 'changed' > good.js
      exit $status
    fi
    exec node "$@""#,
            bin.display()
        ),
    );
    let mut changing = OxlintProvider::new(OxlintOptions::new(
        root,
        wrapper,
        std::env::vars_os().collect(),
        std::env::temp_dir(),
    ));
    changing.use_lint_store(store);
    changing.open(ObjectFormat::Sha1).unwrap();
    assert!(
        matches!(&changing.lint(&files[..1]).unwrap().results["good.js"],LintFileResult::Unknown{unknown,..} if unknown=="it changed while oxlint ran")
    );
}
pub(super) fn script(root: &Path, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join("wrapper");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}
fn mock(root: &Path, body: &str) -> OxlintOptions {
    fs::create_dir_all(root.join("node_modules/oxlint")).unwrap();
    fs::write(
        root.join("node_modules/oxlint/package.json"),
        r#"{"version":"1.65.0"}"#,
    )
    .unwrap();
    fs::write(root.join("a.ts"), "a").unwrap();
    let mut opts = OxlintOptions::new(
        root,
        script(root, body),
        std::env::vars_os().collect(),
        root,
    );
    opts.env.remove(std::ffi::OsStr::new("VP_VERSION"));
    opts
}
#[test]
fn timeout_retries_inputs_once_marks_lint_and_never_switches_off() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut opts = mock(root, "echo x >> attempts; sleep 60");
    opts.guard = std::time::Duration::from_millis(100);
    let mut ox = OxlintProvider::new(opts);
    ox.open(ObjectFormat::Sha1).unwrap();
    assert!(
        ox.inputs(&["a.ts".into()])
            .unwrap_err()
            .contains("timed out")
    );
    assert_eq!(fs::read_to_string(root.join("attempts")).unwrap(), "x\nx\n");
    for _ in 0..3 {
        assert!(matches!(
            ox.lint(&[file("a.ts", "a")]).unwrap().results["a.ts"],
            LintFileResult::Unknown {
                timed_out: true,
                ..
            }
        ));
    }
    assert!(ox.refresh(LintRefresh::None).is_ok());
}
#[test]
fn third_failure_sticks_until_refresh_and_vite_plus_is_off() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut opts = mock(root, "exit 2");
    opts.env.insert(KEYED_ENV[0].into(), "abc".into());
    let mut ox = OxlintProvider::new(opts);
    ox.open(ObjectFormat::Sha256).unwrap();
    let files = [file("a.ts", "a")];
    for _ in 0..2 {
        assert!(matches!(
            ox.lint(&files).unwrap().results["a.ts"],
            LintFileResult::Unknown {
                timed_out: false,
                ..
            }
        ));
    }
    let off = ox.lint(&files).unwrap_err();
    assert!(off.off.contains("failed 3 times"));
    assert_eq!(ox.refresh(LintRefresh::None).unwrap_err(), off);
    assert_eq!(
        ox.refresh(LintRefresh::Thread).unwrap().environment.env[KEYED_ENV[0]],
        "abc"
    );
    let mut opts = mock(root, "exit 0");
    opts.env.insert("VP_VERSION".into(), "".into());
    assert_eq!(
        OxlintProvider::new(opts)
            .open(ObjectFormat::Sha1)
            .unwrap_err()
            .off,
        VITE_PLUS_OFF
    );
}
#[test]
fn above_root_is_unknown_and_nested_configs_are_keyed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("nested");
    let opts = mock(&root, "echo a.ts");
    fs::write(tmp.path().join(".oxlintrc.json"), "{}").unwrap();
    let mut ox = OxlintProvider::new(opts);
    ox.open(ObjectFormat::Sha1).unwrap();
    assert!(
        matches!(&ox.lint(&[file("a.ts","a")]).unwrap().results["a.ts"],LintFileResult::Unknown{unknown,..} if unknown.ends_with("../.oxlintrc.json"))
    );
    assert!(ox.inputs(&["a.ts".into()]).is_err());
    fs::remove_file(tmp.path().join(".oxlintrc.json")).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/.oxlintrc.jsonc"),
        r#"{"extends":["../base.json", /* x */], "url":"//,}",}"#,
    )
    .unwrap();
    fs::write(
        root.join("base.json"),
        r#"{"overrides":[{"rules":{"import/foo":1}}]}"#,
    )
    .unwrap();
    let snap = ox.refresh(LintRefresh::Instance).unwrap();
    assert_eq!(snap.environment.closure, ["base.json"]);
    let inputs = ox.inputs(&["a.ts".into()]).unwrap();
    assert!(inputs["a.ts"].whole_program);
    assert_eq!(inputs["a.ts"].config, r#"{"chain":[["",null]]}"#);
}
#[test]
fn parses_json_sorts_spans_and_converts_bytes_to_utf16() {
    let report = output::parse_run(
        r#"{"number_of_files":2,"diagnostics":[
        {"message":"\ud83e","filename":"a","code":"x\udfff","labels":[{"span":{"line":1,"column":7}}]},
        {"message":"a","filename":"a","severity":"error"},
        {"message":"Error running JS plugin.\nstack\nTypeError: no","filename":"b"},
        {"message":"unused","filename":""}]}"#,
    )
    .unwrap();
    let out = output::file_results(
        report["diagnostics"].as_array().unwrap(),
        &[file("a", "🐈éx"), file("b", "")],
    );
    let LintFileResult::Findings(f) = &out["a"] else {
        panic!()
    };
    assert_eq!((f[0].column, f[1].column), (0, 4));
    let json = squeal_json::Value::from(&f[1]);
    assert_eq!(json["message"], report["diagnostics"][0]["message"]);
    assert_eq!(json["rule"], report["diagnostics"][0]["code"]);
    assert!(
        matches!(&out["b"],LintFileResult::Unknown{unknown,..} if unknown=="a JS plugin failed: TypeError: no")
    );
    assert_eq!(
        output::parse_run("\n error.\n stack").unwrap_err(),
        "error."
    );
}

mod oracle;

#[test]
fn inventory_ignores_hook_repo_variables_and_debug_answers_only_for_named_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut opts = mock(root, "echo a.ts; echo other.js");
    assert!(
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap()
            .success()
    );
    opts.env.insert("GIT_DIR".into(), "nonexistent.git".into());
    fs::create_dir(root.join("ignored")).unwrap();
    fs::write(root.join(".gitignore"), "ignored/\n").unwrap();
    fs::write(root.join("ignored/.oxlintrc.json"), "{}").unwrap();
    let mut ox = OxlintProvider::new(opts);
    assert!(ox.open(ObjectFormat::Sha1).unwrap().config_files.is_empty());
    let inputs = ox.inputs(&["a.ts".into()]).unwrap();
    assert_eq!(inputs.into_keys().collect::<Vec<_>>(), ["a.ts"]);
}

#[test]
fn borrowed_oxlint_results_and_cache_replay_as_owned_batches() {
    let Some(dir) = super::eslint::fixture("oxlint") else {
        return;
    };
    let root = dir.path();
    let config = ".oxlintrc.json";
    fs::write(root.join(config), r#"{"rules":{"no-debugger":"error"}}"#).unwrap();
    super::pass::borrowed::parity(root, config, squeal_lint::core::LintTool::Oxlint, || {
        provider(root)
    });
}

mod asked;
mod borrowed;
mod source;
