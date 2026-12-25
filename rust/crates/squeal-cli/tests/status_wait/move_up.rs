//! 032-635: the question to move a source path's readers up, when the daemon
//! does not take it at the first look. The readers past the edit tier then
//! stay in catch-up's quiet wait, longer than any of these waits.
use super::{
    Repo,
    boundary::spawn_via,
    pace::finish,
    readers::readers_with,
    relay::{Instead, REFRESH, Relay, STATUS},
};
use squeal_daemon::socket::Refusal;
use squeal_json::Value;
use std::{fs, time::Duration};

const READERS: usize = 8;

/// An edit whose own test has run: most of its readers are in catch-up.
fn edited() -> Repo {
    let r = Repo::new();
    let config = r#"{"runner":{"tierSize":2},"coverage":{"enabled":false}}"#;
    readers_with(&r, READERS, 0, config);
    edit(&r, "edited");
    let own = r.status(&["--wait=60000", "lib.test.mjs"], 0);
    assert_eq!(own["selection"]["result"], "pass", "{own}");
    r
}

fn edit(r: &Repo, what: &str) {
    let text = format!("export const x = 1; // {what}\n");
    fs::write(r.root.join("lib.mjs"), text).unwrap();
}

struct End {
    code: Option<i32>,
    v: Value,
    stderr: String,
    why: String,
}

fn wait(r: &Repo, relay: &Relay, ms: u64) -> End {
    let (child, _) = spawn_via(r, relay, &[&format!("--wait={ms}"), "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    relay.assert_exercised(&why);
    End {
        code,
        v,
        stderr,
        why,
    }
}

impl End {
    fn passed(&self) {
        let sel = &self.v["selection"];
        assert_eq!(self.code, Some(0), "{}", self.why);
        assert_eq!(sel["outcome"], "settled", "{}", self.why);
        let current = sel["verdict"]["byClass"]["current"].as_i64();
        assert_eq!(current, Some(READERS as i64 + 1), "{}", self.why);
        self.named(0);
    }
    fn timed_out(&self) {
        assert_eq!(self.code, Some(3), "{}", self.why);
        assert_eq!(self.v["selection"]["outcome"], "timeout", "{}", self.why);
    }
    /// Lines about the question, whatever the number of looks.
    fn named(&self, lines: usize) {
        let told = self.stderr.matches("readers not moved up").count();
        assert_eq!(told, lines, "{}", self.why);
    }
}

fn looks(relay: &Relay) -> usize {
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| matches!(c.tag, STATUS | REFRESH));
    looks.count()
}

// Benchmark size-l, 2026-12-25: the daemon was busy for this one moment, and
// 17 readers of an edit stayed queued for the whole minute of the wait.
#[test]
#[ignore = "requires pnpm install"]
fn a_busy_daemon_is_asked_again_at_the_next_look() {
    let r = edited();
    let relay = Relay::moving(&r, |_, n| {
        (n == 0).then_some(Instead::Refuse(Refusal::Busy))
    });
    let end = wait(&r, &relay, 30_000);
    end.passed();
    let asked = relay.moves();
    assert_eq!(asked.len(), 2, "{}", end.why);
    assert_eq!(asked[0].moves_up(), asked[1].moves_up(), "{}", end.why);
    // Not a loop beside a busy engine: a look's pause is between them.
    let apart = asked[1].at - asked[0].at;
    assert!(apart > Duration::from_millis(500), "{}", end.why);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_busy_to_the_end_is_asked_once_a_look_and_named_once() {
    let r = edited();
    let relay = Relay::moving(&r, |_, _| Some(Instead::Refuse(Refusal::Busy)));
    let end = wait(&r, &relay, 4000);
    end.timed_out();
    end.named(1);
    let asked = relay.moves().len();
    assert!((2..=looks(&relay)).contains(&asked), "{}", end.why);
}

// Taken is taken: the same edit's readers are not asked for again, although
// they still wait. Nor is anything said: the wait lost no question.
#[test]
#[ignore = "requires pnpm install"]
fn a_question_the_daemon_took_is_not_repeated_for_the_same_edit() {
    let r = edited();
    let relay = Relay::moving(&r, |_, _| Some(Instead::Take));
    let end = wait(&r, &relay, 4000);
    end.timed_out();
    end.named(0);
    assert_eq!(relay.moves().len(), 1, "{}", end.why);
    assert!(looks(&relay) > 2, "{}", end.why);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_refusal_for_good_is_named_and_not_repeated() {
    let r = edited();
    let relay = Relay::moving(&r, |_, _| Some(Instead::Refuse(Refusal::NotRegistered)));
    let end = wait(&r, &relay, 4000);
    end.timed_out();
    end.named(1);
    assert_eq!(relay.moves().len(), 1, "{}", end.why);
}

// A new edit takes the readers to new inputs and back into the queue. The
// wait asks for those, as its verdict is about them.
#[test]
#[ignore = "requires pnpm install"]
fn a_new_edit_during_the_wait_has_its_own_readers_moved_up() {
    let r = edited();
    let lib = r.root.join("lib.mjs");
    let relay = Relay::moving(&r, move |_, n| {
        if n > 0 {
            return None;
        }
        // Between the look and its question.
        fs::write(&lib, "export const x = 1; // edited again\n").unwrap();
        Some(Instead::Take)
    });
    let end = wait(&r, &relay, 30_000);
    end.passed();
    let asked = relay.moves();
    let (first, last) = (asked[0].moves_up(), asked.last().unwrap().moves_up());
    assert!(first < last, "{}", end.why);
}
