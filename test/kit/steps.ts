import { existsSync, rmSync, statSync, utimesSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { RunReport } from "../../src/core/types/runner.js";
import type { Edit, Run } from "./facts.js";
import type { FixtureFiles } from "./files.js";
import { MARKER_WAIT_MS, type Operation, TIMEOUT_MS } from "./fixture.js";
import type { OpenWorktree } from "./worktrees.js";

interface Stage {
  files: FixtureFiles;
  dir: string;
  tests: readonly { path: string }[];
  opened: OpenWorktree;
  note: (text: string) => void;
}
const delay = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** Wait for the marker before aborting. An already ended run cut nothing. */
async function cutAt(marker: string, ended: () => boolean, abort: () => void) {
  for (const end = Date.now() + MARKER_WAIT_MS; Date.now() < end; await delay(20)) {
    if (ended()) return "ended";
    if (existsSync(marker)) {
      abort();
      return "cut";
    }
  }
  abort();
  return "waited";
}

function fileFacts(report: RunReport, file: TestFileRef) {
  const same = (ref: TestFileRef) => ref.project === file.project && ref.path === file.path;
  return {
    path: file.path,
    completed: report.completedFiles.some(same),
    fileError: report.fileErrors.some((e) => same(e.testFile)),
    results: report.results
      .filter(
        ({ check }) =>
          check.kind === "test" && check.project === file.project && check.testPath === file.path,
      )
      .map(({ check, outcome }) => ({ fullName: check.fullName, outcome })),
    observed: (report.observed ?? []).filter((o) => same(o.testFile)).flatMap((o) => o.paths),
  };
}

async function run(
  stage: Stage,
  op: Extract<Operation, { kind: "run" }>,
  files: TestFileRef[],
): Promise<Run> {
  const { opened } = stage;
  const { at, kind, tree } = op;
  const options = {
    runId: `run-${at}`,
    logDir: join(stage.dir, "logs", `run-${at}`),
    timeoutMs: TIMEOUT_MS,
  };
  let report: RunReport;
  let cut: Run["cut"] = null;
  if (!op.cut) {
    report = await opened.record(files, () => opened.adapter.run(files, options));
  } else {
    const marker = stage.files.at(op.cut.marker);
    rmSync(marker, { force: true });
    const signal = new AbortController();
    const stop = new AbortController();
    let ended = false;
    const by = op.cut.cause;
    const running = opened
      .record(files, () =>
        opened.adapter.run(files, { ...options, signal: signal.signal, stop: stop.signal }),
      )
      .finally(() => {
        ended = true;
      });
    const wait = await cutAt(
      marker,
      () => ended,
      () => {
        if (by === "stop") stop.abort(by);
        signal.abort(by);
      },
    );
    report = await running;
    cut = { wait, signal: signal.signal.aborted ? by : null, stop: stop.signal.aborted };
  }
  if (report.failure !== null) stage.note(`step ${at} failure: ${report.failure}`);
  return {
    at,
    tree,
    kind,
    cut,
    end: report.end,
    files: files.map((file) => fileFacts(report, file)),
  };
}

/** Include the core's startup additions, not just what the adapter sees. */
function lists(
  opened: OpenWorktree,
  environment: { project: string; files: readonly string[] },
  path: string,
) {
  return (
    environment.files.includes(path) || opened.environmentFiles(environment.project).includes(path)
  );
}

function apply(files: FixtureFiles, op: Extract<Operation, { kind: "edit" }>) {
  const {
    at,
    write: { path, text, remove, beside },
  } = op;
  const file = files.at(path);
  const before = existsSync(file) ? statSync(file) : null;
  files.put(path, text);
  for (const old of remove) files.remove(old);
  for (const [name, value] of Object.entries(beside)) files.put(name, value);
  if (op.sameStat) {
    if (before === null || statSync(file).size !== before.size)
      throw new Error(`step ${at} edit ${path} changes the size it is to keep`);
    utimesSync(file, before.atime, before.mtime);
  }
  return before === null ? "add" : "change";
}

async function edit(
  stage: Stage,
  op: Extract<Operation, { kind: "edit" }>,
  ref: (test: { path: string }) => TestFileRef,
): Promise<Edit> {
  const { files, opened } = stage;
  const { adapter } = opened;
  const {
    at,
    tree,
    kind,
    write: { path },
  } = op;
  const change = apply(files, op);
  // In-tree edits are revisions. External installs only reach the adapter through recheck.
  const prior = JSON.stringify(await adapter.environment());
  const inside = !isAbsolute(path);
  const result = inside
    ? await adapter.invalidate([{ path, kind: change }])
    : await adapter.recheck?.();
  const affected = inside ? await adapter.affected([path]) : { direct: [], transitive: [] };
  const environments = await adapter.environment();
  const moved = JSON.stringify(environments) !== prior;
  const readers: Edit["readers"] = [];
  for (const test of op.reaches) {
    const file = ref(test);
    const same = (other: TestFileRef) => other.path === file.path;
    const closure = await adapter.closure(file);
    readers.push({
      path: file.path,
      held: closure.paths.includes(path),
      keyed: (await opened.keyed(file)).includes(path),
      imports: (closure.packages?.imports ?? []).map(({ from, name }) => ({ from, name })),
      affected: affected.direct.some(same)
        ? "direct"
        : affected.transitive.some(same)
          ? "transitive"
          : "none",
      recreated: moved && (result?.recreatedProjects ?? []).includes(file.project),
      environment: environments.some((e) => e.project === file.project && lists(opened, e, path)),
      marked: op.direct.some((t) => t.path === file.path) && opened.marked(file, path),
    });
  }
  return { at, tree, kind, sameStat: op.sameStat ? true : null, readers };
}

/** Only gather facts here. The shared ledger makes every assertion. */
export async function playStep(stage: Stage, op: Operation) {
  const { opened } = stage;
  const listed = await opened.adapter.testFiles();
  const ref = ({ path }: { path: string }) => {
    const file = listed.find((f) => f.path === path);
    if (!file) throw new Error(`${path} is not listed`);
    return file;
  };
  if (op.kind === "run") return run(stage, op, stage.tests.map(ref));
  if (op.kind === "edit") return edit(stage, op, ref);
  if (!("of" in op)) throw new Error(`unexpected step ${op.kind}`);
  const readers = [];
  for (const file of op.of.map(ref)) {
    readers.push({
      path: file.path,
      held: (await opened.adapter.closure(file)).paths.includes(op.path),
      keyed: (await opened.keyed(file)).includes(op.path),
      listed: (await opened.adapter.environment()).some((e) => lists(opened, e, op.path)),
    });
  }
  return { at: op.at, tree: op.tree, kind: op.kind, readers };
}
