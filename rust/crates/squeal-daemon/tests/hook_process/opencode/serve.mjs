import assert from "node:assert/strict";
import { copyFileSync, readFileSync, renameSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
const input = JSON.parse(readFileSync(0, "utf8"));
const shims = process.argv[1];
const root = resolve(shims, "../..");
const { home, scenario } = input;
const trace = () =>
  readFileSync(`${home}/events`, "utf8").trim().split("\n").filter(Boolean).map(JSON.parse);
writeFileSync(`${home}/events`, "");
const until = async (test) => {
  const end = Date.now() + 7000;
  while (!test()) {
    if (Date.now() >= end) throw Error(`waiting for ${test}`);
    await pause(10);
  }
};
const gate = async (name) => {
  writeFileSync(`${home}/next`, trace().find(([k]) => k === "chat")[1]);
  renameSync(`${home}/next`, `${home}/${name}`);
  await until(() => existsSync(`${home}/${name}.done`));
};
async function probe() {
  const require = createRequire(`${root}/package.json`);
  const { tsImport } = require("tsx/esm/api");
  const { runOpenCode, opencodeUnavailable } = await tsImport(
    `${root}/test/helpers/opencode.ts`,
    import.meta.url,
  );
  assert.equal(opencodeUnavailable(), undefined);
  const plugin = `${home}/probe.js`;
  copyFileSync(`${root}/rust/crates/squeal-daemon/tests/hook_process/opencode/plugin.mjs`, plugin);
  let active;
  const run = await runOpenCode({
    mode: "serve",
    prompt: "hello",
    timeoutMs: 20000,
    plugins: [plugin],
    env: { PROBE: JSON.stringify({ ...input, shims }) },
    plan: [
      { text: "first", release: `${home}/${scenario === "timing" ? "active.done" : "released"}` },
      { text: "second" },
      { text: "third" },
    ],
    onRequests(requests) {
      active = until(() => requests.some((r) => r.model === "scripted-1")).then(() =>
        gate("active"),
      );
      active.catch(() => {}); // observed below, even if the first response is late
    },
    async afterReply({ message, requests }) {
      await active;
      const count = (kind) => trace().filter(([k]) => k === kind).length;
      if (scenario === "timing") {
        await until(() => count("idle"));
        if (count("sdk") && !count("deadline"))
          await until(() => requests.filter((r) => r.model === "scripted-1").length >= 2);
        await gate("heard");
        return;
      }
      if (["before", "after"].includes(scenario)) {
        await until(() => count("blocked"));
        await gate("blocked");
        await message("overtake");
      } else if (scenario === "refuse") {
        await until(() => count("aborted"));
        await message("take");
      } else {
        await until(
          () =>
            count("aborted") &&
            trace().filter(([k, t]) => k === "reply" && t === "endTurn").length === 2,
        );
      }
      if (["before", "after", "refuse"].includes(scenario))
        await until(() => trace().some(([k, t]) => k === "reply" && t === "stop"));
      await message("last");
      await gate("heard");
    },
  });
  try {
    const requests = run.requests.map(
      (r) => JSON.stringify(r.messages.at(-1)).split("PASS -> FAIL").length - 1,
    );
    const rows = trace();
    const chats = rows.filter(([k]) => k === "chat");
    const reply = (tag) => rows.find(([k, t]) => k === "reply" && t === tag);
    const vote = (tag) => rows.find(([k, t]) => k === "vote" && t === tag);
    if (scenario === "timing") {
      const stop = reply("stop");
      assert.equal(stop[6], input.wait + 500);
      const sdk = rows.find(([k]) => k === "sdk");
      const deadline = rows.find(([k]) => k === "deadline");
      if (sdk && !deadline) {
        assert.deepEqual(requests, [0, 1]);
        assert.deepEqual(sdk.slice(2), [true, true, false]);
        assert.deepEqual(vote("stop").slice(2, 5), [true, "verdict", true]);
      }
      return {
        requests,
        stop,
        verdict: vote("stop"),
        sdk,
        deadline,
        idle: rows.find(([k]) => k === "idle"),
      };
    }
    assert.deepEqual(requests, [0, 1, 0]);
    assert(rows.some(([k, v]) => k === "error" && v === "MessageAbortedError"));
    assert.deepEqual(reply("wait").slice(2, 4), [true, true]);
    assert.deepEqual(
      vote("wait").slice(2, 5),
      scenario === "before" ? [false, "miss", null] : [true, "verdict", true],
    );
    const remote = scenario === "before";
    assert.deepEqual(reply("prompt").slice(2, 4), [remote, remote]);
    assert.equal(reply("prompt")[7], "answer");
    const exact = ["early", "late"].includes(scenario);
    assert.deepEqual(
      chats.map((c) => c.slice(2)),
      [
        [false, 0],
        [exact, exact ? 0 : 1],
        [false, 0],
      ],
    );
    if (exact || scenario === "refuse") {
      const reject = rows.find(([k]) => k === "reject");
      assert.deepEqual(reject, ["reject", 400, true]);
      assert.equal(rows.indexOf(chats[1]) < rows.indexOf(reject), scenario === "early");
    } else assert(rows.some(([k]) => k === "cancelled"));
    return { requests, vote: vote("wait").slice(2, 5), remote, exact };
  } finally {
    run.cleanup();
  }
}
try {
  console.log(JSON.stringify(await probe()));
} catch (error) {
  console.log(JSON.stringify({ error: error.stack, trace: trace() }));
}
