use super::{live::harness, tree, write};
use squeal_hosts::pytest::{
    Project,
    environment::read_environment,
    run::{RunEnd, RunOptions, run_pytest},
};

#[test]
fn child_override_does_not_hide_project_refusal() {
    let (_dir, w) = tree();
    harness(w.root());
    let p = Project {
        env: [("PYTEST_ADDOPTS".into(), "--lf".into())].into(),
        ..Default::default()
    };
    let env = read_environment(&w, &p).unwrap();
    let opts = RunOptions {
        child_env: [("PYTEST_ADDOPTS".into(), String::new())].into(),
        ..Default::default()
    };
    let run = run_pytest(&env, &["test_main.py".into()], &opts).unwrap();
    assert!(run.batches.is_empty(), "{:?}", run.batches);
    assert_eq!(run.end, RunEnd::Crashed);
    assert!(run.failure.unwrap().contains("--lf (in PYTEST_ADDOPTS)"));
}

#[test]
fn inline_ini_options_refuse_before_launch() {
    let (_dir, w) = tree();
    harness(w.root());
    let p = Project::default();
    for ini in [
        r#"addopts = "--lf""#,
        r#"pythonpath = ['a,b'], 'addopts' = ["--last-failed"]"#,
    ] {
        write(
            w.root(),
            "pytest.toml",
            &format!("[pytest]\nini_options = {{ {ini} }}"),
        );
        let env = read_environment(&w, &p).unwrap();
        let run = run_pytest(&env, &["test_main.py".into()], &Default::default()).unwrap();
        assert!(run.batches.is_empty(), "{:?}", run.batches);
        assert_eq!(run.end, RunEnd::Crashed);
        assert!(run.failure.unwrap().contains("--lf (in addopts)"));
    }
    // A native sibling, even a non-string value, switches off ini mode.
    write(
        w.root(),
        "pytest.toml",
        "[pytest]\nini_options = { addopts = '--lf' }\nstrict = true",
    );
    let env = read_environment(&w, &p).unwrap();
    assert!(env.config.unwrap().args("addopts").is_empty());
}
