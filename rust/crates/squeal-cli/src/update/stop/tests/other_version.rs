//! 032-1189: discovery and verified shutdown speak the answering version.
use super::super::super::active::tests::host;
use super::super::*;
use squeal_daemon::scratch::Scratch;
use std::{
    io::{Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
};

fn send(stream: &mut UnixStream, message: String) {
    stream
        .write_all(&(message.len() as u32).to_be_bytes())
        .unwrap();
    stream.write_all(message.as_bytes()).unwrap();
}

#[test]
fn another_version_is_listed_and_stopped_in_its_own_protocol() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().canonicalize().unwrap();
    let root = home.join("work");
    let common = root.join(".git");
    fs::create_dir(home.join("run")).unwrap();
    for dir in ["refs", "objects", "squeal"] {
        fs::create_dir_all(common.join(dir)).unwrap();
    }
    fs::write(common.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for file in [
        "store.sqlite",
        "code.sqlite",
        "lint.sqlite",
        "daemon-launch.lock",
        "daemon-lifetime.lock",
    ] {
        fs::write(common.join("squeal").join(file), []).unwrap();
    }
    let scratch = Scratch::open_live_in(&root, Some(home.join("run"))).unwrap();
    let host = host(
        &home,
        "squeal",
        &["squeal", "daemon", root.to_str().unwrap()],
        None,
    );
    let path = scratch.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    let server = thread::spawn(move || {
        let id = scratch.clone_id();
        let token = "a".repeat(32);
        let pid = std::process::id();
        for tag in [7, 8] {
            // Stats, Shutdown, each preceded by a ping.
            let mut stream = loop {
                let (mut stream, _) = listener.accept().unwrap();
                let hello = format!(r#"[1,"0.2.0-beta.1","{id}","{token}","ready"]"#);
                send(&mut stream, hello);
                let mut size = [0; 4];
                if stream.read_exact(&mut size).is_err() {
                    continue;
                }
                let mut body = vec![0; u32::from_be_bytes(size) as usize];
                stream.read_exact(&mut body).unwrap();
                assert_eq!(body[0], tag);
                assert!(body[1..].starts_with(br#"[1,"0.2.0-beta.1","#));
                break stream;
            };
            let reply = format!(r#"[1,"{token}",true,{{"pid":{pid},"roots":[]}}]"#);
            send(&mut stream, reply);
        }
    });
    let listed = host.discover().unwrap();
    native(&listed[0], Instant::now() + Duration::from_secs(2)).unwrap();
    server.join().unwrap();
}
