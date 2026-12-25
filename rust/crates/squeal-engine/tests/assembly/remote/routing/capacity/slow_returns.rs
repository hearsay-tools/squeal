//! 032-551 R2-B2: slow files and groups whose remote machine is lost. They
//! wait for this machine as files that never left it do.
use super::returns::Lost;
use super::*;
use crate::lanes::PASS;
use squeal_json::array;

/// Two groups that only a request starts, and `n.test.mjs` in the backlog.
const GROUPS: &str = r#","checks":[
    {"name":"one","runner":"nodeTest","tests":["**/one.test.mjs"],"at":"manual"},
    {"name":"two","runner":"nodeTest","tests":["**/two.test.mjs"],"at":"manual"}]"#;
const ONE: &str = "one.test.mjs";
const TWO: &str = "two.test.mjs";
const FAST: &str = "n.test.mjs";

fn start(name: &str, files: &[&str], more: &str) -> Lost {
    let mut w = Lost::start(name, files, &format!("{GROUPS}{more}"), 4, array![]);
    w.until("listed", |w| w.e.control().ready);
    w
}
fn ask(w: &mut Lost, groups: &[&str]) {
    let names: Vec<_> = groups.iter().map(|g| (*g).to_owned()).collect();
    assert_eq!(w.e.request_groups(&names).unwrap(), groups.len());
}
fn runs(w: &Lost) -> Vec<String> {
    w.opened().into_iter().map(|(_, f)| f).collect()
}
/// `first` is open here and `then` waits. Then both end, one after the other.
fn one_after_the_other(mut w: Lost, first: &str, then: &str) {
    let open = runs(&w).len();
    w.stays();
    assert_eq!(runs(&w).len(), open, "{}", calls(&w.t));
    assert_eq!(runs(&w).last().unwrap(), first);
    w.waits(then);
    w.release(first);
    w.until("the other", |w| runs(w).len() == open + 1);
    assert_eq!(runs(&w).last().unwrap(), then);
    assert_eq!(w.said(first), [PASS]);
    w.release(then);
    w.until("its result", |w| w.said(then) == [PASS]);
    assert_eq!(w.load, 1, "one run at a time here: {}", calls(&w.t));
    let slots = w.most();
    w.end(slots);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_asked_groups_come_back_one_at_a_time() {
    let mut w = start("slow-two", &[ONE, TWO], "");
    ask(&mut w, &["one", "two"]);
    w.until("both there", |w| runs(w).len() == 2);
    assert_eq!(w.o.usage(), usage(0, 0));
    w.lose();
    w.until("one here", |w| runs(w).len() == 3);
    assert_eq!(w.o.usage(), usage(0, 1), "still the request's run");
    let first = runs(&w).pop().unwrap();
    let then = if first == ONE { TWO } else { ONE };
    one_after_the_other(w, &first, then);
}

/// Shape (a) of the review: the other asked group runs here already.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_asked_group_comes_back_beside_a_local_one() {
    let more = r#","remote":{"alwaysLocal":["**/two.test.mjs"]}"#;
    let mut w = start("slow-beside", &[ONE, TWO], more);
    ask(&mut w, &["one", "two"]);
    w.until("both", |w| runs(w).len() == 2);
    assert_eq!(w.o.usage(), usage(0, 1));
    lose_only(&mut w, ONE);
    w.until("back", |w| w.batches().len() == 1);
    // The local group's run is the last one that opened, or the first.
    w.stays();
    w.waits(ONE);
    assert_eq!(w.o.usage(), usage(0, 1));
    w.release(TWO);
    w.until("the other", |w| runs(w).len() == 3);
    assert_eq!(runs(&w).last().unwrap(), ONE);
    w.release(ONE);
    w.until("both said", |w| {
        [ONE, TWO].iter().all(|f| w.said(f) == [PASS])
    });
    assert_eq!(w.load, 1);
    w.end(0);
}

/// Shape (b): nobody asked for the slow file, so its run here has a permit.
/// A group that somebody asks for then waits for it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_asked_group_waits_for_a_slow_file_that_came_back() {
    let more = r#","slow":{"include":["**/s.test.mjs"],"trigger":"continuous","maxWorkers":1},
        "remote":{"alwaysLocal":["**/two.test.mjs"]}"#;
    let mut w = start("slow-leased", &["s.test.mjs", TWO], more);
    w.until("the slow file there", |w| runs(w).len() == 1);
    w.lose();
    w.until("here", |w| runs(w).len() == 2);
    assert_eq!(w.o.usage(), usage(1, 0), "a permit of its own");
    ask(&mut w, &["two"]);
    one_after_the_other(w, "s.test.mjs", TWO);
}

/// As `run --all`: the backlog runs here when the asked group comes back.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_asked_group_waits_for_a_local_background_run() {
    let more = r#","remote":{"alwaysLocal":["**/n.test.mjs"]}"#;
    let mut w = start("slow-fast", &[ONE, FAST], more);
    w.until("the backlog here", |w| runs(w).len() == 1);
    ask(&mut w, &["one"]);
    w.until("the group there", |w| runs(w).len() == 2);
    assert_eq!(w.o.usage(), usage(1, 0));
    lose_only(&mut w, ONE);
    w.until("back", |w| w.batches().len() == 1);
    w.stays();
    w.waits(ONE);
    assert_eq!(runs(&w).len(), 2, "{}", calls(&w.t));
    w.release(FAST);
    w.until("then the group", |w| runs(w).len() == 3);
    assert_eq!(w.o.usage(), usage(0, 1), "the request is kept");
    w.release(ONE);
    w.until("both said", |w| {
        [ONE, FAST].iter().all(|f| w.said(f) == [PASS])
    });
    assert_eq!(w.load, 1);
    w.end(1);
}

/// The connection that runs `path` ends, and no other run with it.
fn lose_only(w: &mut Lost, path: &str) {
    fs::write(w.t.0.join("fail-pass"), "").unwrap();
    let (pid, _) = w.opened().into_iter().find(|(_, f)| f == path).unwrap();
    let mut kill = std::process::Command::new("/bin/kill");
    assert!(kill.args(["-9", &pid]).status().unwrap().success());
}
