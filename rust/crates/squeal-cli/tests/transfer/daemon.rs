use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixListener,
    thread,
    time::{Duration, Instant},
};

fn serve(listener: UnixListener, replies: Vec<Value>) -> Vec<Value> {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    replies
        .into_iter()
        .map(|reply| {
            let mut stream = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(8) =>
                    {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => panic!("waiting for daemon request: {e}"),
                }
            };
            // On BSD the accepted stream inherits O_NONBLOCK from the listener.
            stream.set_nonblocking(false).unwrap();
            let mut line = String::new();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(stream, "{}", to_string(&reply)).unwrap();
            squeal_json::parse(&line).unwrap()
        })
        .collect()
}

#[test]
fn asks_the_serving_daemon_then_notifies_it_and_never_retries_an_accepted_import_locally() {
    for lost in [false, true] {
        let tmp = repo();
        let root = tmp.path();
        let sock = root.join("test.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let id = worktree_id_for(root).unwrap();
        seed_with(root, |db| {
            db.connection().execute("INSERT INTO worktrees VALUES(?, 'root', 'common',1,1,?,1,unixepoch()*1000,30000,'version')",[&id,sock.to_str().unwrap()]).unwrap();
        });
        run(root, &["export", "--out", "data"], 0);
        let pending = object! {"ok"=>true,"type"=>"import","requestId"=>"a","outcome"=>Value::Null};
        let mut replies = vec![pending];
        if !lost {
            let counts = object! {"results"=>5,"alreadyStored"=>0,"closures"=>1,"startup"=>0,"observed"=>0,"rekeyed"=>0};
            replies.push(object!{"ok"=>true,"type"=>"import","requestId"=>"a","outcome"=>object!{"counts"=>counts,"commitHere"=>true}});
            replies.push(object! {"ok"=>true,"type"=>"retry"});
        }
        let server = thread::spawn(move || serve(listener, replies));
        let (out, err) = run(root, &["import", "data"], i32::from(lost));
        let requests = server.join().unwrap();
        assert_eq!(requests[0]["type"], "import");
        assert_eq!(requests[0]["storeSchema"], squeal_store::SCHEMA_VERSION);
        assert_eq!(requests[0]["worktreeId"], id.as_str());
        assert_eq!(requests[0]["fileHash"].as_str().unwrap().len(), 64);
        if lost {
            assert!(
                err.contains(
                    "the daemon took the import and then stopped answering (its socket is gone)"
                ),
                "{err}"
            );
        } else {
            assert_eq!(
                requests[1],
                object! {"type"=>"import-status","requestId"=>"a"}
            );
            assert_eq!(requests[2], object! {"type"=>"retry"});
            assert!(out.starts_with("Imported 5 results"), "{out}");
            assert!(out.contains("Environment of project \"unit\": equal to this worktree's"));
        }
        let store =
            squeal_store::read_only::open_read_only(&root.join(".git/squeal/store.sqlite"), 1000)
                .unwrap();
        assert_eq!(
            store
                .connection()
                .query_row("SELECT count(*) FROM imports", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
