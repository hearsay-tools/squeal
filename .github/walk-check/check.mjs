// Row 032-1082, throwaway: a real project in three worktrees. The second walks each file as well and compares.
// node check.mjs <build dir> <project> <install command> <out dir>
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, readlinkSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { idOf } from "../../bench/evidence.mjs";
const [build, project, install, out] = process.argv.slice(2);
const work = "/tmp/wc", bin = join(build, "squeal");
const env = { HOME: join(work, "home"), PATH: process.env.PATH, XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1", SQUEAL_RUNNER_HOST: join(build, "plugin/dist/cli/squeal.mjs") };
for (const d of [out, env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true, mode: 0o700 });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const run = (cmd, args, cwd, more = {}, may = false) => { const r = spawnSync(cmd, args, { cwd, env: { ...env, ...more }, encoding: "utf8", maxBuffer: 1 << 28 }); if (r.status !== 0 && !may) throw Error(`${cmd} ${args.join(" ")}: ${r.status} ${r.stdout?.slice(-1500)} ${r.stderr?.slice(-1500)}`); return r; };
const store = join(project, ".git/squeal");
const rows = [];
const say = (row) => { rows.push(row); console.log(JSON.stringify(row)); writeFileSync(join(out, "rows.json"), JSON.stringify(rows, null, 1)); };
const log = (root) => { try { return readFileSync(join(store, "logs", `daemon-${idOf(root)}.log`), "utf8").split("\n").filter((l) => /walk/.test(l)); } catch { return []; } };
const cpu = () => { let ns = 0; for (const p of readdirSync("/proc")) try { if (/^\d+$/.test(p) && readlinkSync(`/proc/${p}/exe`) === bin) for (const t of readdirSync(`/proc/${p}/task`)) ns += Number(readFileSync(`/proc/${p}/task/${t}/schedstat`, "utf8").split(" ")[0]); } catch {} return +(ns / 1e9).toFixed(2); };
async function start(root, what, until, more = {}) {
  const t = performance.now(), c = cpu();
  run(bin, ["start"], root, more);
  let status = "";
  for (let i = 0; performance.now() - t < 15 * 60_000; i++) {
    if (log(root).some((l) => l.includes(until))) break;
    if (i % 40 === 39) { status = run(bin, ["status"], root, more, true).stdout; if (/shared walk of/.test(status)) break; }
    await sleep(250);
  }
  const seconds = +((performance.now() - t) / 1000).toFixed(1);
  status = run(bin, ["status"], root, more, true).stdout;
  say({ what, seconds, daemonCpu: +(cpu() - c).toFixed(2), log: log(root), status: status.slice(0, 900) });
}
const tree = (name, more) => { const root = join(work, name); run("git", ["worktree", "add", "-q", "-b", name, root], project); run("sh", ["-c", install], root); return root; };
await start(project, "first, stores", "stored for other worktrees");
const folder = join(store, "walks");
for (const f of existsSync(folder) ? readdirSync(folder) : []) say({ what: "file", name: f, bytes: statSync(join(folder, f)).size });
run(bin, ["stop"], project, {}, true);
const checked = tree("checked");
await start(checked, "second, walks each file and compares", "made here in all", { SQUEAL_CHECK_WALKS: "1" });
run(bin, ["stop"], checked, {}, true);
const plain = tree("plain");
await start(plain, "third, takes over", "made here in all");
run(bin, ["stop"], plain, {}, true);
await sleep(1000);
run(bin, ["stop"], project, {}, true);
