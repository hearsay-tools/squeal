import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { blob, checkEvidence, evidence, idOf, lintRows, read, visibility } from "./evidence.mjs";
import { sleep, waitForQuiet } from "./lib.mjs";

// Observation bounds, not daemon internals. Poll all started roots together,
// including the cold owner while its checkpoint process is still running.
export function observe({ cell, dir, roots, now }) {
  const active = roots.slice(0, cell.startup.length);
  if (!active.length) return;
  const begin = now();
  try {
    const rows = visibility(dir, active);
    for (const [i, row] of rows.entries()) {
      const s = cell.startup[i];
      const interval = [s.lastPoll ?? s.spawn, now()];
      if (row.inventory) s.publication ??= interval;
      if (row.current) s.firstResult ??= interval;
      s.lastPoll = begin;
    }
  } catch (error) {
    cell.pollError = String(error);
  }
}
function counted(code) {
  const c = code?.coverage;
  return (
    code?.files &&
    code.pending === 0 &&
    code.unknown === 0 &&
    !code.uncountable &&
    c?.waitingForRuns === 0 &&
    c.waitingForRecords === 0 &&
    !c.waitingForImports?.files
  );
}
function settled(s, cell) {
  const f = s.testFileCounts;
  if (
    (cell.backend !== "rust" && s.daemon?.state !== "alive") ||
    s.testFilesListed !== true ||
    f?.current !== cell.files ||
    f.pending ||
    f.stale ||
    f.unknown
  )
    return false;
  if (!counted(s.code) || s.counts?.pending !== 0) return false;
  return cell.profile !== "oxlint" || lintReady(s.lint, cell);
}
function lintReady(l, cell) {
  return (
    l?.files === cell.files * (cell.functions ? 2 : 1) + 1 &&
    l.pending === 0 &&
    l.unknown === 0 &&
    l.failing === 0 &&
    l.stale === 0
  );
}
export async function settle(ctx, i, wait = sleep, signal) {
  const { cell, roots, bridge, now } = ctx;
  const start = cell.startup[i];
  const deadline = now() + (ctx.limits?.settleMs ?? 300000);
  let poll;
  if (cell.backend === "rust") {
    start.statsBusy = 0;
    poll = { signal, remaining: () => deadline - now(), busy: () => start.statsBusy++ };
  }
  do {
    signal?.throwIfAborted();
    const { code, status } = await bridge.status(roots[i], poll);
    start.status = {
      code,
      revision: status.revision,
      files: status.testFileCounts,
      codeFiles: status.code?.files,
      coverage: status.code?.coverage,
      lint: status.lint,
    };
    if (code === 0 && settled(status, cell)) {
      const at = now();
      if (poll && at >= deadline) break;
      start.settled = at;
      if (!start.publication || !start.firstResult) observe(ctx);
      if (!start.publication || !start.firstResult)
        throw Error(`missing inventory/result: ${cell.pollError}`);
      return status.revision;
    }
    if (poll && now() >= deadline) break;
    await wait(1000);
  } while (now() < deadline);
  throw Error(`baseline timeout wt${i}: ${JSON.stringify(start.status)}`);
}
export function verified(ctx, revisions, warm) {
  const { roots, dir, cell } = ctx;
  return roots.map((root, i) => {
    const proof = evidence(dir, root, cell, revisions[i]);
    const errors = checkEvidence(proof, cell, warm && i > 0);
    if (errors.length) throw Error(`wt${i}: ${errors.join(", ")}`);
    return proof;
  });
}
export async function quiet({ meter, cell, now, limits }) {
  const q = await waitForQuiet(meter.cpu, limits && { timeoutMs: limits.quietMs });
  if (!q.settled) throw Error(`clone not quiet: ${q.lastPct}%`);
  for (const s of cell.startup) s.quiet ??= now();
  return q;
}
export async function startRoot(ctx, i) {
  const { cell, bridge, roots, now } = ctx;
  const s = { spawn: now() };
  cell.startup.push(s);
  const result = await bridge.start(roots[i], () => {
    s.ready = now();
  });
  s.returned = now();
  if (result.code !== 0) throw Error(`start wt${i}: ${JSON.stringify(result)}`);
  return result;
}
// Both runAll timers stop at the test verdict. Coverage can land later.
export async function checkpoint(ctx, wait) {
  const { cell, bridge, now } = ctx;
  const { phases } = cell;
  phases.runAll = await bridge.full(ctx.limits?.runMs);
  if (phases.runAll.code !== 0) throw Error(JSON.stringify(phases.runAll));
  const begin = now();
  await settle(ctx, 0, wait);
  const main = cell.startup[0];
  phases.analysisSettleMs = main.settled - begin;
  phases.baselineSettledMs = main.settled - main.spawn;
}
export async function settlePeers(ctx) {
  const { cell, roots } = ctx;
  const group = cell.backend === "rust" ? new AbortController() : null;
  try {
    return await Promise.all(
      roots.map((_, i) =>
        i ? settle(ctx, i, sleep, group?.signal) : cell.startup[0].status.revision,
      ),
    );
  } finally {
    // A peer failed: do not leave a passive read running into shutdown.
    group?.abort();
  }
}
export async function startup(ctx) {
  const { cell, bridge, roots, meter } = ctx;
  cell.startup = [];
  const poll = setInterval(() => observe(ctx), 200);
  try {
    cell.phases.startMain = await startRoot(ctx, 0);
    await checkpoint(ctx);
    await quiet(ctx);
    cell.phases.startOthers = [];
    for (let i = 1; i < roots.length; i++) cell.phases.startOthers.push(await startRoot(ctx, i));
    const revisions = await settlePeers(ctx);
    clearInterval(poll);
    if (roots.length > 1) await quiet(ctx);
    cell.joinStats = await bridge.stats();
    meter.sample();
    const owners = meter.alive().filter((p) => p.type === "daemon");
    if (
      owners.length !== (cell.joinStats ? 1 : roots.length) ||
      (cell.joinStats && cell.joinStats.pid !== owners[0].pid)
    )
      throw Error("daemon identity mismatch");
    cell.owners = owners;
    if (cell.joinStats) checkHosts(meter, cell.joinStats);
    cell.baseline = verified(ctx, revisions, true);
    for (const peer of cell.baseline.slice(1)) {
      if (peer.keysHash !== cell.baseline[0].keysHash) throw Error("peer key mismatch");
      if (!cell.joinStats) continue;
      const trace = cell.joinStats.roots.find((r) => r.worktree === peer.id)?.trace;
      if (trace?.inheritedFiles !== cell.files || trace.executedFiles !== 0)
        throw Error(`peer did not inherit ${cell.files}/${cell.files}`);
    }
  } finally {
    clearInterval(poll);
  }
  if (cell.profile === "oxlint") {
    cell.preflight = await preflight(ctx);
    const { code, status } = await bridge.status(roots[0]);
    if (code !== 0 || !settled(status, cell)) throw Error("preflight did not recover");
  }
  cell.phases.storeQuiet = await quiet(ctx);
}
// Do not take a PID from stats on faith. It must also appear as a descendant
// of this clone. Record an exited transient as a gap, never reassign its PID.
export function checkHosts(meter, stats) {
  for (const entry of stats.roots) {
    entry.sampledHosts = entry.hostPids.map((pid) => {
      const p = meter.alive().find((p) => p.pid === pid);
      if (!p) {
        meter.missingHost(pid);
        return { pid, startTicks: null };
      }
      if (p.type !== "child") throw Error(`host PID not owned: ${pid}`);
      return { pid, startTicks: p.startTicks };
    });
  }
}
async function preflight({ roots, dir, bridge, now, cell }) {
  const begin = now();
  const root = roots[0],
    file = "src/m24.ts",
    path = join(root, file),
    original = readFileSync(path);
  async function probe(bytes, outcome) {
    writeFileSync(path, bytes);
    const deadline = now() + 60000;
    do {
      const lint = read(dir, "lint", (db) => lintRows(db, idOf(root))).find((r) => r.path === file);
      if (lint?.blob === blob(bytes) && lint.outcome === outcome) {
        if (outcome === "fail" && !lint.findings.includes("no-debugger"))
          throw Error(`wrong failure ${lint.findings}`);
        return lint;
      }
      await sleep(250);
    } while (now() < deadline);
    throw Error(`Oxlint ${outcome} not observed`);
  }
  const failure = await probe(Buffer.concat([original, Buffer.from("debugger;\n")]), "fail");
  const recovery = await probe(original, "pass");
  if (recovery.revision <= failure.revision) throw Error("stale lint recovery");
  // The test key may still be settling after the lint state turned green.
  const deadline = now() + 60000;
  while (now() < deadline) {
    const { status } = await bridge.status(root);
    if (settled(status, cell)) break;
    await sleep(500);
  }
  return { begin, end: now(), failure, recovery };
}
