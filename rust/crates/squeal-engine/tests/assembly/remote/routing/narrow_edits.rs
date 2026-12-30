//! 032-1211: an edit withdraws the results of the tests that read the file,
//! also when the tests run on a machine. Whatever its lane cannot vouch for
//! still withdraws them all.
use super::*;
use crate::discovery::busy::now;
use crate::lanes::{FAIL, PASS, Watched};

const FILES: usize = 12;

fn name(n: usize) -> String {
    format!("w{n}.test.mjs")
}

/// `src.mjs` is read by one test of twelve. Every file has run once.
fn started(t: &Scratch, more: Option<&str>) -> Watched {
    t.write("src.mjs", "export default 1;");
    t.write("setup.mjs", "1;");
    for n in 0..FILES {
        t.write(
            &name(n),
            "import test from 'node:test';test('works',()=>{})",
        );
    }
    let files = (0..FILES).map(name).chain(more.map(str::to_owned));
    let files: Vec<Value> = files.map(Value::from).collect();
    let count = files.len();
    let mut peer = squeal_json::Object::new();
    peer.insert("files", Value::Array(files));
    for flag in ["imports", "packages", "trace"] {
        peer.insert(flag, true);
    }
    peer.insert("mixedPython", more.is_some());
    peer.insert("graph", object! {"src.mjs"=>array![name(0)]});
    peer.insert("configFiles", array!["setup.mjs"]);
    let e = setup(t, lane("box", "not-run"), peer.into());
    e.wake_remote(true).unwrap();
    let mut w = Watched::new(e);
    w.settled();
    assert_eq!(w.e.status().files.len(), count);
    w
}

/// What the next Revision withdraws, as the journal asks it. None: everything.
fn withdrawn(w: &mut Watched) -> Option<Vec<String>> {
    w.e.reconcile();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        assert!(Instant::now() < end, "no revision: {:?}", w.e.status());
        w.e.step(now(), 1_000 + now() as i64).unwrap();
        let revision = match w.e.pending() {
            Some((token, Write::Revision(stage))) => Some((token, stage.number().is_some())),
            Some((token, _)) => Some((token, false)),
            None => None,
        };
        let Some((token, numbered)) = revision else {
            std::thread::sleep(Duration::from_millis(3));
            continue;
        };
        let files = w.e.pending_withdrawal();
        w.e.ack(token).unwrap();
        if numbered {
            return files.map(|f| f.into_iter().map(|f| f.path).collect());
        }
    }
}

fn keys(w: &Watched) -> Vec<String> {
    let files = w.e.status().files.into_iter();
    files.map(|f| f.key).collect()
}

/// How many keys differ, by the order of the listing.
fn moved(w: &Watched, before: &[String]) -> usize {
    let now = keys(w);
    assert_eq!(now.len(), before.len());
    now.iter().zip(before).filter(|(a, b)| a != b).count()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_on_a_live_lane_withdraws_its_readers_alone() {
    let t = Scratch::new("narrow");
    let mut w = started(&t, None);
    let before = keys(&w);
    // A source, then a test file, then the source again: each listing between
    // them is the lane's own.
    for (path, reader) in [("src.mjs", 0), ("w5.test.mjs", 5), ("src.mjs", 0)] {
        let text = fs::read_to_string(t.0.join("repo").join(path)).unwrap();
        t.write(path, &format!("{text}//"));
        assert_eq!(withdrawn(&mut w), Some(vec![name(reader)]), "{path}");
        w.settled();
    }
    assert_eq!(moved(&w, &before), 2);
    w.e.shutdown().unwrap();
}

/// The narrow withdrawal is no claim about the machine. The listing after it
/// still finds what moved there, and then every key goes.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_machine_that_moved_meanwhile_still_replaces_every_key() {
    let t = Scratch::new("moved-there");
    let mut w = started(&t, None);
    let before = keys(&w);
    fs::write(t.0.join("resolved"), r#"{"alias":"moved"}"#).unwrap();
    fs::write(t.0.join("fails"), name(7)).unwrap();
    t.write("src.mjs", "export default 2;");
    assert_eq!(withdrawn(&mut w), Some(vec![name(0)]));
    w.settled();
    assert_eq!(moved(&w, &before), FILES);
    assert_eq!(w.said(&name(7)).last(), Some(&FAIL));
    assert_eq!(w.said(&name(1)).last(), Some(&PASS));
    w.e.shutdown().unwrap();
}

/// None of these edits is new bytes of a file that only some tests read.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_can_reach_every_key_withdraws_them_all() {
    let t = Scratch::new("broad");
    let mut w = started(&t, None);
    let root = t.0.join("repo");
    // A new file reaches no test that does not read it (032-1214).
    t.write("extra.mjs", "1;");
    assert_eq!(withdrawn(&mut w), Some(vec![]));
    w.settled();
    for edit in ["setup", "rename", "delete", "ignore", "manifest", "config"] {
        match edit {
            "setup" => t.write("setup.mjs", "2;"),
            "rename" => fs::rename(root.join("extra.mjs"), root.join("other.mjs")).unwrap(),
            "delete" => fs::remove_file(root.join("other.mjs")).unwrap(),
            "ignore" => t.write(".gitignore", "none/\n"),
            "manifest" => t.write("package.json", r#"{"type":"module"}"#),
            _ => t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}"#),
        }
        assert_eq!(withdrawn(&mut w), None, "{edit}");
        w.settled();
    }
    // And the lane is one again whose word is enough.
    t.write("src.mjs", "export default 2;");
    assert_eq!(withdrawn(&mut w), Some(vec![name(0)]));
    w.settled();
    w.e.shutdown().unwrap();
}

/// The machine's Python is asked only by the listing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pytest_on_the_machine_keeps_the_whole_withdrawal() {
    let t = Scratch::new("python-there");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"pytest":[{"name":"py","python":"./none","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("test_sample.py", "1\n");
    let mut w = started(&t, Some("test_sample.py"));
    t.write("src.mjs", "export default 2;");
    assert_eq!(withdrawn(&mut w), None);
    w.settled();
    w.e.shutdown().unwrap();
}

/// The connection died unnoticed, so the edit takes its readers as before. The
/// listing after it fails, and then no file has a result to show. Another
/// machine may be back later: its listing replaces every key.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lost_machine_withholds_every_file_after_the_edit() {
    let t = Scratch::new("lost");
    let mut w = started(&t, None);
    let before = keys(&w);
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    let listed = |l: &&str| l.ends_with("there testFiles");
    let line = calls.lines().rev().find(listed).unwrap();
    let peer = line.split_once(' ').unwrap().0;
    fs::write(t.0.join("no-ssh"), "").unwrap();
    let kill = Command::new("/bin/kill").args(["-KILL", peer]).status();
    assert!(kill.unwrap().success());
    until(|| !crate::discovery::busy::alive(peer.parse().unwrap()));
    t.write("src.mjs", "export default 2;");
    assert_eq!(withdrawn(&mut w), Some(vec![name(0)]));
    w.until("lost", |w| w.e.control().problem.is_some());
    assert!(w.e.withheld().covers("app") && !w.e.control().ready);
    fs::remove_file(t.0.join("no-ssh")).unwrap();
    fs::write(t.0.join("resolved"), r#"{"alias":"moved"}"#).unwrap();
    w.e.remote().unwrap().reach_now();
    w.e.reconcile();
    w.settled();
    assert!(w.e.withheld().is_empty());
    assert_eq!(moved(&w, &before), FILES);
    w.e.shutdown().unwrap();
}
