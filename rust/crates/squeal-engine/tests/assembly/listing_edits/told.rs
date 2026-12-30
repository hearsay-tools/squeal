//! 032-1227. A listing told its runners every edit since the last complete one
//! again. Vitest asks each import of the repository again when it hears of a new
//! file, so each edit during a long reading paid for the same new file once more.
use super::kept::listed;
use super::*;

/// How often the runner was told of this file.
fn told(t: &Scratch, name: &str) -> usize {
    let name = format!("\"{name}\"");
    let questions = read(t, "questions");
    let told = questions.lines().filter(|l| l.starts_with("invalidate "));
    told.filter(|l| l.contains(&name)).count()
}

impl Open {
    fn told(&self, name: &str) -> usize {
        told(&self.t, name)
    }
    fn wait(&mut self, ms: u64) {
        let some = Instant::now() + Duration::from_millis(ms);
        self.log.until(&mut self.e, |_, _| Instant::now() >= some);
    }
    /// Until the runner was told of this file so often, and could answer.
    fn tell(&mut self, name: &str, times: usize) {
        let start = Instant::now();
        while self.told(name) < times {
            assert!(start.elapsed() < Duration::from_secs(10), "{name} {times}");
            self.log.step(&mut self.e);
        }
        self.wait(200);
        assert_eq!(self.told(name), times, "{name}");
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_runner_hears_of_each_edit_once() {
    for over in [3, 99] {
        let mut o = listed("told", over, |_| ());
        o.t.write("extra.mjs", "export default 1;");
        for n in 5..9 {
            let name = format!("t{n:02}.mjs");
            o.edit(&name);
            o.tell(&name, 1);
        }
        // The same file once more is another edit.
        o.edit("t05.mjs");
        o.tell("t05.mjs", 2);
        o.go_on();
        o.log.rest(&mut o.e);
        let names = ["extra.mjs", "t05.mjs", "t06.mjs", "t07.mjs", "t08.mjs"];
        assert_eq!(names.map(|n| o.told(n)), [1, 2, 1, 1, 1], "{over}");
        // After a complete listing the next edit is told, and nothing older.
        o.edit("t04.mjs");
        o.log.rest(&mut o.e);
        assert_eq!([o.told("t04.mjs"), o.told("extra.mjs")], [1, 1], "{over}");
        o.ends_as_a_new_start(&format!("{over}"));
    }
}

/// Nobody knows what a runner made of an edit when its answer did not arrive.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_is_told_again_when_its_answer_was_cut_off() {
    for over in [3, 99] {
        let mut o = listed("cut", over, |_| ());
        fs::write(o.t.0.join("mute"), "").unwrap();
        o.t.write("extra.mjs", "export default 1;");
        o.edit("t05.mjs");
        o.tell("extra.mjs", 1);
        fs::remove_file(o.t.0.join("mute")).unwrap();
        o.edit("t06.mjs");
        o.tell("extra.mjs", 2);
        assert_eq!([o.told("t05.mjs"), o.told("t06.mjs")], [2, 1], "{over}");
        // This time it has answered.
        o.edit("t07.mjs");
        o.tell("t07.mjs", 1);
        o.go_on();
        o.log.rest(&mut o.e);
        assert_eq!(o.told("extra.mjs"), 2, "{over}");
        o.ends_as_a_new_start(&format!("{over}"));
    }
}

/// Walks that a first part put aside know nothing of that answer. They go when
/// the next listing gets it too.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_lists_all_again_is_told_until_that_is_done() {
    for over in [3, 99] {
        let mut o = listed("relist", over, |_| ());
        fs::write(o.t.0.join("relist"), "").unwrap();
        o.t.write("extra.mjs", "export default 1;");
        // A first part and the listing after it both tell.
        for n in 5..7 {
            let (name, before) = (format!("t{n:02}.mjs"), o.told("extra.mjs"));
            o.edit(&name);
            o.log
                .until(&mut o.e, |_, _| told(&o.t, "extra.mjs") > before);
            o.wait(200);
        }
        fs::remove_file(o.t.0.join("relist")).unwrap();
        o.edit("t07.mjs");
        o.tell("t07.mjs", 1);
        let before = o.told("extra.mjs");
        o.edit("t08.mjs");
        o.tell("t08.mjs", 1);
        o.go_on();
        o.log.rest(&mut o.e);
        assert_eq!(o.told("extra.mjs"), before, "{over}");
        o.ends_as_a_new_start(&format!("{over}"));
    }
}
