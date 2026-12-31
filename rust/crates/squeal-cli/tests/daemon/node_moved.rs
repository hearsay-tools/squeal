//! 032-1274. A status without a name and `why` read what is stored and ask no
//! daemon. What the Node from before said is withdrawn there at once, not when
//! the listing on the other Node is through.
use super::*;
use std::{os::unix::fs::PermissionsExt, path::Path, time::Duration};

#[test]
fn stored_results_do_not_outlive_the_node_that_made_them() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#).unwrap();
    let bin = repo.runtime.join("bin");
    fs::create_dir(&bin).unwrap();
    let hold = repo.runtime.join("hold");
    let paths = std::env::var_os("PATH").unwrap();
    let real = std::env::split_paths(&paths).map(|dir| dir.join("node"));
    let real = real.into_iter().find(|path| path.is_file()).unwrap();
    // Another file each time. It starts nothing while `hold` is there.
    let point = |turn: u32| {
        let wait = format!("while [ -e '{}' ]; do /bin/sleep .02; done", hold.display());
        let text = format!(
            "#!/bin/sh\n# {turn}\n{wait}\nexec '{}' \"$@\"\n",
            real.display()
        );
        fs::write(bin.join("next"), text).unwrap();
        fs::set_permissions(bin.join("next"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::rename(bin.join("next"), bin.join("node")).unwrap();
    };
    point(1);
    let path = squeal_worktree::path_first(Path::new(&bin.join("node")), Some(&paths)).unwrap();
    let run = |args: &[&str]| {
        let out = repo.cli().env("PATH", &path).args(args).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let current = || {
        let status = squeal_json::parse(&run(&["status", "--json"])).unwrap();
        status["testFileCounts"]["current"].as_i64()
    };
    run(&["start"]);
    run(&["status", "--wait", "20000", "x.test.mjs"]);
    assert_eq!(current(), Some(1));
    assert!(run(&["why", "x.test.mjs > pass"]).contains("PASS, current"));
    fs::write(&hold, "").unwrap();
    point(2);
    let end = Instant::now() + Duration::from_secs(6);
    while current() != Some(0) {
        assert!(Instant::now() < end, "{}", run(&["status"]));
        std::thread::sleep(Duration::from_millis(50));
    }
    let why = run(&["why", "x.test.mjs > pass"]);
    assert!(!why.contains("PASS, current"), "{why}");
    fs::remove_file(&hold).unwrap();
    run(&["status", "--wait", "20000", "x.test.mjs"]);
    assert_eq!(current(), Some(1));
}
