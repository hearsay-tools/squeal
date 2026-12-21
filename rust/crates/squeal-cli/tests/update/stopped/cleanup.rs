//! Siblings, conflicting generations and durable cleanup while stopped.
use super::scenario;

/// A held stop on one worktree leaves a sibling of the same clone
/// validating. The stopped root is never registered, even when a new
/// session there starts the shared daemon's history route.
#[test]
fn a_live_sibling_keeps_validating_and_the_stopped_root_stays_down() {
    scenario(
        "sibling",
        r#"
const sib = `${home}/sib`;
execFileSync("git", ["worktree", "add", "-q", "--detach", sib]);
execFileSync("mkdir", ["-p", `${sib}/node_modules`]);
const s = pi({ dir: sib });
await s.start("s1");
assert.equal(daemonAt(sib).state, "alive");
const a = pi();
await a.start("p1");
sq("stop", "--until-start");
assert.match((await a.prompt("p1")) ?? "", HELD);
const b = pi();
await b.start("p2");
assert.match(b.messages.join("\n"), HELD);
assert.ok(held(), "the stopped root is not registered");
assert.equal(daemonAt(sib).state, "alive", "the sibling keeps its engine");
write(FAILING);
await a.edit("p1");
assert.doesNotMatch((await a.batch("p1")) ?? "", FAILED);
write(failing("sibruns"), sib);
await s.edit("s1");
assert.equal(await toldOnce("sibling failure", s, () => s.batch("s1")), 1);
assert.ok(counted("sibruns") > 0);
await quiet("sibling");
assert.ok(held());
for (const [h, id] of [[a, "p1"], [b, "p2"]]) {
  await h.shutdown(id);
  await until(`${id} ended`, () => consumers(id).length === 0, 10000);
}
assert.equal(consumers("s1").length, 1, "the sibling's consumer stays");
await s.shutdown("s1");
"#,
    );
}

/// Two instances of one session while held: whichever holds the consumer
/// keeps it. The other's end cannot remove it; the holder's end does. An
/// OpenCode deletion and disposal end their own consumers durably.
#[test]
fn a_conflicting_generation_cannot_steal_or_end_the_consumer() {
    scenario(
        "conflict and cleanup",
        r#"
sq("stop", "--until-start");
const a = pi();
await a.start("p1");
assert.match(a.messages.join("\n"), HELD);
const first = consumers("p1");
assert.equal(first.length, 1);
const b = pi();
await b.start("p1");
const second = consumers("p1");
assert.equal(second.length, 1, "one consumer per session and agent");
const bOwns = second[0].registered_at !== first[0].registered_at || b.messages.length > 0;
console.error(`385 conflict: a ${JSON.stringify(a.messages)}, b ${JSON.stringify(b.messages)}, owner ${bOwns ? "b" : "a"}`);
const [loser, holder] = bOwns ? [a, b] : [b, a];
await loser.shutdown("p1");
await sleep(1000);
assert.equal(consumers("p1").length, 1, "a stale generation cannot end the consumer");
await holder.shutdown("p1");
await until("holder ended", () => consumers("p1").length === 0, 10000);
const oc = await opencode();
assert.match((await oc.chat("o1")) ?? "", HELD);
assert.match((await oc.chat("o2")) ?? "", HELD);
assert.equal(consumers("o1").length, 1);
await oc.deleted("o2");
await until("deleted session ended", () => consumers("o2").length === 0, 10000);
assert.equal(consumers("o1").length, 1);
await oc.dispose();
await until("disposed consumer ended", () => consumers("o1").length === 0, 10000);
await quiet("cleanup");
assert.ok(held());
"#,
    );
}
