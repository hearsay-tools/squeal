//! 011-500 repair 1: a checkpoint resumed after a stop completes only when what
//! it covers now is proven to be what it selected. Else it ends abandoned, at
//! the revision it was requested at.
use super::{
    Repo,
    repairs::{gate, until},
};
use squeal_json::Value;
use std::fs;

const SLOW: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"slow":{"include":["**/z.test.mjs"]},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#;

struct Owed {
    r: Repo,
    id: String,
    asked: i64,
}
impl Owed {
    /// A forced checkpoint whose fast x.test.mjs ran and whose slow z.test.mjs
    /// is held open when the daemon stops.
    fn stopped() -> Self {
        Self::stopped_after(&["run", "--all", "--force"])
    }
    fn stopped_after(args: &[&str]) -> Self {
        Self::stopped_with(args, false)
    }
    /// With `current`, x.test.mjs has its result before the request is made.
    fn stopped_with(args: &[&str], current: bool) -> Self {
        let r = Repo::new();
        r.put("squeal.config.json", SLOW);
        r.put("source.mjs", "export const v = 1;");
        gate(&r, "x");
        let gated = fs::read_to_string(r.root.join("x.test.mjs")).unwrap();
        r.put("x.test.mjs", &format!("import './source.mjs'; {gated}"));
        gate(&r, "z");
        r.put("../done-x", "");
        if current {
            r.cli(&["run", "tests", "--wait", "20000"], 0);
        }
        let text = r.cli(args, 0);
        let id = text.split_whitespace().nth(1).unwrap().to_owned();
        until(|| r.root.join("../started-z").exists());
        let owed = Self {
            asked: revision(&r),
            r,
            id,
        };
        owed.r.cli(&["stop"], 0);
        assert_eq!(owed.row(&owed.id), (owed.asked, None));
        owed.r.put("../done-z", "");
        owed
    }
    fn row(&self, id: &str) -> (i64, Option<String>) {
        self.r
            .db()
            .query_row(
                "SELECT revision,end_state FROM checkpoints WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }
    /// Restart, and the end it comes to.
    fn restarted(&self) -> (i64, Option<String>) {
        self.r.cli(&["start"], 0);
        until(|| self.row(&self.id).1.is_some());
        self.row(&self.id)
    }
    #[track_caller]
    fn abandoned(&self) {
        assert_eq!(self.restarted(), (self.asked, Some("abandoned".into())));
        self.r.cli(&["status", "--wait", "10000"], 0);
        let full = &self.r.json(&["status", "--json"], 0)["fullSuite"];
        assert_eq!(full["atCurrentRevision"], Value::Bool(false), "{full:?}");
        assert!(full["lastCompletedRevision"].is_null(), "{full:?}");
        let spent: String = self
            .r
            .db()
            .query_row(
                "SELECT value FROM meta WHERE key LIKE 'checkpoint.%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(spent, "", "the next start would take it up again");
    }
    #[track_caller]
    fn completed(&self) {
        let (at, end) = self.restarted();
        assert_eq!((at, end.as_deref()), (revision(&self.r), Some("completed")));
        assert_eq!(self.starts("x"), 1);
        assert_eq!(self.starts("z"), 2);
        let full = &self.r.json(&["status", "--json"], 0)["fullSuite"];
        assert_eq!(full["lastCompletedRevision"], at);
    }
    fn starts(&self, name: &str) -> usize {
        let path = self.r.root.join(format!("../started-{name}"));
        fs::read_to_string(path).unwrap().len()
    }
    /// Rewrites the stored progress as another daemon could have left it.
    fn stored(&self, edit: &str) {
        let sql = format!("UPDATE meta SET value={edit} WHERE key LIKE 'checkpoint.%'");
        assert_eq!(self.r.db().execute(&sql, []).unwrap(), 1);
    }
}
fn revision(r: &Repo) -> i64 {
    r.db()
        .query_row("SELECT coalesce(max(number),0) FROM revisions", [], |r| {
            r.get(0)
        })
        .unwrap()
}
#[test]
fn the_only_test_file_removed_while_stopped_completes_nothing() {
    let r = Repo::new();
    r.put("squeal.config.json", SLOW);
    gate(&r, "x");
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap().to_owned();
    until(|| r.root.join("../started-x").exists());
    let asked = revision(&r);
    r.cli(&["stop"], 0);
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    r.put("../done-x", "");
    Owed { r, id, asked }.abandoned();
}
#[test]
fn a_test_file_removed_while_stopped_abandons_it() {
    let o = Owed::stopped();
    fs::remove_file(o.r.root.join("x.test.mjs")).unwrap();
    o.abandoned();
}
/// x.test.mjs has finished for the request, z.test.mjs is still owed.
#[test]
fn a_test_file_renamed_while_stopped_abandons_it() {
    for (from, to) in [("x", "w"), ("z", "a.z")] {
        let o = Owed::stopped();
        let file = |name: &str| o.r.root.join(format!("{name}.test.mjs"));
        fs::rename(file(from), file(to)).unwrap();
        o.abandoned();
    }
}
#[test]
fn a_test_file_added_while_stopped_abandons_it() {
    let o = Owed::stopped();
    o.r.put(
        "w.test.mjs",
        "import test from 'node:test'; test('new',()=>{});",
    );
    o.abandoned();
}
#[test]
fn an_input_edited_while_stopped_abandons_it() {
    let o = Owed::stopped();
    o.r.put("source.mjs", "export const v = 2;");
    o.abandoned();
}
/// It moves no key and no test file, only what the request was made under.
#[test]
fn a_setting_changed_while_stopped_abandons_it() {
    let o = Owed::stopped();
    let config = SLOW.replace(r#""baseline""#, r#""runner":{"tierSize":7},"baseline""#);
    o.r.put("squeal.config.json", &config);
    o.abandoned();
}
#[test]
fn a_harmless_restart_runs_only_the_file_it_still_owed() {
    Owed::stopped().completed();
}
#[test]
fn a_harmless_revision_while_stopped_still_completes_it() {
    let o = Owed::stopped();
    o.r.put("stays.mjs", "export const v = 1;");
    o.completed();
    assert!(o.row(&o.id).0 > o.asked);
}
#[test]
fn a_plain_checkpoint_is_proven_too() {
    let plain = ["run", "--all"];
    Owed::stopped_after(&plain).completed();
    let o = Owed::stopped_after(&plain);
    o.r.put("source.mjs", "export const v = 2;");
    o.abandoned();
}
/// A file that was current at the request was never queued, yet it is covered.
#[test]
fn a_file_current_before_the_request_is_proven_too() {
    let stopped = || {
        let o = Owed::stopped_with(&["run", "--all"], true);
        let queued = "SELECT json_extract(value,'$.total') FROM meta WHERE key LIKE 'checkpoint.%'";
        let queued: i64 = o.r.db().query_row(queued, [], |r| r.get(0)).unwrap();
        assert_eq!((queued, o.starts("x")), (1, 1));
        o
    };
    stopped().completed();
    let o = stopped();
    o.r.put("source.mjs", "export const v = 2;");
    o.abandoned();
}
/// The second daemon still knows the run that the first one credited.
#[test]
fn two_harmless_restarts_keep_the_run_of_the_first_daemon() {
    let o = Owed::stopped();
    fs::remove_file(o.r.root.join("../done-z")).unwrap();
    o.r.cli(&["start"], 0);
    until(|| o.starts("z") == 2);
    o.r.cli(&["stop"], 0);
    assert_eq!(o.row(&o.id), (o.asked, None));
    o.r.put("../done-z", "");
    assert_eq!(o.restarted(), (o.asked, Some("completed".into())));
    assert_eq!((o.starts("x"), o.starts("z")), (1, 3));
}
/// The stop may come before the daemon looked at the edit.
#[test]
fn an_input_edited_just_before_the_stop_abandons_it() {
    let r = Repo::new();
    r.put("squeal.config.json", SLOW);
    gate(&r, "x");
    r.put(
        "y.test.mjs",
        "import test from 'node:test'; test('y',()=>{});",
    );
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap().to_owned();
    until(|| r.root.join("../started-x").exists());
    let asked = revision(&r);
    r.put(
        "y.test.mjs",
        "import test from 'node:test'; test('z',()=>{});",
    );
    r.cli(&["stop"], 0);
    r.put("../done-x", "");
    Owed { r, id, asked }.abandoned();
}
#[test]
fn a_record_of_the_base_version_proves_nothing() {
    let o = Owed::stopped();
    o.stored("json_remove(value,'$.owed.selection')");
    o.abandoned();
}
/// x.test.mjs is current, but not by a run that this forced request can claim.
#[test]
fn a_forced_file_needs_the_run_made_for_the_request() {
    let o = Owed::stopped();
    o.stored("json_set(value,'$.owed.selection.ran',json('[]'))");
    o.abandoned();
}
/// The fast lane's row ends with the checkpoint that took it over, both ways.
fn joined(moved: bool) {
    let r = Repo::new();
    r.put("squeal.config.json", SLOW);
    gate(&r, "x");
    gate(&r, "z");
    let id = |text: String| text.split_whitespace().nth(1).unwrap().to_owned();
    let full = id(r.cli(&["run", "--all", "--force"], 0));
    until(|| r.root.join("../started-x").exists());
    let fast = id(r.cli(&["run", "--fast", "--force"], 0));
    assert_ne!(full, fast);
    let asked = revision(&r);
    r.cli(&["stop"], 0);
    r.put("../done-x", "");
    r.put("../done-z", "");
    if moved {
        r.put(
            "w.test.mjs",
            "import test from 'node:test'; test('new',()=>{});",
        );
    }
    let o = Owed { r, id: full, asked };
    let end = if moved { "abandoned" } else { "completed" };
    assert_eq!(o.restarted(), (asked, Some(end.into())));
    assert_eq!(o.row(&fast), (asked, Some(end.into())));
}
#[test]
fn a_joined_fast_lane_completes_with_its_proven_owner() {
    joined(false);
}
#[test]
fn a_joined_fast_lane_is_abandoned_with_its_moved_owner() {
    joined(true);
}
