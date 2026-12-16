use super::*;
use squeal_keys::digest::sha256_hex;
use std::{io::Write, os::unix::fs::MetadataExt};

const PRIMER: &str = concat!(
    "Squeal runs this repository's checks in the background and tells you with your next tool ",
    "call when one changes; a pass is silent. Read the squeal skill before you run or judge ",
    "tests: it says what to do instead of a hand run, and with a failure you did not cause. ",
    "`squeal checks` lists this repository's checks and when each runs; ",
    "`squeal status` gives the current results."
);

// 130's private file only. Create exclusively when no target hook is active.
const STOP: &str = r#"{"at":1,"untilStart":true,"tree":null}"#;
pub(super) fn mark(pair: &Pair<'_>, key: &Key) -> tempfile::NamedTempFile {
    let digest = sha256_hex(&[
        pair.scratch.clone_id().as_bytes(),
        b"\0",
        key.identity().worktree_id.as_bytes(),
    ]);
    let socket = pair.scratch.socket().unwrap();
    let mut file = tempfile::Builder::new()
        .prefix(&format!("stop-{digest}.json"))
        .rand_bytes(0)
        .tempfile_in(socket.parent().unwrap())
        .unwrap();
    file.write_all(STOP.as_bytes()).unwrap();
    file
}

const COMPLEXITY: &str = "Complexity: 0 functions over 20; squeal code lists them.";

fn counted(pair: &mut Pair<'_>) -> Live {
    let d = empty_start(pair);
    pair.roots[0].until(&d.server, |v| v["observation"]["code"]["revision"] == 0);
    d
}

fn stopped(linked: bool) {
    fixture::with_analysis(|pair| {
        let d = counted(pair);
        without_engine(pair, d, linked, |pair| {
            let key = pair.key(0, "session", "main");
            let stop = mark(pair, &key);
            pair.roots[0].edit("broken", "unobserved");
            let post = object! {
                "session_id" => "session",
                "hook_event_name" => "PostToolUse",
                "cwd" => pair.roots[0].name(),
                "tool_name" => "apply_patch"
            };
            lost_live(pair, 0, Codex, "post-tool-use", post.clone());
            let lost = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                let c = key.resolve(tx)?.expect("stopped Tool must still register");
                let pending = context::owed(tx, &c)?.unwrap();
                assert!(pending.primer && c.turn(tx)?.idle.is_none());
                let Some(Daemon::Down(h)) = pending.seed.header.daemon else {
                    panic!("expected explicit stop")
                };
                assert!(
                    h.stopped
                        && h.until_start
                        && h.starting_since.is_none()
                        && h.start_mark.is_none()
                );
                Ok(c)
            })
            .unwrap();
            let expected = format!(
                "SQUEAL · registered at revision 0
Recorded at revision 0; workspace not confirmed.
Revision 0: The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 0.
Known failures: 0; 1 of 1 test file matched recorded inputs.
{COMPLEXITY}

{PRIMER}"
            );
            check(
                pair,
                "post-tool-use",
                post.clone(),
                &context("PostToolUse", &expected),
            );
            let renewed = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                let c = key.resolve(tx)?.unwrap();
                assert!(c.generation() != lost.generation());
                assert_eq!(
                    c.read(tx, Slot::Liveness)?.stored().unwrap()["state"],
                    "stopped by request"
                );
                Ok(c)
            })
            .unwrap();
            let mut last = paid(pair, &renewed, 0);
            assert!(last.idle.is_none() && last.delivered.is_none());
            for _ in 0..2 {
                check(pair, "post-tool-use", post.clone(), "");
                let state = paid(pair, &renewed, 0);
                assert!(state.idle.is_none() && state.delivered.is_none());
                assert!(state.seen > last.seen && state.stamp == last.stamp);
                last = state;
            }
            stop.as_file().try_lock().unwrap();
            assert_eq!(
                stop.as_file().metadata().unwrap().ino(),
                fs::symlink_metadata(stop.path()).unwrap().ino()
            );
            assert_eq!(fs::read_to_string(stop.path()).unwrap(), STOP);
            stop.close().unwrap();
        });
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_stopped_tool() {
    stopped(false);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn peer_stopped_tool() {
    stopped(true);
}

// A registered root need not have a consumer. The missing prompt opens
// in-turn before launching (or joining) and loses its first answer.
fn missing(linked: bool) {
    fixture::with_analysis(|pair| {
        let d = counted(pair);
        let key = pair.key(0, "session", "main");
        let payload = input(pair, "UserPromptSubmit");
        let owed = |pair: &Pair<'_>| {
            let pin = debt(pair, &key, Codex, true, false);
            writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                assert!(pin.turn(tx)?.idle.is_none());
                assert_eq!(pin.read(tx, Slot::Revision)?.stored(), Some(&0.into()));
                Ok(())
            })
            .unwrap();
            pin
        };
        let (live, sibling, first) = if linked {
            pair.unregister(&d, 0);
            let sibling = peer(pair, &d);
            lost_live(pair, 0, Codex, "user-prompt-submit", payload.clone());
            // Pre-engine grace and no scan, despite the now-active target.
            pair.bind(&d, 0);
            (d, Some(sibling), owed(pair))
        } else {
            pair.shutdown(d);
            let mut call = pair.native(0, Codex, "user-prompt-submit", payload.clone(), Disconnect);
            pair.launcher.wait(2, &mut call);
            assert!(!pair.scratch.socket().unwrap().try_exists().unwrap());
            let before = owed(pair);
            call.disconnect();
            pair.launcher.release();
            let out = call.finish();
            assert_eq!(out.code, 0);
            assert!(out.out.is_none() && out.err.is_empty());
            let live = pair.connect(2, 0);
            assert!(owed(pair) == before);
            (live, None, before)
        };
        // Reopening may restore the run, so require currency, not a new producer.
        pair.roots[0].until(&live.server, |v| {
            v["observation"]["revision"] == 0 && v["files"][0]["current"].as_bool() == Some(true)
        });
        check(
            pair,
            "user-prompt-submit",
            payload.clone(),
            &context(
                "UserPromptSubmit",
                &format!("{HEADER}\n{COMPLEXITY}\n\n{PRIMER}"),
            ),
        );
        let renewed = writer::snapshot(pair.scratch, StoreKind::Main, |tx| key.resolve(tx))
            .unwrap()
            .unwrap();
        assert!(renewed.generation() != first.generation());
        let heard = paid(pair, &renewed, 0);
        assert!(heard.idle.is_none() && heard.delivered.is_none());
        check(pair, "user-prompt-submit", payload, "");
        let next = paid(pair, &renewed, 0);
        assert!(next.stamp != heard.stamp && next.delivered.is_none());
        if let Some(peer) = sibling {
            peer_intact(pair, &live, &peer);
        }
        pair.shutdown(live);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_missing_prompt() {
    missing(false);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn peer_missing_prompt() {
    missing(true);
}
