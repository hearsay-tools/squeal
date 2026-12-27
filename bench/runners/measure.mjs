// The measured leg (`run.sh --measure`): how fast one Squeal catches up, and how
// long its hooks take while it is idle and while tests run. No hook is called
// while catch-up is timed, except the one that follows a tool call.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { put } from "./project.mjs";
import { now, sleep } from "./side.mjs";

const CALLS = 120;
const SWITCHES = 3;
const GAP_MS = 100;
const SESSIONS = 20;

export async function measure(leg) {
  const { side, plan, runner, files, first, second, git, step, until, allPass } = leg;
  const runAll = () =>
    side.squeal(["run", "--all", "--wait", "600000"], { cwd: first, ms: 660_000 });
  /** Test files that run, wait and pass now, or null without an answer. */
  async function load() {
    const { json } = await side.status(first);
    if (!json?.testFileCounts) return null;
    const { running = 0, queued = 0 } = json.testFilesByPhase ?? {};
    const failing = new Set((json.knownFailures ?? []).map(({ check }) => check.testPath)).size;
    return { running, queued, failing, ...json.testFileCounts };
  }

  /**
   * Test files that the runs of the measured worktree have named so far, each
   * run counted for itself. Read between the timed parts only.
   */
  function named() {
    try {
      const db = new DatabaseSync(join(first, ".git/squeal/store.sqlite"), { readOnly: true });
      try {
        const sum =
          "SELECT coalesce(sum(json_array_length(r.test_files)), 0) AS n FROM runs r JOIN worktrees w ON w.id = r.worktree_id WHERE w.root = ?";
        return db.prepare(sum).get(first).n;
      } finally {
        db.close();
      }
    } catch {
      return null;
    }
  }

  /** Asks for every result and times it from `began` until each file passes. */
  async function catchUp(title, began, count) {
    const all = await runAll();
    const asked = now() - began;
    const ready = await until(first, allPass, 600_000, 50);
    const ms = ready.ok ? now() - began : null;
    const before = ran;
    ran = named();
    step(title, {
      ...ready,
      ms,
      ran: ran === null || before === null ? null : ran - before,
      count,
      verdictMs: asked,
      exit: all.code,
      text: all.text.slice(0, 300),
    });
    return ready.ok;
  }

  let ran = 0;
  const began = now();
  await side.start(first);
  await side.squeal(["start"], { cwd: first });
  if (!(await catchUp("first full pass", began, files))) return;

  // Each branch is made in the second worktree, where no Squeal runs, so the
  // measured one sees its files change at once and has never seen them.
  for (let n = 1; n <= SWITCHES; n++) {
    git(second, "checkout", "-qb", `other${n}`, "main");
    const changed = Array.from({ length: files }, (_, i) => i).filter((i) => i % 10 < 3);
    for (const i of changed) put(second, plan.modulePath(i), plan.moduleText(i, false, n * 1000));
    git(second, "commit", "-qam", `other${n}`);
    git(second, "checkout", "-q", "two");
    await sleep(3000);
    const at = now();
    git(first, "checkout", "-q", `other${n}`);
    await side.toolCall("Bash", "x", first);
    if (!(await catchUp(`branch switch ${n}`, at, changed.length))) return;
  }

  const read = plan.modulePath(5);
  /** One call of each hook around a Read, as Claude Code makes them. */
  async function pair() {
    await sleep(GAP_MS);
    await side.preTool("Read", read, first);
    await sleep(GAP_MS);
    await side.toolCall("Read", read, first);
  }

  /** Two pairs between two looks at the state, which must both fit the phase. */
  async function sample(phase, fits) {
    const before = await load();
    const from = side.hooks.length;
    for (let i = 0; i < 2; i++) await pair();
    const after = await load();
    if (!before || !after || !fits(before) || !fits(after)) return 0;
    for (const call of side.hooks.slice(from)) call.phase = phase;
    return 2;
  }

  await sleep(3000);
  const quiet = (l) => l.running + l.queued + l.pending === 0;
  let calls = 0;
  const idleFrom = now();
  while (calls < CALLS && now() - idleFrom < 300_000) calls += await sample("idle", quiet);
  step("hooks while idle", { ok: calls >= CALLS, calls });

  // A new version of the shared module makes every test file run again.
  const cores = [
    ...(runner === "pytest" ? [] : ["src/core.js"]),
    ...(runner === "pytest" || runner === "mixed" ? ["py/app/core.py"] : []),
  ].map((path) => ({ path, text: readFileSync(join(first, path), "utf8") }));
  const line = (path, n) => (path.endsWith(".py") ? `W = ${n}\n` : `globalThis.W = ${n};\n`);
  let busy = 0;
  let rounds = 0;
  const busyFrom = now();
  while (busy < CALLS && now() - busyFrom < 900_000) {
    rounds++;
    for (const { path, text } of cores) put(first, path, text + line(path, rounds));
    await side.toolCall("Edit", cores[0].path, first);
    let ended = false;
    const run = runAll().finally(() => (ended = true));
    while (!ended && busy < CALLS) busy += await sample("running", (l) => l.running > 0);
    await run;
  }
  const settled = await until(first, allPass, 300_000);
  step("hooks while tests run", { ok: busy >= CALLS, calls: busy, rounds, after: settled });

  // The passes above count for nothing if this Squeal does not see a break.
  await leg.breakAndFix("edit", first, 6);
  if (runner === "mixed") await leg.breakAndFix("edit", first, 17);

  // Last, because each new session is told again what the ones before it know.
  await until(first, allPass, 300_000);
  for (let i = 0; i < SESSIONS; i++) {
    await sleep(GAP_MS);
    side.sessions.delete(first);
    side.phase = "new session";
    await side.start(first);
    side.phase = null;
  }
}
