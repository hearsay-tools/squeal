import { fork } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { snapshot } from "./evidence.mjs";
import { sleep } from "./lib.mjs";
import { reach } from "./module-tree.mjs";
import { checkHosts } from "./paired-start.mjs";
import { summarizeMemory } from "./processes.mjs";

/** A cell's own limits as session options; none for a cell that has the usual ones. */
export const limitArgs = (limits) =>
  limits ? ["--broad-wait", String(limits.broadMs), "--edit-wait", String(limits.editMs)] : [];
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
    ...bridge.sessionArgs(),
    ...limitArgs(ctx.limits),
  ];
  const child = fork(ctx.scope.session, args, {
    cwd: root,
    env,
    timeout: ctx.limits?.sessionMs ?? 3600000,
    execArgv: [],
  });
  const done = new Promise((resolve) => {
    child.once("error", (e) => resolve({ code: -1, error: String(e) }));
    child.once("exit", (code, signal) => resolve({ code, signal }));
  });
  const stopped = Promise.race([new Promise((resolve) => child.once("message", resolve)), done]);
  return { child, done, stopped, file };
}
export function checkSession(rows, steps, cell, wt = 0) {
  const edits = rows.filter((r) => r.kind === "step");
  const hooks = rows.filter((r) => r.kind === "hook");
  const errors = [];
  if (edits.length !== steps || edits.at(-1)?.type !== "broad" || rows.at(-1)?.kind !== "end")
    errors.push("incomplete session");
  checkHooks(hooks, edits, errors);
  checkPush(rows, errors);
  let revision = cell?.baseline?.[wt]?.revision ?? 0;
  if (wt === 0 && cell?.preflight) revision = cell.preflight.recovery.revision ?? revision;
  revision = checkSteps(edits, steps, cell, errors, revision);
  if (cell?.final && revision !== cell.final[wt]?.revision) errors.push("wrong final revision");
  return errors;
}
function checkSteps(edits, steps, cell, errors, revision) {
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
  return revision;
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
function cliSelection(s, expected, backend) {
  const a = s.selection;
  if (
    a.complete !== true ||
    a.unknown ||
    a.unseen?.length ||
    a.leftForPause?.length ||
    a.unmatched?.length ||
    a.verdict?.revision !== s.revision ||
    a.verdict.testFiles !== expected ||
    !Array.isArray(a.paths) ||
    !Array.isArray(a.testFiles) ||
    !a.paths.every((p) => p?.kind === "source" && p.selects === expected) ||
    !a.testFiles.every((t) => t?.state === "current" && (!t.verdict || t.verdict === s.result))
  )
    return null;
  return cliPaths(a, s, backend);
}
function cliPaths(a, s, backend) {
  const lint = a.lint?.files ?? [];
  if (
    a.lint?.unavailable ||
    !Array.isArray(lint) ||
    !lint.every((l) => l?.tool === "oxlint" && l.outcome === "pass")
  )
    return null;
  if (backend === "rust" && !a.lint && s.lintWitness) {
    const w = s.lintWitness;
    if (w.revision !== s.revision || w.outcome !== "pass" || !w.blob) return null;
    lint.push(w);
  }
  const path = (entry) => entry.path;
  return { files: a.paths.map(path), tests: a.testFiles.map(path), lint: lint.map(path) };
}
function exact(paths, expected) {
  return (
    Array.isArray(paths) && paths.length === expected.size && paths.every((p) => expected.delete(p))
  );
}
function selected(s, cell) {
  if (!cell || !s.selection || s.selection.complete === false) return false;
  const broad = s.type === "broad";
  const i = s.module;
  if (!broad && (!Number.isSafeInteger(i) || i < 0 || i >= cell.files)) return false;
  const source = broad ? "src/core.ts" : `src/m${i}.ts`;
  const modules = broad ? Array.from({ length: cell.files }, (_, i) => i) : reach(i, cell.files);
  const expected = new Set(Array.from(modules, (i) => `test/m${i}.test.ts`));
  const paths = cliSelection(s, expected.size, cell.backend);
  return (
    !!paths &&
    exact(paths.files, new Set([source])) &&
    exact(paths.tests, expected) &&
    exact(paths.lint, new Set(cell.profile === "oxlint" ? [source] : []))
  );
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
export function editHashes(edits) {
  return edits.map((r) => [r.type, r.module, r.hash]);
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
    ...rows.flatMap((r, i) => checkSession(r, Number(o.steps), cell, i).map((e) => `wt${i}: ${e}`)),
  );
  if (cell.phases.sessions.some((s) => s.code !== 0)) cell.errors.push("session exit");
  const edits = rows.map((rs) => rs.filter((r) => r.kind === "step" && r.type !== "status"));
  cell.editHashes = edits.map(editHashes);
  cell.phases.edits = edits.flat().length;
  return edits.map((rs) => rs.at(-1)?.revision);
}
