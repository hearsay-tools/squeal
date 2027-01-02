//! What a run does while questions come, one after the other (032-1446).
use super::*;

/// The run itself writes a file that `y` has read.
#[test]
#[ignore = "requires paired Node executables"]
fn what_a_running_test_writes_is_in_the_next_answer() {
    let waits = "const end=";
    let writes = "while(!existsSync(dir+'/write'))await setTimeout(5);
 process.getBuiltinModule('node:fs').writeFileSync(import.meta.dirname+'/value.mjs','export default 2;');
 appendFileSync(dir+'/wrote','x');const end=";
    let r = Running::with(&BLOCK.replace(waits, writes));
    r.ask(Running::soon()).unwrap();
    assert_eq!(outcome(&files(&r.h), "y.test.mjs"), Some(Outcome::Pass));
    fs::write(r.h.temp().join("write"), "").unwrap();
    wait(|| r.h.temp().join("wrote").exists());
    for _ in 0..3 {
        r.ask(Running::soon()).unwrap();
        assert_eq!(outcome(&files(&r.h), "y.test.mjs"), None);
    }
    assert!(r.h.last().unwrap().executing);
    r.go();
    r.ends("y.test.mjs", &Outcome::Fail);
}

/// It ends while two callers ask all the time. No answer shows
/// another result than the one of the last run.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_ends_while_it_is_asked_about() {
    let r = Running::after_a_look();
    let saved = AtomicBool::new(false);
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                while !saved.load(Ordering::Acquire) {
                    r.ask(end()).unwrap();
                    let files = files(&r.h);
                    for (name, last) in [("x", Outcome::Fail), ("y", Outcome::Pass)] {
                        let told = outcome(&files, &format!("{name}.test.mjs"));
                        assert!(told.is_none() || told == Some(last), "{name}: {told:?}");
                    }
                }
            });
        }
        thread::sleep(Duration::from_millis(50));
        r.go();
        wait(|| outcome(&files(&r.h), "x.test.mjs") == Some(Outcome::Fail));
        saved.store(true, Ordering::Release);
    });
    assert_eq!(r.starts(), 3);
    r.ends("y.test.mjs", &Outcome::Pass);
}
