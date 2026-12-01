import { describe, expect, it } from "vitest";
import { expectAgrees, headerRevision } from "./agree.js";
import { e2eSuite, HOOK_BUDGET_MS } from "./harness.js";
import { ALL_PLUGINS } from "./plugins.js";
import { MATH } from "./sources.js";
import { hasNodeModulesAbove } from "./support.js";

/*
 * Spec 001 goals 1 to 3 and Testing, end to end: one PASS -> FAIL, then one
 * FAIL -> PASS, on PostToolBatch, and no change for PASS -> PASS, for a
 * failure that keeps its diagnostic, or for a break and recovery between two
 * deliveries. Every delivery agrees with `squeal status --json`. Spec 002:
 * the same for Codex, on PostToolUse; spec 024: for Antigravity, on
 * PreInvocation after a tool batch. The session's first edit gets the
 * once-per-session line (tasks 001-223 and 001-224, merged once its file is
 * current); later edits that change nothing stay silent.
 */

const fixture = e2eSuite();
const ADDS = "test/math.test.ts > math > adds";
const quiet = (s: { knownFailures: readonly unknown[] }) => s.knownFailures.length === 0;
const failing = (s: { knownFailures: readonly { validity: string }[] }) =>
  s.knownFailures.length === 1 && s.knownFailures[0]?.validity === "current";
/**
 * The first delivery after the session's first edit, its one test file already current. Row
 * 005-93: the news header's own count says it ran; the line says only that a pass is silent.
 */
const SAW_EDIT = "Squeal saw your edit; passes stay silent unless they follow a failure.";
const RAN = ": the 1 test file your edits affect has run.";

describe.each(ALL_PLUGINS)("transitions on $boundary, $name", (plugin) => {
  it("delivers one PASS -> FAIL and one FAIL -> PASS, nothing in between", async (ctx) => {
    const e = fixture(ctx, plugin);
    expect(hasNodeModulesAbove(e.plugin)).toBe(false);

    // No store yet: SessionStart only spawns the daemon (D9).
    const start = await e.hook("session-start", e.main);
    expect(start).toMatchObject({ code: 0, stderr: "", stdout: "" });
    expect(start.ms).toBeLessThan(HOOK_BUDGET_MS);
    await e.daemonReady(e.main);
    await e.settle(e.main, "a passing baseline", (s) => s.counts.current > 0 && quiet(s));

    // The first PostToolBatch registers the consumer.
    const registered = await e.hook("post-tool-batch", e.main);
    expect(registered.text).toMatch(/^SQUEAL · registered at revision \d+\n/);
    expect(registered.text).toContain("Known failures: 0");
    expectAgrees(registered.text, await e.status(e.main));

    // PASS -> PASS with new content: a run, no changed check, only the first edit's line.
    const same = await e.edit(e.main, "math", MATH(), quiet);
    expect(e.runs(e.main).some((r) => r.revision === same.revision)).toBe(true);
    const saw = await e.hook("post-tool-batch", e.main);
    expect(saw).toMatchObject({ code: 0, stderr: "" });
    // Row 005-91 (c): titled by the edit line, no longer the revision alone. Row 005-141:
    // its file already ran, so the title says `affects` rather than `queued`.
    expect(saw.text).toMatch(
      new RegExp(`^SQUEAL · your edit affects 1 test file at revision ${same.revision}\n`),
    );
    expect(saw.text).toContain(SAW_EDIT);
    expect(saw.text).toContain(RAN);
    expect(saw.text).not.toMatch(/PASS ->|FAIL ->/);
    expect((await e.hook("post-tool-batch", e.main)).stdout).toBe("");
    const again = await e.edit(e.main, "math", `${MATH()}// again\n`, quiet);
    expect(e.runs(e.main).some((r) => r.revision === again.revision)).toBe(true);
    expect(await e.hook("post-tool-batch", e.main)).toMatchObject({ stdout: "", code: 0 });

    // PASS -> FAIL.
    const broken = await e.edit(e.main, "math", MATH("-"), failing);
    const fail = await e.hook("post-tool-batch", e.main);
    expect(fail).toMatchObject({ code: 0, stderr: "" });
    expect(fail.ms).toBeLessThan(HOOK_BUDGET_MS);
    expect(fail.text).toMatch(/^SQUEAL · 1 check changed \(1 test\) at revision \d+\n/);
    expect(headerRevision(fail.text ?? "")).toBe(broken.revision);
    expect(fail.text).toContain(
      `FAIL  ${ADDS}\n      PASS -> FAIL, seen by Squeal's run at revision ${broken.revision}\n      expected -1 to be 3`,
    );
    expect(fail.text).not.toContain("pending;");
    expectAgrees(fail.text, await e.status(e.main));

    // Nothing in between: an empty boundary, then FAIL -> FAIL with the same diagnostic.
    expect((await e.hook("post-tool-batch", e.main)).stdout).toBe("");
    const still = await e.edit(e.main, "math", MATH("-"), failing);
    expect(still.revision).toBeGreaterThan(broken.revision);
    expect(e.runs(e.main).some((r) => r.revision === still.revision)).toBe(true);
    expect((await e.hook("post-tool-batch", e.main)).stdout).toBe("");

    // FAIL -> PASS.
    const fixed = await e.edit(e.main, "math", MATH(), quiet);
    const pass = await e.hook("post-tool-batch", e.main);
    expect(pass.text).toMatch(/^SQUEAL · 1 check changed \(1 test\) at revision \d+\n/);
    expect(headerRevision(pass.text ?? "")).toBe(fixed.revision);
    expect(pass.text).toContain(`PASS  ${ADDS}\n      FAIL -> PASS`);
    expect(pass.text).not.toContain("FAIL  ");
    expectAgrees(pass.text, await e.status(e.main));

    expect((await e.hook("post-tool-batch", e.main)).stdout).toBe("");
    const end = await e.hook("session-end", e.main);
    expect(end).toMatchObject({ code: 0, stdout: "", stderr: "" });
  }, 240_000);

  it(`stays silent when a check breaks and recovers between two ${plugin.boundary} calls`, async (ctx) => {
    const e = fixture(ctx, plugin);
    await e.hook("session-start", e.main);
    await e.daemonReady(e.main);
    await e.settle(e.main, "a passing baseline", (s) => s.counts.current > 0 && quiet(s));
    const registered = await e.hook("post-tool-batch", e.main);
    expect(registered.text).toContain("registered at revision");
    // The session's first edit gets its once-per-session line, so the silence below is the break's.
    await e.edit(e.main, "math", MATH(), quiet);
    expect((await e.hook("post-tool-batch", e.main)).text).toContain(SAW_EDIT);

    const broken = await e.edit(e.main, "math", MATH("-"), failing);
    const fixed = await e.edit(e.main, "math", MATH(), quiet);
    expect(fixed.revision).toBeGreaterThan(broken.revision);

    const after = await e.hook("post-tool-batch", e.main);
    expect(after).toMatchObject({ code: 0, stdout: "", stderr: "" });

    // The break was observed: the check's history has both transitions.
    const why = await e.cli(e.main, ["why", ADDS]);
    expect(why.stdout).toMatch(/PASS -> FAIL[\s\S]*FAIL -> PASS/);
    const status = await e.status(e.main);
    expect(status.knownFailures).toEqual([]);
    expect(status.revision).toBe(fixed.revision);
  }, 240_000);
});
