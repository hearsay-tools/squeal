//! 032-1362: a status that names test files of a first part has its answer
//! before the rest is listed. Any other name waits for the whole list.
use super::passes::ran;
use super::*;
use squeal_json::Value;

const SHORT: Duration = Duration::from_millis(1500);
/// So many of the others can run before the one that somebody waits for.
const FEW: usize = 16;

impl Repo {
    fn file(&self, name: &str) -> PathBuf {
        self.f.settings.root.join(name)
    }
    fn look(&self, names: &[&str], within: Duration) -> Result<Value, Refusal> {
        self.look_and(true, names, within)
    }
    fn look_and(&self, waits: bool, names: &[&str], within: Duration) -> Result<Value, Refusal> {
        let request = Request::Look {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            names: names.iter().map(|n| n.to_string()).collect(),
            waits,
        };
        self.f.service.dispatch(request, Instant::now() + within)
    }
    fn last(&self, names: &[&str]) -> Result<Value, Refusal> {
        let request = Request::Last {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            names: names.iter().map(|n| n.to_string()).collect(),
        };
        self.f
            .service
            .dispatch(request, Instant::now() + Duration::from_secs(20))
    }
    /// For a moment a question whose time ran out still holds the place of the
    /// next one. That refusal says nothing of these names, so this asks again.
    fn past_busy(&self, names: &[&str]) -> Result<Value, Refusal> {
        let end = Instant::now() + SHORT;
        loop {
            match self.look(names, end.saturating_duration_since(Instant::now())) {
                Err(Refusal::Busy) if Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                reply => return reply,
            }
        }
    }
    /// The answer for `x` alone, which no other reader takes for a whole list.
    fn answers(&self, text: &str) {
        let reply = self.past_busy(&["x.test.mjs"]).unwrap();
        let files = reply["files"].as_array().unwrap();
        let [x] = &files[..] else { panic!("{reply:?}") };
        assert!(x["path"] == "x.test.mjs" && x["project"] == "app", "{x:?}");
        assert_eq!(x["current"].as_bool(), Some(true));
        let failed = i64::from(text.contains("throw"));
        assert_eq!(x["known"]["fail"].as_i64(), Some(failed), "{x:?}");
        let key: String = self.sql("SELECT key FROM test_file_keys WHERE path='x.test.mjs'");
        assert_eq!(x["key"], key.as_str());
        for ready in [&reply["fresh"], &reply["observation"]["ready"]] {
            assert_eq!(ready.as_bool(), Some(false));
        }
        let seen = self.status();
        assert_eq!(seen["observation"]["ready"].as_bool(), Some(false));
        let current = |f: &Value| f["current"].as_bool() == Some(true);
        assert!(!seen["files"].as_array().unwrap().iter().any(current));
    }
    /// The list goes on now, and the look is the one of the whole list.
    fn answers_whole(&self, names: &[&str]) {
        self.list();
        let reply = self.look(names, Duration::from_secs(20)).unwrap();
        assert_eq!(reply["observation"]["ready"].as_bool(), Some(true));
        // Of the whole list it has the named files too, and no other (032-1395).
        let files = reply["files"].as_array().unwrap().iter();
        let mut paths: Vec<_> = files.map(|f| f["path"].as_str().unwrap()).collect();
        paths.sort();
        assert_eq!(paths, names);
        let x = (reply["files"].as_array().unwrap().iter())
            .find(|f| f["path"] == "x.test.mjs")
            .unwrap();
        let key: String = self.sql("SELECT key FROM test_file_keys WHERE path='x.test.mjs'");
        assert_eq!(x["key"], key.as_str());
        assert_eq!(x["current"].as_bool(), Some(true));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_look_that_names_a_first_part_is_answered_before_the_rest_is_listed() {
    for (before, after) in [(PASS, FAIL), (FAIL, PASS)] {
        let r = ran(before, after);
        r.answers(after);
        // Asking twice costs nothing, and a hook has its own answer beside it.
        r.answers(after);
        assert!(r.listing());
        r.answers_whole(&["x.test.mjs"]);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_look_that_waits_is_answered_when_the_run_of_the_first_part_ends() {
    let mut r = Repo::new();
    r.restarted(FAIL);
    std::thread::scope(|s| {
        let look = s.spawn(|| r.look(&["x.test.mjs"], Duration::from_secs(10)));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!look.is_finished());
        r.end_run();
        let reply = look.join().unwrap().unwrap();
        assert_eq!(reply["files"].as_array().map(Vec::len), Some(1));
        assert_eq!(reply["files"][0]["known"]["fail"].as_i64(), Some(1));
    });
    r.answers(FAIL);
}

/// A test outside the part, a source, a folder's name, and one of each.
#[test]
#[ignore = "requires paired Node executables"]
fn a_look_with_any_other_name_waits_for_the_whole_list() {
    let names: [&[&str]; 5] = [
        &["y.test.mjs"],
        &["used.mjs"],
        &["z.spec.mjs"],
        &["none.test.mjs"],
        &["x.test.mjs", "y.test.mjs"],
    ];
    let r = ran(PASS, FAIL);
    for names in names {
        let refused = r.past_busy(names).unwrap_err();
        assert_eq!(refused, Refusal::Unavailable, "{names:?}");
    }
    r.answers(FAIL);
    r.answers_whole(names[4]);
}

/// None of these is known to the engine when it is asked.
#[test]
#[ignore = "requires paired Node executables"]
fn a_look_after_a_change_is_not_answered_by_the_first_part_before_it() {
    type Change = (&'static str, fn(&Repo));
    let changes: [Change; 6] = [
        ("an edit elsewhere", |r| {
            fs::write(r.file("used.mjs"), "export default 3;").unwrap()
        }),
        ("the test itself", |r| {
            let text = format!("{FAIL}// again");
            fs::write(r.file("x.test.mjs"), text).unwrap()
        }),
        ("settings", |r| {
            let path = r.file("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            let text = text.replace("*.test.mjs", "[a-x]*.test.mjs");
            fs::write(path, text).unwrap()
        }),
        ("a second project for it", |r| {
            let path = r.file("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            let text = text.replace("*.spec.mjs", "x.*.mjs");
            fs::write(path, text).unwrap()
        }),
        ("a new test", |r| {
            fs::write(r.file("new.test.mjs"), PASS).unwrap()
        }),
        ("a test less", |r| {
            fs::remove_file(r.file("wide007.test.mjs")).unwrap()
        }),
    ];
    for (what, change) in changes {
        let r = ran(PASS, FAIL);
        r.answers(FAIL);
        change(&r);
        // The stopped host lists no other first part either.
        let refused = r.past_busy(&["x.test.mjs"]).unwrap_err();
        assert_eq!(refused, Refusal::Unavailable, "{what}");
    }
}

/// 032-1377: very many tests read the edited source, and the named one is the last
/// of them. It runs before those that nobody asked for. A status that does not wait
/// for it changes no order.
#[test]
#[ignore = "requires paired Node executables"]
fn a_wait_has_its_named_test_run_before_the_others_of_the_edit() {
    let reader = "import './used.mjs';import test from 'node:test';test('x',()=>{});";
    let last = format!("wide{:03}.test.mjs", WIDE - 1);
    for waits in [true, false] {
        let r = Repo::with(reader, "1");
        let ran = || -> Vec<String> {
            let seen = r.status();
            let files = seen["files"].as_array().unwrap().iter();
            let ran = files.filter(|f| !f["known"].is_null());
            let paths = ran.map(|f| f["path"].as_str().unwrap().to_owned());
            paths.filter(|p| p.starts_with("wide")).collect()
        };
        assert_eq!(ran(), [""; 0]);
        fs::write(r.file("used.mjs"), "export default 2;").unwrap();
        r.look_and(waits, &[&last], Duration::from_secs(20))
            .unwrap();
        let mut before = vec![];
        wait_for(|| {
            before = ran();
            before.contains(&last) || before.len() > FEW
        });
        // The first part, and what ran beside it or ended since.
        let first = before.len() <= FEW;
        assert_eq!(first, waits, "{} ran: {before:?}", before.len());
    }
}

/// 032-1396: the last question of a status. A wait above does not ask which tests a
/// source selects, as nothing in the first part can tell it all of them.
#[test]
#[ignore = "requires paired Node executables"]
fn the_last_question_is_told_every_test_that_a_source_selects() {
    let reader = "import './used.mjs';import test from 'node:test';test('x',()=>{});";
    let r = Repo::with(reader, "1");
    let told = |names: &[&str]| {
        let mut reply = Err(Refusal::Busy);
        wait_for(|| {
            reply = r.last(names);
            reply != Err(Refusal::Busy)
        });
        let reply = reply.unwrap();
        assert_eq!(reply["observation"]["ready"].as_bool(), Some(true));
        reply["files"].as_array().map(Vec::len)
    };
    assert_eq!(told(&["used.mjs"]), Some(WIDE));
    assert_eq!(told(&["used.mjs", "wide000.test.mjs"]), Some(WIDE));
    assert_eq!(told(&["used.mjs", "x.test.mjs"]), Some(WIDE + 1));
    assert_eq!(told(&["none.mjs"]), Some(0));
    // It does not take long to tell which, but to compare them all with the store.
    for n in WIDE..=500 {
        fs::write(r.file(&format!("wide{n}.test.mjs")), reader).unwrap();
    }
    assert_eq!(told(&["used.mjs"]), None);
    fs::remove_file(r.file("wide500.test.mjs")).unwrap();
    assert_eq!(told(&["used.mjs"]), Some(500));
}

/// 032-1396: it is asked again beside the next list, so it does not wait for that one.
#[test]
#[ignore = "requires paired Node executables"]
fn the_last_question_waits_for_no_list() {
    let reader = "import './used.mjs';import test from 'node:test';test('x',()=>{});";
    let r = Repo::with(reader, "1");
    let key = |reply: &Value| reply["files"][0]["key"].as_str().unwrap().to_owned();
    let mut refused = 0;
    let mut old = String::new();
    for n in 0..16 {
        match r.last(&["wide000.test.mjs"]) {
            // It never tells what an edit before it ended.
            Ok(now) => {
                assert_ne!(key(&now), old, "after edit {n}");
                old = key(&now);
                fs::write(r.file("used.mjs"), format!("export default 1{n};")).unwrap();
            }
            Err(why) => {
                assert_eq!(why, Refusal::Busy);
                refused += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    assert!(refused > 0);
}
