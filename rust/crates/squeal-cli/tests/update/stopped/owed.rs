//! A failure owed before a held stop: the same consumer (same generation)
//! hears it once while held, after one refusal by its host, with every
//! accepted delivery captured. No validation meanwhile.
use super::scenario;

/// Pi: the failure is stored with no hook after it; the stop holds; a
/// reload keeps the generation, its host refuses the idle offer, and the
/// failure is then told exactly once.
#[test]
fn pi_owed_failure_refused_once_then_told_once_while_held() {
    scenario(
        "Pi owed before stop",
        r#"
const log = [];
const a = pi({ log });
await a.start("p1");
const before = consumers("p1");
assert.equal(before.length, 1, "registered");
write(FAILING);
await until("x failed", () => xruns() > 0);
await sleep(1500); // stored; no hook since the edit
const runs = xruns();
sq("stop", "--until-start");
await a.shutdown("p1", "reload");
let refused = 0;
const b = pi({ log, reject: (t) => FAILED.test(t) && refused++ === 0 });
await b.start("p1", "reload");
// The idle wait offers the owed failure through sendMessage, which the host
// refuses once; the prompt's return value cannot be refused.
await b.settled("p1");
await until("the idle offer refused", () => refused > 0, 10000);
for (let i = 0; i < 2; i++) {
  await b.prompt("p1");
  await b.batch("p1");
}
console.error(`385 Pi owed: refused ${refused}, log ${JSON.stringify(log)}`);
assert.equal(told(log), 1, "told once after acceptance");
assert.ok(refused >= 1, "the host refused a delivery");
assert.deepEqual(consumers("p1").map((c) => c.registered_at), before.map((c) => c.registered_at));
await sleep(3000);
assert.equal(xruns(), runs, "no validation while held");
assert.ok(held());
await b.shutdown("p1");
await until("Pi consumer ended", () => consumers("p1").length === 0, 10000);
"#,
    );
}

/// OpenCode: the same through one plugin instance. The first idle after
/// the stop may report the failure (then the SDK refuses it and the plugin
/// holds it for the next message); either way it is told exactly once.
/// Idle and Stop parity rest on 384 S1-S3 (not in the first overlay).
#[test]
fn opencode_owed_failure_refused_once_then_told_once_while_held() {
    scenario(
        "OpenCode owed before stop",
        r#"
const log = [];
let refused = 0;
const oc = await opencode({
  log,
  refuse: (body) => FAILED.test(JSON.stringify(body)) && refused++ === 0,
});
assert.match((await oc.chat("o1")) ?? "", /SQUEAL/);
const before = consumers("o1");
write(FAILING);
await until("x failed", () => xruns() > 0);
await sleep(1500);
const runs = xruns();
sq("stop", "--until-start");
await oc.idle("o1");
await sleep(500);
for (let i = 0; i < 2; i++) {
  await oc.chat("o1");
  await oc.after("o1");
}
console.error(`385 OpenCode owed: refused ${refused}, log ${JSON.stringify(log)}`);
assert.equal(told(log), 1, "told once after acceptance");
assert.ok(refused >= 1, "the SDK refused a delivery (needs the idle report)");
assert.deepEqual(consumers("o1").map((c) => c.registered_at), before.map((c) => c.registered_at));
await sleep(3000);
assert.equal(xruns(), runs, "no validation while held");
await oc.dispose();
await until("OpenCode consumer ended", () => consumers("o1").length === 0, 10000);
"#,
    );
}
