//! A wait for a source through many new lists, each of which refuses its questions for
//! a moment (032-1396). That ends no wait early (032-1405).
use super::*;

const SOURCE: &str = "m.mjs";
/// The first refusal can take some seconds to come, and from there on this must be
/// longer than a question about a source may stay without an answer.
const LONG: Duration = Duration::from_secs(12);

/// Edits that no test reads, until this is dropped.
struct Edits(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
fn edits(r: &Arc<Repo>) -> Edits {
    let (on, r) = (Arc::new(AtomicBool::new(true)), r.clone());
    let go = on.clone();
    let thread = std::thread::spawn(move || {
        for n in 0.. {
            if !go.load(Ordering::Acquire) {
                break;
            }
            fs::write(r.root.join("other.mjs"), format!("export const o={n};\n")).unwrap();
            sleep(Duration::from_millis(150));
        }
    });
    Edits(on, Some(thread))
}
impl Drop for Edits {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
        let _ = self.1.take().unwrap().join();
    }
}

fn readers(c: &Call) -> bool {
    c.tag == CHECKPOINT && !c.plain_checkpoint()
}

/// How long from the first question that got no answer to the last one.
fn refused(told: &Told) -> Duration {
    let no = |c: &&Call| (readers(c) || c.own()) && !c.success();
    let at: Vec<_> = told.calls.iter().filter(no).map(|c| c.at).collect();
    at.last()
        .zip(at.first())
        .map_or(Duration::ZERO, |(b, a)| *b - *a)
}

/// Real edits and lists, while this stands in for the daemon that refuses the last
/// question, and every third time the one which tests read the source. A look with an
/// answer does not count: others land.
fn through_lists(r: &Arc<Repo>, test_ends: bool) {
    let (asked, answered) = (AtomicUsize::new(0), Arc::new(AtomicBool::new(true)));
    let others = answered.clone();
    let began = Instant::now();
    let on = move || began.elapsed() < LONG;
    let relay = Relay::with(
        r,
        move |s| s.checkpoint == 2 && on() && others.load(Ordering::Acquire),
        |_| {},
        move |c, _| {
            let refuses = on()
                && (c.own()
                    || readers(c) && asked.fetch_add(1, Ordering::AcqRel).is_multiple_of(3));
            if readers(c) {
                answered.store(!refuses, Ordering::Release);
            }
            refuses.then_some(Instead::Refuse(Refusal::Busy))
        },
    );
    let edits = edits(r);
    let (child, _) = spawn_via(r, &relay, &["--wait=40000", SOURCE]);
    if test_ends {
        sleep(LONG);
        release(r);
    }
    let told = ended(child, &relay);
    drop(edits);
    told.ends(0, "pass");
    assert!(refused(&told) > Duration::from_secs(5), "{}", told.why);
}

#[test]
fn a_source_wait_goes_on_through_many_lists_while_its_test_runs() {
    let r = with(PASS);
    let waits = "async()=>{while(!existsSync('../release'))await new Promise(r=>setTimeout(r,20));";
    let slow = PASS.replace("()=>{", waits);
    let slow = format!("import {{existsSync}} from 'node:fs';{slow}");
    fs::write(r.root.join(FILE), slow).unwrap();
    through_lists(&r, true);
}

/// Its result is there from the begin.
#[test]
fn a_source_wait_goes_on_through_many_lists_while_nothing_runs() {
    through_lists(&with(PASS), false);
}

/// The status is from while the daemon listed the files, and its list is there by the
/// time of the last question. The verdict is about the named files alone.
#[test]
fn a_status_read_during_a_listing_is_enough_for_the_named_files() {
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let told = wait(&with(test), (8000, &[FILE]), Step::Before, |r| {
            let sql = "UPDATE meta SET value='0' WHERE key LIKE 'refined.%' AND value='1'";
            assert_eq!(db(r).execute(sql, []).unwrap(), 1);
        });
        told.ends(code, result);
        assert_eq!(told.looks(), 1, "{}", told.why);
    }
}
