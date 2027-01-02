// The base of every measuring scene (bench/d17): an agent that reads what the hooks say, and a run that proves
// nothing is never green.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, test, vi } from "vitest";

const { Agent, reading } = await import("../../bench/d17/agent.mjs" as string);
const { armsOf, jobsOf } = await import("../../bench/d17/jobs.mjs" as string);
const { faults, render } = await import("../../bench/d17/rows.mjs" as string);
const { stolen } = await import("../../bench/d17/scene.mjs" as string);

const folders: string[] = [];
afterEach(() => {
  vi.useRealTimers();
  for (const folder of folders.splice(0)) rmSync(folder, { recursive: true });
});

const json = (value: object) => JSON.stringify(value);
const held = (reason: string) => json({ decision: "block", reason });
const added = (additionalContext: string) => json({ hookSpecificOutput: { additionalContext } });

/** A Squeal that answers each hook from `replies`, and notes what it was asked. */
function agentWith(replies: Record<string, (input: { stop_hook_active?: boolean }) => object>) {
  const cwd = mkdtempSync(join(tmpdir(), "kit-"));
  folders.push(cwd);
  const asked: string[] = [];
  const side = {
    name: "beta",
    install: "/none",
    env: { TMPDIR: cwd },
    squeal(args: string[], { input = "{}" }) {
      const event = args[0] === "hook" ? (args[2] as string) : "squeal";
      asked.push(event);
      const reply = replies[event]?.(JSON.parse(input)) ?? {};
      return Promise.resolve({ code: 0, out: "", text: "", ms: 1, ...reply });
    },
  };
  return { agent: new Agent(side, cwd), asked };
}

test("a Stop that holds the agent makes it go on and stop again, and both texts are kept", async () => {
  const { agent, asked } = agentWith({
    stop: ({ stop_hook_active }) => ({ out: stop_hook_active ? "" : held("the check waits") }),
    "post-tool-batch": () => ({ out: added("news") }),
  });
  expect(await agent.stop()).toEqual(["the check waits"]);
  expect(asked.filter((name) => name === "stop")).toHaveLength(2);
  // Every hook of the plugin's list runs at a Stop, the one for slow checks and the waiter too.
  expect(asked.slice(0, 3).sort()).toEqual(["stop", "stop-slow", "waiter"]);
  const said = agent.messages.map((m: { step: string; text: string }) => [m.step, m.text]);
  expect(said).toEqual([
    ["Stop", "the check waits"],
    ["after Read", "news"],
  ]);
});

test("a Stop that holds for ever ends the scene", async () => {
  const { agent } = agentWith({ stop: () => ({ out: held("again") }) });
  await expect(agent.stop()).rejects.toThrow("Stop held the agent 9 times: again");
});

test("the waiter wakes an agent at rest, which looks and stops again", async () => {
  let wakes = 0;
  const { agent, asked } = agentWith({
    waiter: () => (wakes++ === 0 ? { code: 2, text: "FAIL a.test.js" } : { code: 0 }),
  });
  const resting = agent.rest(200);
  await agent.prompt();
  expect(await resting).toEqual(["FAIL a.test.js"]);
  expect(asked).toContain("stop");
});

test("what a hook says after its time is lost, as in Claude Code", async () => {
  const { agent } = agentWith({ "post-tool-batch": () => ({ out: added("late"), ms: 2001 }) });
  await agent.look();
  expect(agent.heard()).toBe("[the hook was ended after 2 s]");
});

test("only what reaches the agent is its text", () => {
  expect(reading(json({ systemMessage: "for the human" }))).toMatchObject({
    text: "",
    held: false,
  });
  expect(reading("plain")).toEqual({ text: "plain", held: false });
});

const arms = armsOf({ stable: "s", base: "b", beta: "r" });
const good = (arm: string, tag: string, more = {}) => ({
  scene: "x",
  arm,
  pair: 1,
  finished: true,
  rows: [{ arm, name: "until", value: 1, steal: 0.1, machine: "m" }],
  planted: [{ what: "a broken", seen: true }],
  version: { tag, faults: [] },
  peer: "v22.19.0",
  least: 20,
  notes: [],
  messages: [],
  ...more,
});
const three = (more = {}) => [good("stable", "s"), good("base", "b"), good("repair", "r", more)];

test("a run in which every version did the same and saw the planted fault says something", () => {
  expect(faults(three(), arms, 1)).toEqual([]);
  expect(render(three(), arms, [])).not.toContain("SAYS NOTHING");
  expect(jobsOf({ scene: "x.mjs", pairs: 2 })).toEqual([{ lane: "scene", files: 0, pairs: 2 }]);
});

test.each([
  ["a version without its row", { rows: [] }, "no rows"],
  ["a fault that nobody saw", { planted: [{ what: "a broken", seen: false }] }, "not seen: a"],
  ["no planted fault", { planted: [] }, "no fault was planted"],
  ["another version", { version: { tag: "b", faults: [] } }, "measured b, not r"],
  ["another daemon", { version: { tag: "r", faults: ["another program answers"] } }, "another pro"],
  ["no second Node", { peer: "none: ENOENT" }, "SQUEAL_PEER_NODE is no Node"],
  ["a full disk", { least: 0.4 }, "only 0.4 GB"],
  ["an early end", { finished: false, error: "no commit" }, "ended early: no commit"],
])("%s makes the run say nothing", (_, more, why) => {
  const found = faults(three(more), arms, 1);
  expect(found.join("\n")).toContain(why);
  expect(render(three(more), arms, found)).toContain("**SAYS NOTHING.**");
});

test("a missing version, and a number that never came in any, say nothing either", () => {
  expect(faults(three().slice(0, 2), arms, 1)).toEqual(["repair, run 1: no record"]);
  const never = three().map((r) => ({ ...r, rows: [{ ...r.rows[0], value: null }] }));
  expect(faults(never, arms, 1)[0]).toContain("never came in any version");
});

test("steal is read from the first line of /proc/stat", () => {
  expect(stolen("cpu  10 0 5 80 1 0 1 3 0 0\ncpu0 1")).toEqual({ steal: 3, all: 100 });
});
