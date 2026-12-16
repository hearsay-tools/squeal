import { fork } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { snapshot } from "./evidence.mjs";
import { sleep } from "./lib.mjs";
import { checkHosts } from "./paired-start.mjs";
import { summarizeMemory } from "./processes.mjs";

function launch(ctx, root, w) {
  const { o, env, bridge } = ctx;
  const file = join(o.out, `session-wt${w}.jsonl`);
  const args = [
    "--root",
    root,
    "--plugin",
    o.plugin,
    "--files",
    o.files,
    "--seed",
    String(Number(o.seed) * 100 + w),
    "--steps",
    o.steps,
    "--out",
    file,
    ...bridge.sessionArgs(root),
  ];
  const child = fork(ctx.scope.session, args, { cwd: root, env, timeout: 3600000, execArgv: [] });
  const done = new Promise((resolve) => {
    child.once("error", (e) => resolve({ code: -1, error: String(e) }));
    child.once("exit", (code, signal) => resolve({ code, signal }));
  });
  const stopped = Promise.race([new Promise((resolve) => child.once("message", resolve)), done]);
  return { child, done, stopped, file };
}
export function checkSession(rows, steps, cell) {
  const edits = rows.filter((r) => r.kind === "step");
  const hooks = rows.filter((r) => r.kind === "hook");
  const errors = [];
  if (edits.length !== steps || edits.at(-1)?.type !== "broad" || rows.at(-1)?.kind !== "end")
    errors.push("incomplete session");
  checkHooks(hooks, edits, errors);
  checkPush(rows, errors);
  let revision = -1;
  for (const [i, s] of edits.entries()) {
    const expected = stepType(i, steps);
    if (s.type !== expected || s.step !== i) errors.push(`missing ${expected} ${i}`);
    if (s.type === "status") {
      if (s.code !== 0 || s.jsonCode !== 0) errors.push(`status ${i}`);
      continue;
    }
    if ((s.type === "break" || s.type === "fix") && (!s.pushOk || !Number.isFinite(s.pushMs)))
      errors.push(`missed ${s.type} ${i}`);
    if (!currentEdit(s, revision, cell)) errors.push(`wrong or late ${s.type} ${i}`);
    revision = s.revision;
  }
  return errors;
}
function checkPush(rows, errors) {
  let post = [];
  for (const row of rows) {
    if (row.kind === "hook" && row.hook === "post-tool-batch" && row.delivered) post.push(row.text);
    if (row.kind !== "step") continue;
    if (row.type === "break" && !post.some((t) => /(^|\n)FAIL\s|PASS -> FAIL/.test(t)))
      errors.push(`missing failure delivery ${row.step}`);
    if (row.type === "fix" && !post.some((t) => /FAIL -> PASS|recovered/.test(t)))
      errors.push(`missing recovery delivery ${row.step}`);
    post = [];
  }
}
function checkHooks(hooks, edits, errors) {
  if (!hooks.some((h) => h.hook === "session-start" && h.text?.includes("SQUEAL")))
    errors.push("no SessionStart binding");
  const calls = (name) => hooks.filter((h) => h.hook === name).length;
  const n = edits.filter((r) => r.type !== "status").length;
  if (
    calls("session-start") !== 1 ||
    calls("stop") !== 1 ||
    calls("pre-tool-use") !== n ||
    calls("post-tool-batch") < n ||
    hooks.some((r) => r.code !== 0 || !(r.ms <= 2000))
  )
    errors.push("hook failure, omission or timeout");
}
function stepType(i, steps) {
  const pairs = [3, 8, 13, 18].filter((i) => i < steps - 2);
  if (pairs.includes(i)) return "break";
  if (pairs.includes(i - 1)) return "fix";
  if (i === steps - 1) return "broad";
  return i % 5 === 1 ? "status" : "benign";
}
function selected(s, cell) {
  const tests = s.selection?.testFiles ?? s.selection?.tests;
  if (!Array.isArray(tests) || !tests.length || s.selection.complete === false) return false;
  if (cell && s.type === "broad" && tests.length !== cell.files) return false;
  if (cell?.profile === "oxlint") {
    const lint = s.selection.lint?.files ?? s.selection.lint;
    if (!Array.isArray(lint) || !lint.length || lint.some((l) => l.outcome && l.outcome !== "pass"))
      return false;
  }
  return tests.every((t) => !["pending", "unknown", "stale", "unseen-edit"].includes(t.state));
}
function currentEdit(s, revision, cell) {
  const fail = s.type === "break";
  return (
    // A PreToolUse interrupt can deliver the rest of the preceding break.
    (!s.denied || s.type === "fix") &&
    s.hash &&
    s.code === (fail ? 1 : 0) &&
    s.outcome === "settled" &&
    s.result === (fail ? "fail" : "pass") &&
    Number.isSafeInteger(s.revision) &&
    s.revision > revision &&
    selected(s, cell)
  );
}
async function boundary(ctx, seconds, at, offset) {
  const { cell, meter, dir, bridge, now } = ctx;
  meter.sample();
  const stats = await bridge.stats();
  if (stats) checkHosts(meter, stats);
  const live = meter.alive();
  if (!cell.owners.every((o) => live.includes(o))) throw Error("lost daemon during idle");
  const window = meter.samples.slice(offset);
  return {
    seconds,
    elapsedMs: now() - at,
    stats,
    db: snapshot(dir),
    memory: summarizeMemory(window, cell.worktrees),
    cpu: meter.cpu(),
    atBoundary: window.at(-1).clone,
    children: [...meter.lifetime.values()].filter(
      (p) => p.type === "child" && p.last >= window[0].at,
    ).length,
  };
}
export async function sessions(ctx) {
  const { roots, cell, meter, now, o } = ctx;
  const start = meter.cpu();
  const handles = [];
  try {
    for (const [i, root] of roots.entries()) {
      if (i) await sleep(3000);
      handles.push(launch(ctx, root, i));
    }
    const stops = await Promise.all(handles.map((h) => h.stopped));
    if (stops.some((s) => !s.stopped))
      throw Error(`session stopped early ${JSON.stringify(stops)}`);
    const at = Math.max(...stops.map((s) => Number(BigInt(s.stopped) - ctx.origin) / 1e6));
    cell.lastStop = at;
    meter.sample();
    cell.sessionCpuS = meter.cpu() - start;
    cell.postStop = [];
    let offset = meter.samples.length;
    const times = o["post-stop-idle"] ? [0, 120, 420] : [0];
    for (const seconds of times) {
      await sleep(Math.max(0, at + seconds * 1000 - now()));
      if (o["post-stop-idle"] && handles.some((h) => !h.child.connected))
        throw Error("session parent exited during idle");
      cell.postStop.push(await boundary(ctx, seconds, at, offset));
      offset = meter.samples.length;
    }
  } finally {
    for (const h of handles) if (h.child.connected && o["post-stop-idle"]) h.child.send("release");
    cell.phases.sessions = await Promise.all(handles.map((h) => h.done));
  }
  const rows = handles.map((h) =>
    readFileSync(h.file, "utf8")
      .trim()
      .split("\n")
      .map((l) => JSON.parse(l)),
  );
  cell.errors.push(
    ...rows.flatMap((r, i) => checkSession(r, Number(o.steps), cell).map((e) => `wt${i}: ${e}`)),
  );
  if (cell.phases.sessions.some((s) => s.code !== 0)) cell.errors.push("session exit");
  const edits = rows.map((rs) => rs.filter((r) => r.kind === "step" && r.type !== "status"));
  cell.editHashes = edits.map((rs) => rs.map((r) => [r.type, r.module, r.hash]));
  cell.phases.edits = edits.flat().length;
  return edits.map((rs) => rs.at(-1)?.revision);
}
