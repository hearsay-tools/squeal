use super::*;
use squeal_json::{Value, object, to_string};
use std::{io::Write, os::unix::net::UnixListener, process::Stdio};

#[test]
fn holds_are_transactional_and_busy_never_launches() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    let key = format!("command-hold:{}", r.id);
    let entry = |cmd: &str| object! {"command"=>cmd,"token"=>cmd,"since"=>1,"until"=>9_000_000_000_000_i64,"child"=>Value::Null,"wrapper"=>Value::Null,"placement"=>cmd,"remoteMachineId"=>"sandbox"};
    let holds = object! {"v"=>1,"entries"=>vec![entry("local"),entry("remote")]};
    let db = r.db();
    db.execute("INSERT INTO meta VALUES (?,?)", (&key, to_string(&holds)))
        .unwrap();
    let read = || {
        db.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
    };
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let began = Instant::now();
    let out = r.run(&["start"], 1);
    assert!(began.elapsed() < Duration::from_secs(45));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("could not end the command holds") && err.contains("nothing started"),
        "{err}"
    );
    assert!(out.stdout.is_empty());
    assert!(!r.layout().unwrap().socket().unwrap().exists());
    assert_eq!(read(), to_string(&holds));
    db.execute_batch("ROLLBACK").unwrap();
    let text = String::from_utf8(r.run(&["start"], 0).stdout).unwrap();
    assert!(text.starts_with("Ended the hold for `local`; the command still runs\nKept the hold for `remote`: it runs on remote machine sandbox; validation resumes when it exits\nSqueal daemon spawned"),"{text}");
    assert_eq!(
        squeal_json::parse(&read()).unwrap()["entries"],
        Value::Array(vec![entry("remote")])
    );
    r.run(&["stop"], 0);
}

#[test]
fn locked_legacy_daemon_prevents_store_and_config_removal() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    let lock = Connection::open(r.dir.join(format!("locks/{}.sqlite", r.id))).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let out = r.run(&["remove", "--config"], 1);
    assert!(String::from_utf8_lossy(&out.stderr).contains("nothing was removed"));
    assert!(r.mark().is_file() && r.root.join("squeal.config.json").is_file());
}

#[test]
fn stop_one_registration_does_not_shut_down_its_sibling() {
    let r = Repo::new();
    r.git(&["add", "."]);
    r.git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "init",
    ]);
    r.git(&["worktree", "add", "--detach", "-q", "../sibling", "HEAD"]);
    r.run(&["start"], 0);
    let s = r.layout().unwrap();
    let owner = socket::ping(&s, Instant::now() + Duration::from_secs(2)).unwrap();
    r.run(&["start", "../sibling"], 0);
    r.run(&["stop", "missing"], 1);
    r.run(&["stop", "--until-start", "../sibling"], 0);
    assert!(!r.mark().exists());
    // The other worktree's live registration is no start of this one.
    let sibling = r.root.parent().unwrap().join("sibling");
    let id = squeal_store::layout::worktree_id_for(&sibling).unwrap();
    assert!(
        r.mark()
            .with_file_name(format!("{id}.sqlite.stopped"))
            .exists()
    );
    let end = Instant::now() + Duration::from_secs(2);
    let stats = socket::call(&s, &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    assert!(
        squeal_daemon::launch::registration(&stats, &owner.incarnation, &r.id)
            .unwrap()
            .is_some()
    );
    assert_eq!(stats["roots"].as_array().unwrap().len(), 1);
    r.git(&["worktree", "remove", "--force", "../sibling"]);
    let out = r.run(&["stop", "../sibling"], 0);
    assert!(String::from_utf8_lossy(&out.stdout).contains("which does not exist; nothing stopped"));
    r.run(&["stop"], 0);
}

#[test]
fn stopping_clone_greeting_waits_for_lifetime_and_real_registration() {
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    let s = r.layout().unwrap();
    let lock = fs::File::open(s.lifetime_lock().unwrap()).unwrap();
    lock.try_lock().unwrap();
    let path = s.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let child = r
        .cli()
        .arg("start")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let hello = format!(
        r#"[1,"{}","{}","{}","stopping"]"#,
        env!("SQUEAL_VERSION"),
        s.clone_id(),
        "a".repeat(32)
    );
    // One ping at the public decision, another at the launcher's join.
    let mut count = 0;
    while count < 2 {
        assert!(Instant::now() < until);
        if let Ok((mut stream, _)) = listener.accept() {
            stream.set_nonblocking(false).unwrap();
            stream
                .write_all(&(hello.len() as u32).to_be_bytes())
                .unwrap();
            stream.write_all(hello.as_bytes()).unwrap();
            count += 1;
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fs::remove_file(path).unwrap();
    drop(listener);
    drop(lock);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains(&format!(
        "after the {} daemon handed over",
        env!("SQUEAL_VERSION")
    )));
    let end = Instant::now() + Duration::from_secs(2);
    let pong = socket::ping(&s, end).unwrap();
    assert_ne!(pong.incarnation, "a".repeat(32));
    let stats = socket::call(&s, &pong, &Request::Stats, end)
        .unwrap()
        .unwrap();
    assert!(
        squeal_daemon::launch::registration(&stats, &pong.incarnation, &r.id)
            .unwrap()
            .is_some()
    );
    r.run(&["stop"], 0);
}

#[test]
fn legacy_socket_closes_before_lock_release_and_the_hold_survives() {
    use std::io::{BufRead, BufReader};
    let r = Repo::new();
    r.run(&["stop", "--until-start"], 0);
    fs::remove_file(r.mark()).unwrap();
    let lock = Connection::open(r.dir.join(format!("locks/{}.sqlite", r.id))).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let path = r
        .root
        .parent()
        .unwrap()
        .join(format!("squeal-{}.sock", r.id));
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut child = r
        .cli()
        .args(["stop", "--until-start"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    let mut asked = false;
    while Instant::now() < end {
        if let Ok((mut stream, _)) = listener.accept() {
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let request = squeal_json::parse(&line).unwrap();
            if request["type"] == "stop" {
                fs::remove_file(&path).unwrap();
                writeln!(stream, "{{\"ok\":true,\"type\":\"stop\"}}").unwrap();
                asked = true;
                break;
            }
            assert_eq!(request["type"], "ping");
            let pong = object! {"type"=>"ping","ok"=>true,"root"=>r.root.to_str(),"worktreeId"=>&r.id,"pid"=>i32::MAX as i64,"phase"=>"ready","startedAt"=>100,"squealVersion"=>env!("SQUEAL_VERSION")};
            writeln!(stream, "{}", to_string(&pong)).unwrap();
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    while !r.mark().exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let held = r.mark().exists() && child.try_wait().unwrap().is_none();
    drop(lock);
    let out = child.wait_with_output().unwrap();
    assert!(asked && held && out.status.success(), "{out:?}");
    let mark = squeal_json::parse(&fs::read_to_string(r.mark()).unwrap()).unwrap();
    assert_eq!(mark["untilStart"].as_bool(), Some(true));
}
