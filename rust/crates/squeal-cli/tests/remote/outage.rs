use super::*;
use squeal_json::object;

fn down() -> Value {
    object!("remote" => "command cmd:x: unreachable (the host ended); planning remote",
        "daemonNotes" => vec![object!("topic"=>"remote-lane:1", "text"=>"remote cmd:x unreachable since ISO (the host ended); 3 files not run")])
}
fn lost() -> Value {
    object!("kind"=>"remote-unreachable","remote"=>"cmd:x")
}

#[test]
fn lane_can_explain_unlisted_files_but_not_an_unrelated_timeout() {
    assert!(snapshot_outage(&down(), &[], false).is_none());
    let o = snapshot_outage(&down(), &[], true).unwrap();
    assert_eq!(
        outage_text(&o, "squeal", None),
        "remote cmd:x unreachable since ISO (the host ended); nothing runs here in its place (whenLost \"not-run\")"
    );
    assert_eq!(
        recovery_text("sq", "a", false, Some(&o)),
        "check `sq status`; when the remote is ready again is not known; once it is ready, `sq status --wait 60000 a` waits for the listing and the result"
    );
    let note = object!("topic"=>"remote-lane", "text"=>"remote cmd:x refused: slow; running here");
    let local = object!("remote"=>down()["remote"].clone(),"daemonNotes"=>vec![note]);
    assert!(snapshot_outage(&local, &[], true).is_none());
    let other = object!("kind"=>"remote-unreachable","remote"=>"cmd:y");
    let o = snapshot_outage(&down(), &[&other], false).unwrap();
    assert!(o.reason.is_none() && o.since.is_none());
}

#[test]
fn refusal_names_the_disk_deadline_and_correct_proof_worktree() {
    let v = object!("remote"=>"cmd:x: refused (too slow); disk measured again at the first run or wait from ISO, or at once after squeal pools sleep");
    let why = object!("kind"=>"remote-refused","remote"=>"cmd:x","why"=>"slow disk");
    let f = file_outage(&v, &why).unwrap();
    assert_eq!(
        outage_proof_text(&f.outage, Some("/a b")),
        "remote cmd:x refused (slow disk); nothing runs here in its place (whenLost \"not-run\"); its disk is measured again at the first run or wait from ISO, or at once by the next call after `squeal pools sleep '/a b'`; the side stays unknown; run the proof again once the remote is ready"
    );
    let text = held_run_text(&f);
    assert!(!text.contains("not known") && text.contains("a wait after `squeal pools sleep`"));
    assert_eq!(
        recovery_text("sq", "x", true, Some(&f.outage)),
        "once a check finds the disk healthy, `sq retry x` runs them again and `sq status --wait 60000 x` waits for the result"
    );
}

#[test]
fn named_wait_keeps_pending_files_original_reason_and_explains_recovery() {
    let file = object!("project"=>"p","path"=>"a b");
    let held = object!("testFile"=>file.clone(),"state"=>"pending");
    let unknown = object!("files"=>vec![object!("testFile"=>file.clone(),"notRun"=>lost())]);
    let v = object!("remote"=>"command cmd:x: awake", "unknownTestFiles"=>unknown);
    let line = named_remote_lines(&v, &[held], "sq", "'a b'");
    assert_eq!(
        line,
        [
            "Remote: remote cmd:x was unreachable, and nothing ran here in its place (whenLost \"not-run\"); it reads awake now: `sq retry 'a b'` asks it again and `sq status --wait 60000 'a b'` waits for the result."
        ]
    );
    let current = object!("testFile"=>file,"state"=>"current");
    assert!(named_remote_lines(&v, &[current], "sq", "x").is_empty());
    let f = file_outage(&v, &lost()).unwrap();
    assert!(held_run_text(&f).contains("the remote reads awake now"));
    assert!(snapshot_outage(&v, &[&lost()], false).is_none());
    assert!(
        held_run_text(&file_outage(&down(), &lost()).unwrap())
            .contains("when it is ready again is not known")
    );
}

#[test]
fn direct_listing_evidence_and_policy_matter_even_without_summary() {
    let local = object!("kind"=>"remote-lost","whenLost"=>"local","remote"=>"cmd:x");
    assert!(snapshot_outage(&Value::Null, &[&local], true).is_none());
    let listing = object!("kind"=>"not-planned","state"=>"unreachable","remote"=>"cmd:x","why"=>"ended","since"=>"ISO");
    let v = object!("listingFailedNotRun"=>object!("kind"=>"several","reasons"=>vec![local,listing]),"testFilesListed"=>false);
    assert_eq!(
        wait_outage(&v, &[]).unwrap().reason.as_deref(),
        Some("ended")
    );
    let unbound = object!("remote"=>"stack dormant: waiting for lease: pool");
    assert!(snapshot_outage(&unbound, &[&lost()], true).is_none());
}

#[test]
fn stored_latest_lane_replaces_the_old_one_and_explicit_null_stops_legacy_fallback() {
    let notes = vec![
        object!("at"=>1, "revision"=>1,"topic"=>"remote-lane", "text"=>"remote cmd:x refused: slow; 1 file not run"),
        object!("at"=>2,"revision"=>1,"topic"=>"remote-lane", "text"=>"remote cmd:x refused: slow; running here"),
    ];
    let selected = store::notes(notes);
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0]["at"], Value::Int(2));
    let mut entry = object!("testFile"=>object!("project"=>"p","path"=>"x"),"reason"=>"remote cmd:x unreachable; not run here (whenLost \"not-run\")","key"=>Value::Null,"revision"=>1,"at"=>1,"ran"=>false,"samples"=>Vec::<Value>::new());
    let reasons = store::selected_reasons(&[entry.clone()], &["x"]);
    assert_eq!(reasons, [lost()]);
    assert!(store::selected_reasons(&[entry.clone()], &["y"]).is_empty());
    if let Value::Object(o) = &mut entry {
        o.insert("notRun", Value::Null);
    }
    assert!(store::selected_reasons(&[entry], &["x"]).is_empty());
}
