import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as pause } from "node:timers/promises";

const input = JSON.parse(readFileSync(0, "utf8"));
const shims = process.argv[1];
const root = resolve(shims, "../..");
const pkg = `${root}/node_modules/@earendil-works/pi-coding-agent`;
const { HOME } = process.env;
const log = `${HOME}/receipts`;
const lines = () => readFileSync(log, "utf8").trim().split("\n").filter(Boolean).map(JSON.parse);
const events = [];
let stderr = "";
async function probe() {
  assert.equal(JSON.parse(readFileSync(`${pkg}/package.json`)).version, "1.0.4");
  const { startScriptedProvider } = await import(
    `${root}/test/fixtures/opencode/scripted-provider.ts`
  );
  const provider = await startScriptedProvider({
    plan: [{ text: "first", release: `${HOME}/active.done` }, { text: "second" }],
  });
  writeFileSync(log, "");
  const child = spawn(
    process.execPath,
    [
      `${pkg}/dist/bundle/cli.js`,
      "--mode",
      "rpc",
      "--no-context-files",
      "--no-skills",
      "--no-approve",
      "--provider",
      "scripted",
      "--model",
      "scripted-1",
      "-e",
      `${root}/rust/crates/squeal-daemon/tests/hook_process/pi/extension.mjs`,
    ],
    {
      env: {
        ...process.env,
        PI_OFFLINE: "1",
        PI_CODING_AGENT_DIR: `${HOME}/agent`,
        PROBE: JSON.stringify({ ...input, shims, baseUrl: provider.url, log }),
      },
    },
  );
  child.stderr.on("data", (s) => {
    stderr += s;
  });
  createInterface({ input: child.stdout }).on("line", (s) => events.push(JSON.parse(s)));
  const send = (type) => child.stdin.write(`${JSON.stringify({ type, message: "hello" })}\n`);
  const until = async (test) => {
    const end = Date.now() + 7000;
    while (!test()) {
      if (child.exitCode !== null || Date.now() >= end) throw Error(`waiting for ${test}`);
      await pause(10);
    }
  };
  const voted = (tag) => lines().find(([k, t]) => k === "vote" && t === tag);
  const gate = async (name) => {
    writeFileSync(`${HOME}/next`, lines().find(([k]) => k === "prepare")[3]);
    renameSync(`${HOME}/next`, `${HOME}/${name}`);
    await until(() => existsSync(`${HOME}/${name}.done`));
  };
  try {
    send("new_session");
    await until(
      () => voted("start") && events.some((e) => e.command === "new_session" && e.success),
    );
    await gate("registered");
    send("prompt");
    await until(() => provider.requests.length === 1);
    if (input.mode === "stale") await until(() => voted("run"));
    await gate("active");
    await until(() => voted("wait"));
    await gate("wake");
    if (input.mode !== "fresh") send("prompt");
    await until(() => events.filter((e) => e.type === "agent_settled").length === 2);
    const errors = events.filter((e) => e.type === "extension_error");
    const requests = provider.requests.map((r) => {
      const s = JSON.stringify(r.messages);
      return [s.includes("registered at revision"), s.includes("PASS -> FAIL")];
    });
    const trace = lines();
    const stale = input.mode === "stale";
    for (const tag of ["start", "wait"]) {
      assert.deepEqual(voted(tag), ["vote", tag, !stale, "verdict", !stale]);
    }
    const sends = trace.filter(([k]) => k === "throw" || k === "returned");
    assert.deepEqual(
      sends.map((s) => s[1]),
      ["nextTurn", "followUp"],
    );
    for (const [kind, , error] of sends) {
      assert.equal(kind, stale ? "throw" : "returned");
      if (stale) assert.match(error, /stale after session replacement/);
    }
    const generation = trace.find(([k, t]) => k === "reply" && t === "start")[3];
    const handed = (tag) => trace.find(([k, t]) => k === "prepare" && t === tag)[2];
    assert.equal(handed("run"), stale ? null : generation);
    assert.equal(handed("wait"), null);
    if (stale) assert.equal(voted("run")[4], true);
    assert.equal(errors.length, input.mode === "async" ? 2 : 0);
    for (const error of errors) {
      assert.equal(error.event, "send_message");
      assert.equal(error.error, "probe content");
    }
    return { requests };
  } finally {
    writeFileSync(`${HOME}/active.done`, "");
    if (child.exitCode === null) {
      const stopped = once(child, "exit");
      child.kill("SIGKILL"); // snapshot the writer without shutdown deleting the pin
      await stopped;
    }
    await provider.close();
  }
}
try {
  console.log(JSON.stringify(await probe()));
} catch (error) {
  console.log(
    JSON.stringify({
      error: error.stack,
      stderr,
      trace: existsSync(log) ? lines() : [],
      events: events.map((e) =>
        e.type === "extension_error" || e.type === "response" ? e : e.type,
      ),
    }),
  );
}
