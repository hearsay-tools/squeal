use super::*;
use squeal_wire::Method;
#[test]
fn real_bundle_on_fake_ssh_runs_in_the_remote_tree_and_invalidates() {
    let r = Rig::new();
    r.write(".gitignore", ".env\n");
    r.write(".env", "ignored");
    r.write("a.test.mjs",&format!("import test from 'node:test';import assert from 'node:assert';test('tmp',()=>assert.equal(process.env.TMPDIR, {}))",Value::from(r.tree().join("tmp").to_str().unwrap())));
    let host = start_remote_host(r.options()).unwrap();
    assert_eq!(host.started.host.node_version, host.node);
    assert!(host.git_version.as_ref().unwrap().is_some());
    assert!(!r.tree().join("root/.env").exists());
    let files = host.call(Method::TestFiles, vec![]).unwrap();
    assert_eq!(
        files,
        array![object! {"project"=>"unit","path"=>"a.test.mjs"}]
    );
    let refused = host.run(
        files.clone(),
        object! {"runId"=>"stale","timeoutMs"=>15000,"expected"=>object!{"a.test.mjs"=>"stale"}},
        &r.env.temp().join("stale"),
    ).unwrap().wait().unwrap();
    assert_eq!(refused["refused"], array!["a.test.mjs"]);
    assert!(refused.get("results").is_none());
    let run = |id: &str| {
        let blobs = host.blobs(&["a.test.mjs".into()]).unwrap();
        let reply = host
            .run(
                files.clone(),
                object! {"runId"=>id,"timeoutMs"=>15000,"expected"=>blobs.clone()},
                &r.env.temp().join(id),
            )
            .unwrap()
            .wait()
            .unwrap();
        assert_eq!(
            reply["proof"]["a.test.mjs"].as_js_str(),
            blobs.get("a.test.mjs").unwrap().as_js_str()
        );
        reply
    };
    let report = run("one");
    assert_eq!(
        report["results"].as_array().unwrap()[0]["outcome"],
        Value::from("pass"),
        "{report}"
    );
    r.write(
        "a.test.mjs",
        "import test from 'node:test';test('oops',()=>{throw Error('ouch')});",
    );
    host.invalidate(&[
        object! {"path"=>"a.test.mjs","kind"=>"change"},
        object! {"path"=>".env","kind"=>"change"},
    ])
    .unwrap();
    assert!(!r.tree().join("root/.env").exists());
    let report = run("two");
    assert_eq!(
        report["results"].as_array().unwrap()[0]["outcome"],
        Value::from("fail"),
        "{report}"
    );
    assert!(report.get("logs").is_none());
    host.close().unwrap();
}

#[test]
fn options_map_coverage_and_never_send_local_dirs() {
    let input = object! {"coverage"=>object!{"provider"=>"local"},"process"=>object!{"tempDir"=>"/local/tmp","cacheDir"=>"/local/cache/k/","coverage"=>true}};
    assert_eq!(
        remote_adapter_options(&input, "/t", Coverage::Off).unwrap(),
        object! {"process"=>object!{"tempDir"=>"/t/tmp","cacheDir"=>"/t/cache/k"}}
    );
    let mapped = remote_adapter_options(&input, "/t", Coverage::Remote).unwrap();
    assert_eq!(
        mapped["coverage"],
        object! {"provider"=>"squeal:host-provider","tempDir"=>"/t/tmp/coverage"}
    );
    assert_eq!(mapped["process"]["coverage"], Value::Bool(true));
}

#[test]
fn setup_is_after_tree_before_lookup_and_is_content_marked() {
    use squeal_remote::commands_there::command_needs;
    use std::{ffi::OsString, os::unix::fs::PermissionsExt, sync::Mutex};
    let mut r = Rig::new();
    let mut env = r.env.vars().clone();
    let mut path = OsString::from(r.env.home());
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap());
    env.insert("PATH".into(), path);
    r.ssh.env = Some(env);
    let logs = Arc::new(Mutex::new(Vec::new()));
    let options = || {
        let mut o = r.options();
        o.launch.setup = Some("setup.sh".into());
        let l = logs.clone();
        o.launch.log = Arc::new(move |line| l.lock().unwrap().push(line.to_string()));
        o.commands = command_needs(
            &object! {"*"=>array!["made-by-setup"],"test/*"=>array!["missing-glob-only"]},
        )
        .unwrap();
        o
    };
    r.write("file", "here");
    let edit = |body: &str| {
        r.write(
            "setup.sh",
            &format!("#!/bin/sh\nset -e\ntest -f file\necho ran >> \"$HOME/runs\"\n{body}\n"),
        );
        fs::set_permissions(
            r.env.root().join("setup.sh"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    };
    let mut early = options();
    early.launch.setup = None;
    assert!(
        matches!(start_remote_host(early),Err(Error::RemoteRefusal(s)) if s.to_string().contains("made-by-setup"))
    );
    assert!(!r.tree().exists());
    edit("echo fail >&2; exit 7");
    assert!(
        matches!(start_remote_host(options()),Err(Error::RemoteRefusal(s)) if s.to_string().contains("exit code 7") && s.to_string().ends_with("fail"))
    );
    edit("echo ok");
    assert!(matches!(
        start_remote_host(options()),
        Err(Error::RemoteRefusal(_))
    ));
    edit("touch \"$HOME/made-by-setup\"; chmod 755 \"$HOME/made-by-setup\"");
    for _ in 0..2 {
        let host = start_remote_host(options()).unwrap();
        assert_eq!(host.commands.missing, [JsString::from("missing-glob-only")]);
        assert_eq!(host.core_environment(&[]).unwrap().node_version, host.node);
        assert_eq!(
            host.blobs(&["gone".into()]).unwrap().get("gone"),
            Some(&Value::Null)
        );
        host.close().unwrap();
    }
    assert_eq!(
        fs::read_to_string(r.env.home().join("runs")).unwrap(),
        "ran\nran\nran\n"
    );
    let logs = logs.lock().unwrap();
    assert!(logs.iter().any(|s| s.ends_with(" copied")));
    assert!(logs.iter().any(|s| s.ends_with(" present")));
    assert!(logs.iter().any(|s| s.contains("files, 1 sent")));
}

#[test]
fn new_owner_cleans_the_slot_but_not_its_sibling() {
    let mut a = Rig::new();
    let b = Rig::new();
    a.places.tree = Some(slot_tree_dir(".cache", "repo", 0));
    let sibling = a
        .env
        .home()
        .join(slot_tree_dir(".cache", "repo", 1))
        .join("root");
    fs::create_dir_all(&sibling).unwrap();
    let first = start_remote_host(a.options()).unwrap();
    let left = a.tree().join("root/left.test.mjs");
    fs::write(&left, "removed").unwrap();
    first.close().unwrap();
    start_remote_host(a.options()).unwrap().close().unwrap();
    assert!(left.exists());
    let mut options = a.options();
    options.launch.target.env = Some(a.env.vars().clone());
    options.launch.env = b.env.clone();
    let second = start_remote_host(options).unwrap();
    assert_eq!(second.call(Method::TestFiles, vec![]).unwrap(), array![]);
    assert!(sibling.exists() && !left.exists());
    let owner = fs::read_to_string(a.tree().join("owner.json")).unwrap();
    assert!(
        owner.contains(&squeal_store::layout::worktree_id_of_real_path(
            b.env.root().to_str().unwrap()
        ))
    );
    second.close().unwrap();
}
