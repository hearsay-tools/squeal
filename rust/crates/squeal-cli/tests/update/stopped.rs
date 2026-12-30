//! 032-385 with 032-384 (decision 20370): the installed Pi and OpenCode
//! entries while Squeal is stopped. A stopped hook may serve history only:
//! the stopped notice, owed news and cleanup, never validation. Each case
//! packs and installs the real entries in an isolated home and drives them
//! in one Node process (`stopped.mjs`), with the shipping CLI for stop and
//! start. Observable effects only: hook output, `squeal status --json` and
//! whether the failing test ran.
//!
//! Needs the TypeScript packer (`has_packer`) and 384's phased bind. Run on
//! Boat on both Nodes, from `rust/`, with canonical `SQUEAL_NODE` and PATH:
//! `cargo test --locked -p squeal-cli --test cli -- update::stopped --nocapture`
mod cleanup;
mod header;
mod loss;
mod owed;

use super::*;

const PRELUDE: &str = include_str!("stopped.mjs");
const PASSING: &str = "import test from 'node:test'; test('x',()=>{});";

fn scenario(name: &str, script: &str) {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let repo = live::Repo::new(home, "stopped repo");
    fs::write(home.join("stopped repo/x.test.mjs"), PASSING).unwrap();
    for harness in ["pi", "opencode"] {
        fs::create_dir_all(home.join("data/squeal").join(harness)).unwrap();
    }
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(isolated(home, BIN)
        .args(["update", "--yes"])
        .args(channel::opt_in()));
    let out = repo
        .cmd("node")
        // The installed program: `BIN` runs tests through the checkout's Claude
        // bundle, which hands over to an installed native one (032-1170).
        .env(
            "SQUEAL_TEST_BIN",
            home.join("native/current/bin/squeal")
                .canonicalize()
                .unwrap(),
        )
        .args(["--input-type=module", "-e", &format!("{PRELUDE}\n{script}")])
        .output()
        .unwrap();
    eprintln!("385 {name}: {}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{name}: {out:?}");
}

/// Held stop: new sessions on both hosts get the stopped notice and start
/// no validation. After an explicit start the edit runs and is told once.
#[test]
fn held_stop_new_sessions_get_the_notice_and_no_validation() {
    scenario(
        "held, new sessions",
        r#"
const first = pi();
await first.start("p0");
assert.match(first.messages[0] ?? "", /SQUEAL/);
await first.shutdown("p0");
sq("stop", "--until-start");
assert.ok(held());
const a = pi();
await a.start("p1");
assert.match(a.messages.join("\n"), HELD);
const oc = await opencode();
assert.equal(oc.empty, false, "a stopped load is not an empty plugin");
assert.match((await oc.chat("o1")) ?? "", HELD);
write(FAILING);
await a.edit("p1");
assert.doesNotMatch((await a.batch("p1")) ?? "", FAILED);
assert.doesNotMatch((await oc.after("o1")) ?? "", FAILED);
await quiet("held");
assert.ok(held(), "history hooks keep the hold");
await a.shutdown("p1");
await oc.dispose();
sq("start");
const b = pi();
await b.start("p2");
assert.equal(await toldOnce("after start", b, () => b.batch("p2")), 1);
assert.ok(xruns() > 0);
await b.shutdown("p2");
"#,
    );
}

/// Sessions already open at a held stop keep their consumer: the stopped
/// notice and no validation, then recovery in the same session after start.
#[test]
fn sessions_open_at_a_held_stop_recover_after_start() {
    scenario(
        "held, open sessions",
        r#"
const a = pi();
await a.start("p1");
const oc = await opencode();
assert.match((await oc.chat("o1")) ?? "", /SQUEAL/);
sq("stop", "--until-start");
assert.match((await a.prompt("p1")) ?? "", HELD);
assert.match((await oc.chat("o1")) ?? "", HELD);
write(FAILING);
await a.edit("p1");
assert.doesNotMatch((await a.batch("p1")) ?? "", FAILED);
assert.doesNotMatch((await oc.after("o1")) ?? "", FAILED);
await a.settled("p1");
await oc.idle("o1");
await quiet("open at held stop");
assert.ok(held());
sq("start");
await a.prompt("p1");
assert.equal(await toldOnce("Pi after start", a, () => a.batch("p1")), 1);
await oc.chat("o1");
assert.equal(await toldOnce("OpenCode after start", oc, () => oc.after("o1")), 1);
await a.shutdown("p1");
await oc.dispose();
"#,
    );
}

/// Ordinary stop with an unchanged tree holds; a hook observing an edit
/// lifts it, and the failure is told once after acceptance.
#[test]
fn an_ordinary_stop_holds_until_a_hook_sees_an_edit() {
    scenario(
        "ordinary",
        r#"
const a = pi();
await a.start("p1");
await until("first results", () => daemon().state === "alive");
sq("stop");
assert.match((await a.prompt("p1")) ?? "", ORDINARY);
await quiet("ordinary, unchanged");
assert.notEqual(daemon().state, "alive");
await a.edit("p1");
write(FAILING);
assert.equal(await toldOnce("ordinary lift", a, () => a.batch("p1")), 1);
assert.ok(xruns() > 0);
await a.shutdown("p1");
"#,
    );
}

/// Within ten seconds of a SessionStart that started the daemon, a stop is
/// still named, not hidden behind starting grace. It logs whether that
/// start was actually told (`startingSince` stored); if not, this case is
/// only prompt timing and says so.
#[test]
fn a_stop_inside_starting_grace_is_named() {
    scenario(
        "grace",
        r#"
const t0 = Date.now();
const a = pi();
await a.start("p1");
const since = toldStart("p1");
console.error(`385 grace: startingSince ${since} (${since == null ? "prompt timing only" : "told start"})`);
sq("stop");
const text = (await a.prompt("p1")) ?? "";
const at = Date.now() - t0;
console.error(`385 grace: prompt ${at} ms after start: ${JSON.stringify(text)}`);
assert.ok(at < 10000, `took ${at} ms`);
assert.doesNotMatch(text, STARTING);
assert.match(text, ORDINARY);
await a.shutdown("p1");
"#,
    );
}

/// Control: the same stop and prompt after the ten-second grace.
#[test]
fn a_stop_after_starting_grace_is_named() {
    scenario(
        "post-grace",
        r#"
const t0 = Date.now();
const a = pi();
await a.start("p1");
const since = toldStart("p1");
console.error(`385 post-grace: startingSince ${since}`);
await sleep(Math.max(0, 10500 - (Date.now() - t0)));
sq("stop");
const text = (await a.prompt("p1")) ?? "";
console.error(`385 post-grace: ${JSON.stringify(text)}`);
assert.match(text, ORDINARY);
await a.shutdown("p1");
"#,
    );
}

/// A refused stopped notice stays owed and is repeated once; accepted, it
/// is not repeated.
#[test]
fn a_refused_stopped_notice_stays_owed() {
    scenario(
        "refused",
        r#"
sq("stop", "--until-start");
let refuse = true;
const a = pi({ reject: (text) => refuse && HELD.test(text) && !(refuse = false) });
await a.start("p1");
assert.equal(a.messages.length, 0);
assert.match((await a.prompt("p1")) ?? "", HELD);
assert.doesNotMatch((await a.prompt("p1")) ?? "", HELD);
await quiet("refused");
await a.shutdown("p1");
"#,
    );
}

/// The history-only owner exits with no sibling; the same Pi session's next
/// event respawns a new server, still without validation, and the hold
/// survives. A failed Stats read alone is not an exit: the server must
/// change. 383 owns the idle timing.
#[test]
fn history_owner_exits_idle_and_the_same_session_respawns_it() {
    scenario(
        "idle respawn",
        r#"
sq("stop", "--until-start");
const a = pi();
await a.start("p1");
assert.match(a.messages.join("\n"), HELD);
const before = await server();
assert.ok(before, "a history owner serves");
const pins = consumers("p1").map((r) => r.registered_at);
const t0 = Date.now();
await until("history owner exit", async () => (await server()) === null, 180000);
console.error(`385 idle exit observed after ${Date.now() - t0} ms`);
await a.prompt("p1");
const after = await server();
assert.ok(after && after !== before, `a new server: ${before} -> ${after}`);
assert.deepEqual(consumers("p1").map((r) => r.registered_at), pins, "same consumer");
await quiet("respawned");
assert.ok(held());
await a.shutdown("p1");
await until("Pi consumer ended", () => consumers("p1").length === 0, 10000);
"#,
    );
}
