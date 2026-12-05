// Throwaway probe (row 017-41, W1). Runs each oxlint child the provider starts,
// with the provider's argv and its `--import` preload, and records wall time,
// user and system CPU and peak RSS from /usr/bin/time. Reads the project only.
//
// usage: node child-cost.mjs <project-root> [--repeat N] [--wrap "<prefix cmd>"]
// The wrap prefix (for example "systemd-run --user --scope -q -p CPUQuota=25%")
// is put in front of the child to emulate starvation without making load.
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { cpus, loadavg, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const here = import.meta.dirname;
const repo = resolve(here, "../../../../../..");
const argv = process.argv.slice(2);
const root = resolve(argv[0] ?? ".");
const repeat = argv.includes("--repeat") ? Number(argv[argv.indexOf("--repeat") + 1]) : 1;
const wrapAt = argv.indexOf("--wrap");
const wrap = wrapAt >= 0 ? argv[wrapAt + 1].split(" ").filter(Boolean) : [];
const only = argv.includes("--only") ? argv[argv.indexOf("--only") + 1].split(",") : null;

// The product's preload source, read from src (Node strips its types).
const { PRELOAD_SOURCE } = await import(join(repo, "src/core/lint/provider/oxlint/preload.ts"));
const dir = mkdtempSync(join(tmpdir(), "squeal-140-"));
const preload = join(dir, "preload.mjs");
writeFileSync(preload, PRELOAD_SOURCE);

const pkgDir = realpathSync(join(root, "node_modules/oxlint"));
const bin = join(pkgDir, "bin/oxlint");
const version = JSON.parse(readFileSync(join(pkgDir, "package.json"), "utf8")).version;
const files = execFileSync("git", ["ls-files"], { cwd: root, encoding: "utf8" })
  .split("\n")
  .filter((p) => /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx)$/.test(p) && p.startsWith("packages/"))
  .sort();
// Deterministic samples: every n-th file, so a part spans packages as a backlog part does.
const pick = (n) => Array.from({ length: n }, (_, i) => files[Math.floor((i * files.length) / n)]);
const sixteen = pick(16);
const one = [sixteen[3]];
// One `--debug files` chunk as the provider builds it: 128 KiB of paths.
const chunk = [];
let bytes = 0;
for (const p of files) {
  if (bytes + Buffer.byteLength(p) + 1 > 128 * 1024) break;
  chunk.push(p);
  bytes += Buffer.byteLength(p) + 1;
}

const kinds = {
  "print-config": ["--print-config", "--threads", "1"],
  "debug-files-16": ["--debug", "files", "--threads", "1", "--", ...sixteen],
  [`debug-files-${chunk.length}`]: ["--debug", "files", "--threads", "1", "--", ...chunk],
  "lint-1": ["--format", "json", "--threads", "1", "--", ...one],
  "lint-16": ["--format", "json", "--threads", "1", "--", ...sixteen],
};

function once(kind, args, observe) {
  const report = join(dir, `report-${kind}-${observe}.json`);
  const cmd = [
    ...wrap,
    "/usr/bin/time",
    "-f",
    "TIME %e %U %S %M",
    process.execPath,
    ...(observe ? ["--import", preload] : []),
    bin,
    ...args,
  ];
  const env = observe
    ? { ...process.env, SQUEAL_OXLINT_OBSERVE: report, SQUEAL_OXLINT_PACKAGE: pkgDir }
    : { ...process.env };
  const load = loadavg()[0];
  const r = spawnSync(cmd[0], cmd.slice(1), { cwd: root, env, encoding: "utf8", timeout: 120_000, maxBuffer: 64e6 });
  const line = (r.stderr.match(/TIME .*/g) ?? []).pop() ?? "";
  const [, wall, user, sys, rssKb] = line.split(" ");
  let reads = null;
  try {
    reads = JSON.parse(readFileSync(report, "utf8")).reads.length;
    rmSync(report);
  } catch {}
  let linted = null;
  try {
    linted = JSON.parse(r.stdout).number_of_files ?? null;
  } catch {}
  return {
    kind,
    observe,
    load1: load,
    exit: r.status,
    wallS: Number(wall),
    cpuS: Number((Number(user) + Number(sys)).toFixed(2)),
    userS: Number(user),
    sysS: Number(sys),
    rssMb: Math.round(Number(rssKb) / 1024),
    reads,
    linted,
  };
}

console.log(
  JSON.stringify({ root, oxlint: version, node: process.version, cpus: cpus().length, wrap, files: files.length, chunk: chunk.length, sixteen }),
);
for (let i = 0; i < repeat; i++) {
  for (const [kind, args] of Object.entries(kinds)) {
    if (only && !only.includes(kind.replace(/-\d+$/, "")) && !only.includes(kind)) continue;
    for (const observe of [false, true]) console.log(JSON.stringify(once(kind, args, observe)));
  }
}
rmSync(dir, { recursive: true, force: true });
