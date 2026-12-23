//! Connection loss: the clone owner goes away under an open session. A
//! failed Stats read alone proves nothing; each case also requires a
//! different server afterwards. No ambiguous resend: the failure is told
//! once.
use super::scenario;

/// A killed engine owner: the same Pi session and OpenCode instance keep
/// their consumers on the replacement and hear the next failure once.
#[test]
fn a_killed_owner_is_replaced_and_open_sessions_continue() {
    scenario(
        "killed owner",
        r#"
const a = pi();
await a.start("p1");
const oc = await opencode();
await oc.chat("o1");
const before = await server();
assert.ok(before, "a live owner");
const pins = [consumers("p1"), consumers("o1")].map((c) => c.map((r) => r.registered_at));
process.kill(owner(), "SIGKILL");
await until("owner gone", async () => (await server()) === null, 20000);
write(FAILING);
await a.edit("p1");
assert.equal(await toldOnce("Pi after loss", a, () => a.batch("p1")), 1);
assert.equal(await toldOnce("OpenCode after loss", oc, () => oc.after("o1")), 1);
const after = await server();
assert.ok(after && after !== before, `a new server: ${before} -> ${after}`);
assert.deepEqual([consumers("p1"), consumers("o1")].map((c) => c.map((r) => r.registered_at)), pins);
await a.shutdown("p1");
await oc.dispose();
"#,
    );
}

/// The same OpenCode plugin across the history owner's idle exit while
/// held: its next message respawns a new server and still validates
/// nothing; disposal ends the consumer. 383 owns the idle timing.
#[test]
fn the_same_opencode_plugin_survives_the_history_owner_exit() {
    scenario(
        "OpenCode idle exit",
        r#"
sq("stop", "--until-start");
const oc = await opencode();
assert.equal(oc.empty, false);
assert.match((await oc.chat("o1")) ?? "", HELD);
const before = await server();
assert.ok(before, "a history owner serves");
const pins = consumers("o1").map((r) => r.registered_at);
await until("history owner exit", async () => (await server()) === null, 180000);
await oc.chat("o1");
await oc.after("o1");
const after = await server();
assert.ok(after && after !== before, `a new server: ${before} -> ${after}`);
assert.deepEqual(consumers("o1").map((r) => r.registered_at), pins, "same consumer");
await quiet("after respawn");
assert.ok(held());
await oc.dispose();
await until("disposed consumer ended", () => consumers("o1").length === 0, 10000);
"#,
    );
}
