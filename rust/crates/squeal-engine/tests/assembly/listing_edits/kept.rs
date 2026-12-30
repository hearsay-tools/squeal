//! 032-1227. A file that comes or goes makes every walk of before it doubtful,
//! and the listing after it reads them all. What it has read stays read when
//! the next edit ends it. Before, each edit began that reading from nothing, so
//! it had no end while edits kept coming, and an edit that got no first part
//! waited for the end.
use super::*;

/// All is listed, and the walk of the tenth test is held back from now on. In a
/// first listing a new file starts the runner anew, which is another matter.
pub(super) fn listed(name: &str, over: usize, more: impl Fn(&Scratch)) -> Open {
    let mut o = open_with(name, over, more);
    o.go_on();
    o.log.rest(&mut o.e);
    for notes in ["questions", "answers"] {
        fs::write(o.t.0.join(notes), "").unwrap();
    }
    fs::write(o.t.0.join("hold"), test(9)).unwrap();
    o
}

/// The tests that no edit here reaches and whose walks nobody holds back.
const OTHERS: [usize; 9] = [0, 1, 2, 3, 4, 10, 11, 12, 13];

impl Open {
    /// Until the runner has walked the others so often, and the engine has them.
    fn read_on(&mut self, times: usize) {
        let t = &self.t;
        self.log.until(&mut self.e, |_, _| {
            let answers = read(t, "answers");
            let had = |n: &usize| answers.lines().filter(|l| *l == test(*n)).count();
            OTHERS.iter().all(|n| had(n) >= times)
        });
        let some = Instant::now() + Duration::from_millis(200);
        self.log.until(&mut self.e, |_, _| Instant::now() >= some);
    }
    fn walked(&self) -> [usize; 9] {
        OTHERS.map(|n| self.walks(n))
    }
}

/// A tier has room for two tests, so the third edit is in no first part.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_reading_after_a_new_file_goes_on_where_an_edit_ended_it() {
    for over in [3, 99] {
        let mut o = listed("kept", over, |_| ());
        o.t.write("extra.mjs", "export default 1;");
        o.edit("t05.mjs");
        o.read_on(1);
        for n in 6..9 {
            o.edit(&format!("t{n:02}.mjs"));
            let some = Instant::now() + Duration::from_millis(300);
            o.log.until(&mut o.e, |_, _| Instant::now() >= some);
        }
        assert_eq!(o.walked(), [1; 9], "{over}");
        o.go_on();
        o.log.rest(&mut o.e);
        assert_eq!(o.walked(), [1; 9], "{over}");
        assert_eq!(o.log.ran(), names(&set([5, 6, 7, 8])), "{over}");
        o.ends_as_a_new_start(&format!("{over}"));
    }
}

/// It can win an import of any of them, so no walk of before it counts.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_second_new_file_ends_the_walks_that_a_first_one_left() {
    let imports = |t: &Scratch| {
        let text = "import test from 'node:test';import './late.mjs';test('x',()=>{});";
        t.write(&test(8), text);
        t.write("late.mjs", "export default 1;");
    };
    for over in [3, 99] {
        let mut o = listed("again", over, imports);
        fs::remove_file(o.t.0.join("repo/late.mjs")).unwrap();
        o.edit("t05.mjs");
        o.read_on(1);
        o.t.write("late.mjs", "export default 2;");
        o.edit("t06.mjs");
        o.read_on(2);
        assert_eq!(o.walked(), [2; 9], "{over}");
        o.go_on();
        o.log.rest(&mut o.e);
        o.ends_as_a_new_start(&format!("{over}"));
    }
}

/// The edit comes so many steps after the new file: before the runner has heard
/// of that file, while it is told, or while it walks. A walk of before the file
/// never counts.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_walk_of_before_a_new_file_outlives_it() {
    for over in [3, 99] {
        for steps in 0..8 {
            let mut o = listed(&format!("steps{steps}-"), over, |_| ());
            o.t.write("extra.mjs", "export default 1;");
            let before = o.e.status().revision;
            o.e.reconcile();
            o.log.until(&mut o.e, |_, e| e.status().revision > before);
            for _ in 0..steps {
                o.log.step(&mut o.e);
            }
            o.edit("t05.mjs");
            o.go_on();
            o.log.rest(&mut o.e);
            let walked = o.walked();
            assert!(walked.iter().all(|n| *n > 0), "{steps}: {walked:?}");
            o.ends_as_a_new_start(&format!("{over} {steps}"));
        }
    }
}
