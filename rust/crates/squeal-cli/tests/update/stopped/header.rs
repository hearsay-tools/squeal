//! The stopped header at a run or tool boundary. Stable tells a change of
//! daemon liveness at tool boundaries (`src/core/delivery/delivery.ts`,
//! `deliver`'s `liveness`), so a session whose first hook after the stop is
//! a run or tool result hears it there, not only at the next prompt.
use super::scenario;

#[test]
fn the_first_run_after_a_held_stop_tells_it() {
    scenario(
        "header at run",
        r#"
const a = pi();
await a.start("p1");
await a.prompt("p1");
const oc = await opencode();
assert.match((await oc.chat("o1")) ?? "", /SQUEAL/);
sq("stop", "--until-start");
const run = await a.batch("p1");
const tool = await oc.after("o1");
console.error(`385 header at run: ${JSON.stringify({ run, tool })}`);
assert.match(run ?? "", HELD, "Pi run output tells the held stop");
assert.match(tool ?? "", HELD, "OpenCode tool output tells the held stop");
await quiet("header at run");
assert.ok(held());
await a.shutdown("p1");
await oc.dispose();
"#,
    );
}
