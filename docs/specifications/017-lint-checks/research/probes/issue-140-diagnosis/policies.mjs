// Throwaway probe (row 017-41, W1). Three guard policies around one oxlint
// child, each a copy of `spawn.ts:runInGroup` with one change, run against
// five cases. Never ships; the shapes only measure what each policy decides.
//
//   current  wall timer 5 s, kill on fire (spawn.ts as released)
//   exited-first  the same 5 s timer; on fire, a child that already exited is not killed
//   cpu      CPU time of the process group >= 5 s kills; wall ceiling 60 s;
//            a check that fires late first looks whether the child exited
//   scaled   wall 5 s x max(1, load1/cores) + 250 ms per file, with the same
//            exited-first check
//
// Cases: normal (1 file, project's real JS plugin), blocked (normal with the
// parent's main thread asleep 0.1..5.3 s), starved (16 files under a 10 %
// CPU quota), spin (a plugin that loops), sleep (a plugin that blocks
// without CPU). spin runs under a 10 % quota so the host gives it at
// most a tenth of a core.
//
// usage: node policies.mjs <project-root-with-oxlint> [case,...] [policy,...]
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { cpus, loadavg, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync } from "node:child_process";

const [rootArg, casesArg, policiesArg] = process.argv.slice(2);
const project = resolve(rootArg);
const oxDir = realpathSync(join(project, "node_modules/oxlint"));
const bin = join(oxDir, "bin/oxlint");
const TICK = 100; // USER_HZ on Linux

/** User + system CPU seconds of every live process in group `pgid`; `exited` when the leader is a zombie or gone. */
function groupCpu(pgid) {
  let ticks = 0;
  let exited = true;
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue;
    let stat;
    try {
      stat = readFileSync(`/proc/${entry}/stat`, "utf8");
    } catch {
      continue;
    }
    const f = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
    // f[0] state, f[2] pgrp, f[11] utime, f[12] stime
    if (Number(f[2]) !== pgid) continue;
    ticks += Number(f[11]) + Number(f[12]);
    if (Number(entry) === pgid && f[0] !== "Z") exited = false;
  }
  return { cpuS: ticks / TICK, exited };
}

function killGroup(pid) {
  try {
    process.kill(-pid, "SIGKILL");
  } catch {}
}

function guarded(command, args, { cwd, env, policy, files }) {
  return new Promise((done) => {
    const t0 = performance.now();
    const child = spawn(command, args, { cwd, env, detached: true, stdio: ["ignore", "pipe", "pipe"] });
    const pid = child.pid;
    const out = [];
    const err = [];
    child.stdout.on("data", (c) => out.push(c));
    child.stderr.on("data", (c) => err.push(c));
    let verdict = null;
    let timer;
    let lastCpu = 0;
    const end = (why) => {
      verdict = why;
      killGroup(pid);
    };
    if (policy === "current") {
      timer = setTimeout(() => end("wall 5 s"), 5_000);
    } else if (policy === "exited-first") {
      timer = setTimeout(() => {
        if (!groupCpu(pid).exited) end("wall 5 s");
      }, 5_000);
    } else if (policy === "cpu") {
      const check = () => {
        const { cpuS, exited } = groupCpu(pid);
        if (exited) return; // the exit is on its way: `close` decides
        lastCpu = cpuS;
        if (cpuS >= 5) return end("cpu 5 s");
        if (performance.now() - t0 >= 60_000) return end("wall ceiling 60 s");
        timer = setTimeout(check, 250);
      };
      timer = setTimeout(check, 250);
    } else if (policy === "scaled") {
      const guardMs = 5_000 * Math.max(1, loadavg()[0] / cpus().length) + 250 * files;
      const fire = () => {
        if (groupCpu(pid).exited) return;
        end(`wall ${(guardMs / 1000).toFixed(1)} s`);
      };
      timer = setTimeout(fire, guardMs);
    }
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      killGroup(pid);
      done({
        ms: Math.round(performance.now() - t0),
        code,
        signal,
        timedOut: verdict !== null,
        verdict,
        cpuAtVerdict: verdict === null ? null : Number(lastCpu.toFixed(2)),
        stdout: Buffer.concat(out).toString(),
        stderr: Buffer.concat(err).toString(),
      });
    });
  });
}

// A fixture project for the stall plugins, oxlint linked from the project.
const fixture = mkdtempSync(join(tmpdir(), "squeal-140-stall-"));
mkdirSync(join(fixture, "node_modules"));
mkdirSync(join(fixture, ".git"));
symlinkSync(oxDir, join(fixture, "node_modules/oxlint"));
writeFileSync(join(fixture, "a.js"), "export const a = 1;\n");
for (const [name, body] of [
  ["spin", "for (;;) {}"],
  ["sleep", "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0);"],
]) {
  writeFileSync(
    join(fixture, `${name}.mjs`),
    `export default { meta: { name: "p" }, rules: { r: { create() { ${body} return {}; } } } };\n`,
  );
}
const stallConfig = (name) =>
  JSON.stringify({ plugins: [], categories: { correctness: "off" }, jsPlugins: [`./${name}.mjs`], rules: { "p/r": "error" } });

const realFiles = execFileSync("git", ["ls-files", "packages/cezar/src/core/*.ts"], { cwd: project, encoding: "utf8" })
  .split("\n")
  .filter(Boolean);
const lintArgs = (paths) => ["--format", "json", "--threads", "1", "--", ...paths];
const quota = (pct) => ["systemd-run", "--user", "--scope", "-q", "-p", `CPUQuota=${pct}%`];

const cases = {
  normal: { cwd: project, cmd: [process.execPath, bin, ...lintArgs(realFiles.slice(0, 1))], files: 1 },
  blocked: { cwd: project, cmd: [process.execPath, bin, ...lintArgs(realFiles.slice(0, 1))], files: 1, block: [100, 5200] },
  starved: { cwd: project, cmd: [...quota(10), process.execPath, bin, ...lintArgs(realFiles.slice(0, 16))], files: 16 },
  spin: { cwd: fixture, config: "spin", cmd: [...quota(10), process.execPath, bin, ...lintArgs(["a.js"])], files: 1 },
  sleep: { cwd: fixture, config: "sleep", cmd: [process.execPath, bin, ...lintArgs(["a.js"])], files: 1 },
};
const policies = (policiesArg ?? "current,exited-first,cpu,scaled").split(",");
const sleepMs = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

for (const name of (casesArg ?? Object.keys(cases).join(",")).split(",")) {
  const c = cases[name];
  if (c.config) writeFileSync(join(fixture, ".oxlintrc.json"), stallConfig(c.config));
  for (const policy of policies) {
    const load1 = loadavg()[0];
    const pending = guarded(c.cmd[0], c.cmd.slice(1), { cwd: c.cwd, env: process.env, policy, files: c.files });
    if (c.block) {
      await new Promise((r) => setTimeout(r, c.block[0]));
      sleepMs(c.block[1]);
    }
    const r = await pending;
    let linted = null;
    try {
      linted = JSON.parse(r.stdout).number_of_files;
    } catch {}
    console.log(
      JSON.stringify({ case: name, policy, load1, ms: r.ms, timedOut: r.timedOut, verdict: r.verdict, cpuAtVerdict: r.cpuAtVerdict, code: r.code, signal: r.signal, linted }),
    );
  }
}
rmSync(fixture, { recursive: true, force: true });
