import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { driver } from "./bridge.mjs";
import { idOf, integrity, read, stores } from "./evidence.mjs";
import { background, readDaemonLogs, sleep, timed, timedPeak } from "./lib.mjs";
import { sessions } from "./paired-sessions.mjs";
import { startup, verified } from "./paired-start.mjs";
import { endStores, monitor, summarizeMemory } from "./processes.mjs";
import { makeUsed, measureUsed } from "./used-cell.mjs";
import { USED_CASES } from "./used-project.mjs";

function checkWriters(cell) {
  for (const name of ["main", "code", "lint"]) {
    const w = cell.preStop?.writers?.[name];
    if (
      w?.failures !== 0 ||
      w.ambiguous !== 0 ||
      w.maintenanceErrors !== 0 ||
      ![
        "committedChanges",
        "busyAttempts",
        "busyUs",
        "waitUs",
        "maxHoldUs",
        "writeHoldsOver250ms",
        "writeMaxHoldUs",
        "holdsOver250ms",
        "checkpointBusy",
      ].every((k) => Number.isFinite(w[k]))
    )
      cell.errors.push(`${name} writer failure or incomplete telemetry`);
  }
}
async function close(ctx) {
  const { bridge, roots, cell, meter, scope, dir, o } = ctx;
  try {
    cell.preStop = await bridge.stats();
  } finally {
    cell.shutdown = await bridge.stop(roots);
  }
  if (cell.shutdown.some((r) => r.code !== 0)) throw Error("stop failure");
  if (o.backend === "rust") {
    checkWriters(cell);
  } else {
    // A daemon may still be flushing its final relay after stop returned.
    for (let i = 0; i < 200 && meter.alive().some((p) => p.type === "daemon"); i++)
      await sleep(100);
    if (meter.alive().some((p) => p.type === "daemon")) throw Error("daemon did not exit");
    endStores(scope);
  }
  for (let i = 0; i < 200; i++) {
    meter.sample();
    if (!meter.alive().some((p) => p.type !== "foreground")) break;
    await sleep(100);
  }
  if (meter.alive().some((p) => p.type !== "foreground"))
    throw Error("owner or child did not exit");
  if (o.backend === "ts") {
    cell.logs = readDaemonLogs(join(dir, "logs"), join(o.out, "logs"));
    const sp = cell.logs.storeProcess;
    if (sp.failed || sp.failedLines || sp.relay.failed) cell.errors.push("lost store writes");
  }
  cell.closed = true;
}
function offline(ctx) {
  const { cell, dir, work, scope } = ctx;
  const normal = join(scope.common, "squeal");
  const source = join(work, "closed");
  renameSync(dir, source);
  mkdirSync(normal);
  cell.integrity = {};
  for (const name of stores) {
    const file = `${name}.sqlite`;
    // A default TS policy may never open the disabled lint store.
    if (!existsSync(join(source, file)) && name === "lint" && cell.profile === "default") {
      cell.integrity[name] = { disabled: true };
      continue;
    }
    for (const ext of ["", "-wal"])
      if (existsSync(join(source, file + ext)))
        // A used store is too large to keep twice.
        (cell.used ? renameSync : copyFileSync)(join(source, file + ext), join(normal, file + ext));
    cell.integrity[name] = read(normal, name, integrity);
    if (!cell.integrity[name].ok) cell.errors.push(`${name} integrity`);
  }
  return normal;
}
export async function offlineImpact(ctx, revisions, invoke = timedPeak) {
  const { o, roots, cell, env } = ctx;
  if (!cell.closed) throw Error("store not closed");
  const normal = offline(ctx);
  if (!revisions) return;
  cell.final = verified({ ...ctx, dir: normal }, revisions, false);
  const cmd = o.backend === "rust" ? o["squeal-bin"] : join(o.plugin, "bin/squeal");
  const result = await invoke(cmd, ["impact", "--json"], { env, cwd: roots[0] });
  const { stdout, ...timing } = result;
  writeFileSync(join(o.out, "impact.json"), stdout);
  cell.phases.impact = { ...timing, command: "impact" };
  const report = JSON.parse(stdout);
  if (
    result.code !== 0 ||
    report.available === false ||
    report.suite?.testFiles !== cell.files ||
    !report.files?.length ||
    !report.testFiles?.length ||
    report.coverage !== "on" ||
    // With records lost, older ones of the same files are shown beside the current ones.
    !(
      report.coverageSource === "current" ||
      (cell.lostCoverage && report.coverageSource === "mixed")
    )
  )
    throw Error("impact unavailable, stale or incomplete");
  cell.phases.impact.files = report.suite.testFiles;
}
/**
 * What a late answer is explained from: the daemon's log, and with six worktrees the closed
 * stores. After the stop, so the copy costs the measurement nothing.
 */
function keep({ o, cell, dir }) {
  // The TS leg's logs are copied when they are read.
  if (o.backend === "rust" && existsSync(join(dir, "logs")))
    cpSync(join(dir, "logs"), join(o.out, "logs"), { recursive: true });
  if (cell.worktrees < 6) return;
  mkdirSync(join(o.out, "stores"));
  for (const file of readdirSync(dir).filter((f) => /\.sqlite(-wal|-shm)?$/.test(f)))
    copyFileSync(join(dir, file), join(o.out, "stores", file));
}
async function measure(ctx) {
  const { o, roots, env, cell, meter } = ctx;
  if (o["make-used"]) return makeUsed(ctx, o["make-used"], o.used, !o["no-odd-names"]);
  if (o.used) return measureUsed({ ...ctx, close, offlineImpact });
  if (roots.length === 1) {
    const r = await timed(join(roots[0], "node_modules/.bin/vitest"), ["run"], {
      env,
      cwd: roots[0],
      timeoutMs: 1800000,
    });
    cell.phases.plainVitest = { code: r.code, ms: r.ms };
    if (r.code !== 0) throw Error(`plain vitest ${r.stderr}`);
  }
  const sampler = setInterval(meter.sample, 100);
  let revisions;
  try {
    await startup(ctx);
    const offset = meter.samples.length;
    const start = meter.cpu();
    await sleep(Number(o.idle));
    cell.idle = summarizeMemory(meter.samples.slice(offset), roots.length);
    cell.idle.cpuPct = ((meter.cpu() - start) * 100000) / Number(o.idle);
    cell.before = await ctx.bridge.stats();
    revisions = await sessions(ctx);
    // A named test wait need not wait for the coverage mapper. Do not refresh
    // or start another checkpoint. Check immutable bytes again after shutdown.
    const deadline = ctx.now() + 120000;
    for (;;) {
      try {
        verified(ctx, revisions, false);
        break;
      } catch (error) {
        if (ctx.now() >= deadline) {
          cell.errors.push(error.message);
          break;
        }
      }
      await sleep(2000);
    }
    const scored = meter.samples.filter(
      (s) => !cell.preflight || s.at < cell.preflight.begin || s.at > cell.preflight.end,
    );
    cell.peak = summarizeMemory(scored, roots.length, true);
    cell.foregroundPeak = summarizeMemory(
      scored.map((s) => ({ clone: s.byRole.foreground })),
      1,
      true,
    );
  } catch (e) {
    cell.errors.push(e.stack);
  } finally {
    try {
      await close(ctx);
    } finally {
      clearInterval(sampler);
    }
  }
  keep(ctx);
  await offlineImpact(ctx, revisions);
}
export async function pairedCell(o, cell, roots, work, env) {
  const common = join(roots[0], ".git");
  const scope = {
    common,
    roots,
    node: process.execPath,
    bundle: join(o.plugin, "dist/cli/squeal.mjs"),
    bin: o.backend === "rust" ? o["squeal-bin"] : null,
    session: join(import.meta.dirname, "session.mjs"),
  };
  const dir = join(common, "squeal");
  // The archived Rust source has no plugin beside target/release.
  if (scope.bin) env = { ...env, SQUEAL_RUNNER_HOST: scope.bundle };
  const origin = process.hrtime.bigint();
  const now = () => Number(process.hrtime.bigint() - origin) / 1e6;
  const meter = monitor(scope, now);
  Object.assign(cell, {
    format: "squeal-pair/1",
    profile: o.profile,
    backend: o.backend,
    cli: scope.bin ? "squeal" : "bin/squeal",
    errors: [],
    clone: idOf(common),
    cases: o.used ? USED_CASES : cell.name.startsWith("scale-real") ? 10 : 6,
    functions: cell.name.startsWith("scale-real") ? 30 : 0,
  });
  const load = background(process.execPath, [join(import.meta.dirname, "load.mjs"), o.load], {
    env,
  });
  scope.load = load.pid;
  try {
    await sleep(5000);
    await measure({
      cell,
      roots,
      work,
      env,
      scope,
      dir,
      meter,
      now,
      origin,
      o,
      bridge: driver(o, roots[0], env),
    });
  } catch (error) {
    cell.errors.push(error.stack);
  } finally {
    load.kill("SIGTERM");
    writeFileSync(
      join(o.out, "samples.json"),
      JSON.stringify({
        intervalMs: cell.sampleMs ?? 100,
        processes: [...meter.lifetime.values()],
        samples: meter.samples,
      }),
    );
    writeFileSync(join(o.out, "cell.json"), JSON.stringify(cell, null, 2));
    // A used leg is over whatever failed, and the next one needs the same path.
    if (cell.closed || o.used) rmSync(work, { force: true, recursive: true });
  }
  if (cell.errors.length) throw Error(cell.errors.join("; "));
}
