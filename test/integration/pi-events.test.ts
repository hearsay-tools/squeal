import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterAll, afterEach, beforeAll, describe, expect, it } from "vitest";
import { EVENT_DEADLINE_MS } from "../../src/harness/pi/extension.js";
import { PRIMER_OPENING } from "../../src/harness/shared/primer.js";
import { type SquealRepo, squealRepo } from "../harness/helpers.js";
import { buildPiBundles } from "../harness/pi/helpers.js";
import {
  atGate,
  duringRequest,
  gateCall,
  lastMessage,
  piWorld,
  requestStarted,
  runWithExtension,
  squealMessages,
} from "../harness/pi/real-pi.js";
import { type PiMode, type PiRun, piUnavailable, textOf } from "../helpers/pi.js";
import { CALL_TRACE_ENV, firstGate, stallingWrites, tracedCalls } from "../helpers/pi-gate.js";

/*
 * Spec 009 goals 1 to 4 against the real Pi 1.0.4 and the shipped extension
 * bundle, built into a temp dir: each delivery in the next model request,
 * once per batch; the end of a run speaks once, as a continuation; an edit
 * over an undelivered regression is blocked once and can be re-issued, or,
 * when the host records that the gate missed its deadline, lands and the
 * regression is told once at the next boundary (row 011-438); a worker
 * stalled past that deadline forces the miss (review 0.1.669 B1).
 */

const unavailable = piUnavailable();
if (unavailable && process.env.CI) throw new Error(`Pi unavailable on CI: ${unavailable}`);

let extension = "";
let cleanup = () => {};
beforeAll(async () => {
  const built = await buildPiBundles();
  extension = join(built.dir, "extension.mjs");
  cleanup = built.cleanup;
}, 60_000);
afterAll(() => cleanup());

const runs: PiRun[] = [];
afterEach(() => {
  for (const run of runs.splice(0)) run.cleanup();
});

/** A fixture repository at a passing baseline. */
function passing(): SquealRepo {
  const r = squealRepo();
  r.apply(r.pass());
  return r;
}

const FAIL = "PASS -> FAIL";
const mentions = (text: string) => (request: { messages: unknown[] } | undefined) =>
  squealMessages(request as never).filter((message) => textOf(message).includes(text)).length;

describe.skipIf(unavailable !== undefined)("the Pi events with real Pi", () => {
  it.each<PiMode>(["print", "json", "rpc"])(
    "%s: a PASS -> FAIL during a tool call reaches the next request, once",
    { timeout: 60_000 },
    async (mode) => {
      const r = passing();
      const world = await piWorld(r);
      const run = await runWithExtension(
        extension,
        {
          mode,
          cwd: r.root,
          prompts: ["work"],
          env: world.env,
          plan: [
            {
              tools: [
                gateCall(0),
                { name: "read", arguments: { path: ".git/HEAD" } },
                { name: "read", arguments: { path: ".git/HEAD" } },
              ],
            },
            { text: "done" },
          ],
        },
        (done) => atGate(world, 0, done, () => r.apply(r.fail())).then(() => {}),
      );
      runs.push(run);

      expect(run.exitCode, run.stderr).toBe(0);
      expect(run.stderr).not.toMatch(/Extension error/);
      const [first, second, third] = run.requests;
      expect(third).toBeUndefined();
      expect(mentions("registered at revision")(first)).toBe(1);
      expect(mentions(FAIL)(first)).toBe(0);
      // Three parallel calls, one delivery, after the last of their results.
      expect(mentions(FAIL)(second)).toBe(1);
      expect(textOf(lastMessage(second))).toContain(FAIL);
      expect(second?.messages.filter((m) => m.role === "toolResult")).toHaveLength(3);
      for (const request of run.requests) {
        expect(request.systemPrompt).toContain(`<squeal>\n${PRIMER_OPENING}`);
      }
      expect(world.spawnedDaemon()).toBe(false);
    },
  );

  it.each<PiMode>(["print", "rpc"])(
    "%s: news after the last tool call continues the run once, then silence",
    { timeout: 60_000 },
    async (mode) => {
      const r = passing();
      const world = await piWorld(r);
      const run = await runWithExtension(
        extension,
        {
          mode,
          cwd: r.root,
          prompts: ["work"],
          env: world.env,
          plan: [{ tools: [gateCall(0)] }, { text: "done", delayMs: 1_500 }, { text: "seen" }],
        },
        (done) => duringRequest(world, 1, done, () => r.apply(r.fail())),
      );
      runs.push(run);

      expect(run.exitCode, run.stderr).toBe(0);
      const [, last, continued, more] = run.requests;
      // The final turn_end delivers nothing: the settle carries the news, as one more request.
      expect(mentions(FAIL)(last)).toBe(0);
      expect(textOf(lastMessage(continued))).toContain(FAIL);
      expect(mentions(FAIL)(continued)).toBe(1);
      expect(more).toBeUndefined();
    },
  );

  it.each<PiMode>(["print", "rpc"])(
    "%s: an edit over an undelivered regression is blocked once and can be re-issued, or told once after a witnessed gate miss",
    { timeout: 60_000 },
    async (mode) => {
      const r = passing();
      const world = await piWorld(r);
      const trace = join(world.marks, "calls.jsonl");
      const write = { name: "write", arguments: { path: "out.txt", content: "x\n" } };
      const run = await runWithExtension(
        extension,
        {
          mode,
          cwd: r.root,
          prompts: ["work"],
          env: { ...world.env, [CALL_TRACE_ENV]: trace },
          plan: [
            { tools: [gateCall(0)] },
            { tools: [write], delayMs: 1_500 },
            { tools: [write] },
            { text: "done" },
          ],
        },
        (done) => duringRequest(world, 1, done, () => r.apply(r.fail())),
      );
      runs.push(run);

      expect(run.exitCode, run.stderr).toBe(0);
      const [, , blocked, reissued, after] = run.requests;
      const writeResult = blocked?.messages.findLast((m) => m.role === "toolResult");
      expect(writeResult).toMatchObject({ role: "toolResult", toolName: "write" });
      // The host's own record of the first write's gate call, never the write's outcome.
      const gate = firstGate(tracedCalls(trace), "write");
      expect(gate, "the host never asked about the write").toBeDefined();
      if (gate?.missed !== true) {
        // The gate answered in time: the write is denied with the regression.
        const denial = lastMessage(blocked);
        expect(writeResult).toMatchObject({ isError: true });
        expect(denial).toBe(writeResult);
        expect(textOf(denial)).toMatch(/^SQUEAL · /);
        expect(textOf(denial)).toContain(FAIL);
        expect(textOf(denial)).toContain("denied this write call, so the edit was not applied");
        // The block delivered the regression: no entry repeats it.
        expect(mentions(FAIL)(blocked)).toBe(0);
        expect(mentions(FAIL)(reissued)).toBe(0);
      } else {
        // Row 011-438, spec 009 D4: the host saw the gate miss its deadline,
        // so the write lands; the boundary after that tool batch tells it, once.
        expect(writeResult).toMatchObject({ isError: false });
        expect(textOf(lastMessage(blocked))).toContain(FAIL);
        expect(mentions(FAIL)(blocked)).toBe(1);
        expect(mentions(FAIL)(reissued)).toBe(1);
      }
      expect(lastMessage(reissued)).toMatchObject({ role: "toolResult", isError: false });
      expect(readFileSync(join(r.root, "out.txt"), "utf8")).toBe("x\n");
      expect(after).toBeUndefined();
    },
  );

  it.each<PiMode>(["print", "rpc"])(
    "%s: a gate that misses its deadline lets the write land, and the next boundary tells the regression once (row 011-438)",
    { timeout: 60_000 },
    async (mode) => {
      const r = passing();
      const world = await piWorld(r);
      const trace = join(world.marks, "calls.jsonl");
      // The worker stalls past the 2 s deadline on the write's gate request only.
      const stalled = stallingWrites(extension, EVENT_DEADLINE_MS + 500);
      const write = { name: "write", arguments: { path: "out.txt", content: "x\n" } };
      const run = await runWithExtension(
        stalled,
        {
          mode,
          cwd: r.root,
          prompts: ["work"],
          env: { ...world.env, [CALL_TRACE_ENV]: trace },
          plan: [{ tools: [gateCall(0)] }, { tools: [write], delayMs: 1_500 }, { text: "done" }],
        },
        (done) => duringRequest(world, 1, done, () => r.apply(r.fail())),
      );
      runs.push(run);

      expect(run.exitCode, run.stderr).toBe(0);
      expect(firstGate(tracedCalls(trace), "write")).toMatchObject({ missed: true });
      const [, , told, after] = run.requests;
      const writeResult = told?.messages.findLast((m) => m.role === "toolResult");
      expect(writeResult).toMatchObject({ role: "toolResult", toolName: "write", isError: false });
      expect(readFileSync(join(r.root, "out.txt"), "utf8")).toBe("x\n");
      expect(textOf(lastMessage(told))).toContain(FAIL);
      expect(mentions(FAIL)(told)).toBe(1);
      // Told once: no continuation repeats it after the run's last turn.
      expect(after).toBeUndefined();
    },
  );

  it("rpc: a steer during Squeal's continuation continues the run no second time (review 009-17 B1)", {
    timeout: 60_000,
  }, async () => {
    const r = passing();
    r.policy({ stop: { blockOnKnownFailures: true } });
    r.apply(r.fail());
    const world = await piWorld(r);
    let streaming = () => {};
    const inFlight = new Promise<void>((resolve) => {
      streaming = resolve;
    });
    const run = await runWithExtension(
      extension,
      {
        mode: "rpc",
        cwd: r.root,
        prompts: ["work", { type: "steer", message: "and this", when: () => inFlight }],
        env: world.env,
        plan: [
          { tools: [gateCall(0)] },
          { text: "done" },
          { text: "seen", delayMs: 1_500 },
          { text: "steered" },
        ],
      },
      async (done) => {
        const log = await atGate(world, 0, done);
        // The steer goes in while Squeal's continuation, request 2, streams.
        if (log !== null) await requestStarted(log, 2, done);
        streaming();
      },
    );
    runs.push(run);

    expect(run.exitCode, run.stderr).toBe(0);
    const [, , continued, steered, more] = run.requests;
    const policy = /known failure/i;
    expect(textOf(lastMessage(continued))).toMatch(policy);
    expect(textOf(lastMessage(steered))).toBe("and this");
    // One continuation: the policy report once, and no request after the steer's.
    expect(squealMessages(steered).filter((m) => policy.test(textOf(m)))).toHaveLength(1);
    expect(more).toBeUndefined();
  });
});
