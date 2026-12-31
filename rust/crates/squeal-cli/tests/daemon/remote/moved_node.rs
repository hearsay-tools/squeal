//! 032-1274. The daemon reads which Node is here once, as it sets up a remote.
use super::*;

/// `bin/node` is this machine's Node; `other` makes it say another version.
fn point(repo: &Repo, other: bool) {
    let paths = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&paths).map(|dir| dir.join("node"));
    let node = nodes.find(|path| path.is_file()).unwrap();
    let says = repo.runtime.join("other.cjs");
    let text = "Object.defineProperty(process,'version',{value:'v22.99.0'});";
    fs::write(&says, text).unwrap();
    let load = match other {
        true => format!("--require '{}'", says.display()),
        false => String::new(),
    };
    let next = repo.runtime.join("bin/next");
    let text = format!("#!/bin/sh\nexec '{}' {load} \"$@\"\n", node.display());
    fs::write(&next, text).unwrap();
    fs::set_permissions(&next, fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(next, repo.runtime.join("bin/node")).unwrap();
}

#[test]
fn a_node_that_moved_beside_a_remote_is_told_with_what_helps() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"complexity":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#).unwrap();
    commit(&repo, "squeal.config.json");
    fs::create_dir(repo.runtime.join("bin")).unwrap();
    point(&repo, false);
    let path = configure(&repo.root, &repo.runtime, "local");
    let first = repo.runtime.join("bin/node");
    let path = squeal_worktree::path_first(&first, Some(&path)).unwrap();
    let run = |args: &[&str]| repo.cli().env("PATH", &path).args(args).output().unwrap();
    let named = || {
        let out = run(&["status", "--wait", "20000", "x.test.mjs"]);
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let hook = |id: &str, name: &str, event: &str| {
        let env = [("PATH", path.to_str().unwrap())];
        let out = repo.hook_output("claude-code", id, name, event, &env);
        String::from_utf8(out.stdout).unwrap()
    };
    let session = |id: &str| hook(id, "session-start", "SessionStart");
    session("one");
    let (code, text) = named();
    assert_eq!(code, Some(0), "{text}");
    point(&repo, true);
    let (code, text) = named();
    assert_eq!(code, Some(3), "{text}");
    for text in [text, session("two")] {
        assert!(text.contains("Node here is now v22.99.0"), "{text}");
        let helps = "run `squeal stop`, then `squeal start`";
        assert!(text.contains(helps), "{text}");
    }
    // The session that runs since before hears it once, the later one not again
    // (032-1276).
    let tool = |id: &str| hook(id, "post-tool-batch", "PostToolBatch");
    let said = tool("one");
    assert!(said.contains("Node here is now v22.99.0"), "{said}");
    for said in [tool("one"), tool("two"), tool("one")] {
        assert!(!said.contains("Node here is now"), "{said}");
    }
    assert!(run(&["stop"]).status.success());
    assert!(run(&["start"]).status.success());
    let (code, text) = named();
    assert_eq!(code, Some(0), "{text}");
}
