import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { Reporter } from "vitest/node";
import { WorktreePaths } from "../../../../src/core/fs/worktree-paths.js";
import type { HostBefore } from "../../../../src/core/runner-host/protocol.js";
import type { TestFileRef } from "../../../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../../../src/core/types/runner.js";
import type { RunnerTraits } from "../../../../src/core/types/runner-traits.js";
import { VitestAdapter } from "../../../../src/runners/vitest/adapter.js";
import { loadVitest, type VitestNode } from "../../../../src/runners/vitest/load.js";
import type { CaseOutput, VitestInput } from "../case.js";
import { selectedOf, storedOf } from "./reported.js";
import { goneLogDir, linkOutside, tell, until, writeTree } from "./shared.js";
import { closuresClosed, closuresTogether } from "./together.js";

/*
 * The `adapter:vitest` kind (011 C14, task 011-37 section 2, row 011-41):
 * the tree's Vitest adapter class over a fixture, each run held inside its
 * test files until the paths it names are heard touched, as 013-01's
 * adapter regressions run it (`test/runners/vitest/touched-scope.test.ts`).
 * What a run reports is what the scheduler stores: the files it completed
 * and withheld, each result's identity, outcome and fingerprint, the files
 * that failed to load with theirs, as `recordsForFile` stores them (review of
 * cand/0.1.232, B1). The reason a run gives is wording. Vitest resolves from the
 * candidate's install at both trees (`compare.ts`). Row 020-43: with
 * `fileStarted`, the gate's file-start hook, which a release before it
 * ignores; what it is told is wording. Row 020-50: with `teardown`, the
 * gate's listener for Vitest's teardown timeout line, ignored the same way;
 * what it hears is wording.
 */

/**
 * Rows 011-175 and 011-176: `node`, its instances given a reporter after the
 * adapter's own that adds the full name of each test whose result arrives to
 * `heard`. Vitest calls its reporters in turn in one pass (`Vitest.report`),
 * so a name in `heard` is a result the adapter's reporter already holds. A
 * delay after a test proves no such thing: Vitest 5.0.3's worker can hold a
 * result until its next task update (`tasks/011-175/notes.md`).
 */
export function witnessed(node: VitestNode, heard: Set<string>): VitestNode {
  const witness: Reporter = { onTestCaseResult: (test) => void heard.add(test.fullName) };
  const createVitest = (...[mode, options, ...rest]: Parameters<VitestNode["createVitest"]>) => {
    const own = options.reporters === undefined ? [] : [options.reporters].flat();
    const reporters = [...own, witness] as NonNullable<typeof options.reporters>;
    return node.createVitest(mode, { ...options, reporters }, ...rest);
  };
  return { ...node, createVitest: createVitest as VitestNode["createVitest"] };
}

/**
 * Once a held file started: `$STARTED` names, one per line, the tests whose
 * results reach the adapter's reporter before the run is cancelled (row
 * 011-175). A fixture that names some writes the marker whole, by a rename.
 */
async function untilStarted(marker: string, heard: ReadonlySet<string>): Promise<void> {
  await until(() => existsSync(marker), "a held test file to start");
  const named = readFileSync(marker, "utf8")
    .split("\n")
    .filter((name) => name !== "");
  await until(() => named.every((name) => heard.has(name)), `the results of ${named.join(", ")}`);
}

/**
 * For coverage only: the width hints the adapter answers, which the class
 * held at the last release and `index.ts` holds since 011-40. Hints decide
 * no stored row (C14), so what they answer is dropped. They are the
 * adapter's traits since row 011-329, and its own members at a release
 * before it, which this harness runs too.
 */
function hinted(adapter: Omit<RunnerAdapter, "traits">, files: readonly TestFileRef[]): void {
  const widths: Partial<Pick<RunnerTraits, "slowWidth" | "tierWidth">> =
    (adapter as Partial<RunnerAdapter>).traits ?? (adapter as Partial<RunnerTraits>);
  const [first] = files;
  widths.slowWidth?.(files);
  if (first !== undefined) widths.tierWidth?.(first, 2);
}

/**
 * Row 015-108: each of `refs`' closures, read in turn so a later walk meets
 * the files an earlier one walked: its paths and packages, which key it.
 * Its `imports` key nothing and are left out.
 */
async function closuresOf(
  adapter: Omit<RunnerAdapter, "traits">,
  refs: readonly TestFileRef[] | undefined,
): Promise<unknown[] | undefined> {
  if (refs === undefined) return undefined;
  const out: unknown[] = [];
  for (const ref of refs) {
    const closure = await adapter.closure(ref);
    out.push([closure.testFile.path, closure.paths, closure.packages]);
  }
  return out;
}

/** Writes or, without a text, deletes the path, and tells the adapter. */
async function edited(
  adapter: Omit<RunnerAdapter, "traits">,
  root: string,
  edit: { readonly path: string; readonly text: string | null },
): Promise<void> {
  const at = join(root, edit.path);
  const kind = edit.text === null ? "delete" : existsSync(at) ? "change" : "add";
  if (edit.text === null) rmSync(at, { force: true });
  else writeTree(root, { [edit.path]: edit.text });
  await adapter.invalidate([{ path: edit.path, kind }]);
}

/**
 * The case's `closures`, then (row 011-414) `closuresAfter`'s edits, each
 * invalidated, and its closures read again, after the first ones. Row
 * 011-486: an edit with no text deletes its path.
 */
async function caseClosures(
  adapter: Omit<RunnerAdapter, "traits">,
  root: string,
  input: VitestInput,
): Promise<unknown[] | undefined> {
  const first = await closuresOf(adapter, input.closures);
  for (const edit of input.thereAndBack ?? []) {
    await edited(adapter, root, edit);
    await adapter.affected([edit.path]);
    await closuresOf(adapter, input.closures);
  }
  const after = input.closuresAfter;
  if (after === undefined) return first;
  for (const edit of after.edits) await edited(adapter, root, edit);
  return [...(first ?? []), ...((await closuresOf(adapter, after.closures)) ?? [])];
}

/**
 * Once open: each project's environment when the case asks, as its keys: its
 * files (row 011-88), resolved config and adapter version. Row 020-15b: its global setups read too; they enter no
 * key, so reading them must leave every output as it was.
 */
async function openedReads(adapter: VitestAdapter, input: VitestInput): Promise<unknown> {
  const environments =
    input.environment === true
      ? (await adapter.environment()).map((e) => [
          e.project,
          e.files,
          e.resolvedConfig,
          e.adapterVersion,
        ])
      : undefined;
  if (input.globalSetups === true) await adapter.globalSetups?.();
  return environments;
}

/** Row 032-583: the test files the adapter lists and the reasons for the others, which only the host sends. */
async function listingOf(adapter: VitestAdapter, input: VitestInput) {
  if (input.listing !== true) return { outputs: {}, wording: {} };
  const listed = await adapter.testFiles();
  const leftOut = (adapter as Partial<VitestAdapter>).leftOutFiles?.();
  return { outputs: { listed, omitted: adapter.omittedTestFiles() }, wording: { leftOut } };
}

/** The case's keys: the environments and the closures it read, when it read any. */
function keysOf(environments: unknown, closures: unknown): { readonly keys?: object } {
  const keys = {
    ...(environments === undefined ? {} : { environments }),
    ...(closures === undefined ? {} : { closures }),
  };
  return Object.keys(keys).length === 0 ? {} : { keys };
}

/** A `fileEnded` callback that throws: the run must still complete (row 011-54). */
const throwing = () => {
  throw new Error("fileEnded throws (validity case)");
};

/** `open()` with `TMPDIR` at `tmp`, when given, as `test/runners/vitest/broken.test.ts` starts one. */
async function withTmpDir(tmp: string | null, open: () => Promise<void>): Promise<void> {
  if (tmp === null) return open();
  mkdirSync(tmp, { recursive: true });
  const previous = process.env.TMPDIR;
  process.env.TMPDIR = tmp;
  try {
    await open();
  } finally {
    if (previous === undefined) delete process.env.TMPDIR;
    else process.env.TMPDIR = previous;
  }
}

/**
 * Row 015-11: the adapter's coverage when `input` asks it, through the
 * provider `prepare` copies beside the driver, where a plugin ships it.
 */
function coverageOf(input: VitestInput, scratch: string) {
  if (input.coverage === undefined) return undefined;
  const provider = fileURLToPath(new URL("../coverage/provider.mjs", import.meta.url));
  return {
    enabled: () => true,
    provider: input.coverage === "unloadable" ? unloadable(provider, scratch) : provider,
    tempDir: join(scratch, "coverage"),
    collected: () => {},
  };
}

/**
 * Row 015-70: a provider outside the worktree that loads `provider` through a
 * sibling by a computed URL. Vite's client environment loads no file outside
 * `server.fs.allow`, and import analysis allows none it cannot read, so each
 * worker fails to load it, as gh-102's did; the main process loads it.
 */
function unloadable(provider: string, scratch: string): string {
  const dir = join(scratch, "unloadable");
  mkdirSync(dir, { recursive: true });
  const sibling = `export { default } from ${JSON.stringify(pathToFileURL(provider).href)};\n`;
  writeFileSync(join(dir, "sibling.mjs"), sibling);
  writeFileSync(
    join(dir, "provider.mjs"),
    [
      'const sibling = import.meta.url.replace(/provider\\.mjs$/, "sibling.mjs");',
      "const { default: provider } = await import(/* @vite-ignore */ sibling);",
      "export default provider;",
      "",
    ].join("\n"),
  );
  return join(dir, "provider.mjs");
}

/**
 * Whether the harness waits for a run's held file to start. A run whose
 * signal was aborted first starts none, nor does one whose instance lost its
 * temp directory (it fails to load before any file starts), nor one whose
 * workers may not load the provider (row 015-70).
 */
const startsHeld = (run: VitestInput["runs"][number]) =>
  run.cancelBefore === undefined && run.removeTempDir !== true && run.unwaited !== true;

/** Row 015-70: after each run of an `unloadable` case, what `recheck` answers; a release before it has none. */
async function recheckAfter(
  input: VitestInput,
  adapter: Omit<RunnerAdapter, "traits">,
  rechecks: unknown[],
) {
  if (input.coverage === "unloadable") rechecks.push((await adapter.recheck?.()) ?? null);
}

/** Row 020-43: the file-start hook when `input` asks it, and what it was told, as wording. */
function fileStartedOf(input: VitestInput) {
  const { fileStarted } = input;
  if (fileStarted === undefined) return { started: undefined, wording: {} };
  const told: string[] = [];
  const started = (ref: TestFileRef) => {
    const end = tell(told, ref);
    // `bare`: a caller outside the types, whose hook returns no end.
    return (fileStarted === "ends" ? end : undefined) as unknown as () => void;
  };
  return { started, wording: { told } };
}

/** Row 020-50: the teardown listener when `input` asks it, and what it heard, as wording. */
function teardownOf(input: VitestInput) {
  const { teardown } = input;
  if (teardown === undefined) return { listener: undefined, wording: {} };
  const heard: string[] = [];
  const listener = (files: readonly string[]) => {
    heard.push(...files);
    if (teardown === "throws") throw new Error("the listener throws");
  };
  return { listener, wording: { teardowns: heard } };
}

/** Row 032-580: links the install a case names as the fixture's own `vitest`. */
function installVitest(root: string, name: string | undefined): void {
  if (name === undefined) return;
  const manifest = createRequire(join(root, "package.json")).resolve(`${name}/package.json`);
  mkdirSync(join(root, "node_modules"), { recursive: true });
  symlinkSync(dirname(manifest), join(root, "node_modules/vitest"), "dir");
}

/** Row 032-603: writes `packages` beside the worktree, as the install its `node_modules` links to. */
function linkInstall(root: string, scratch: string, packages: VitestInput["linkedInstall"]): void {
  if (packages === undefined) return;
  const install = writeTree(join(scratch, "elsewhere/node_modules"), packages);
  symlinkSync(install, join(root, "node_modules"), "dir");
}

/** Row 032-613: writes `packages` beside the worktree, with a link to each in its `node_modules`. */
function linkPackages(root: string, scratch: string, packages: VitestInput["linkedPackages"]) {
  if (packages === undefined) return;
  const beside = writeTree(join(scratch, "beside"), packages);
  mkdirSync(join(root, "node_modules"), { recursive: true });
  for (const name of new Set(Object.keys(packages).map((path) => path.split("/")[0] as string)))
    symlinkSync(join(beside, name), join(root, "node_modules", name), "dir");
}

/** Row 032-580: what each path the case names affects, direct and not, as an output. */
async function affectedOf(
  adapter: Omit<RunnerAdapter, "traits">,
  paths: readonly string[] | undefined,
): Promise<{ readonly affected?: unknown }> {
  if (paths === undefined) return {};
  const affected: unknown[] = [];
  for (const path of paths) affected.push([path, await adapter.affected([path])]);
  return { affected };
}

/** Row 032-1360: the adapter of the last of several hosts, `before` of them closed again after their start. */
async function afterHosts(
  before: number,
  build: (before?: HostBefore) => Promise<VitestAdapter>,
): Promise<VitestAdapter> {
  let told: HostBefore | undefined;
  for (let host = 0; host < before; host++) {
    const adapter = await build(told);
    await adapter.open();
    const { restartHost, loads } = adapter;
    await adapter.close();
    told = { ...(restartHost ? { moved: true } : {}), ...(loads === undefined ? {} : { loads }) };
  }
  return build(told);
}

async function startHost(input: VitestInput, root: string) {
  if (input.hostWithDeniedEnv) {
    chmodSync(join(root, input.hostWithDeniedEnv), 0);
    // Outside the filesystem tick, so that the host can prove the initial bytes.
    await new Promise((resolve) => setTimeout(resolve, 50));
    return VitestAdapter.host?.(Date.now());
  }
}

/** Runs `input`'s runs in turn on one adapter over its fixture, under `scratch`. */
export async function vitestCase(input: VitestInput, scratch: string): Promise<CaseOutput> {
  const markers = join(scratch, "markers");
  mkdirSync(markers, { recursive: true });
  const [started, hold] = [join(markers, "started"), join(markers, "hold")];
  const files = Object.fromEntries(
    Object.entries(input.files).map(([path, text]) => [
      path,
      text
        .replaceAll("$STARTED", JSON.stringify(started))
        .replaceAll("$HOLD", JSON.stringify(hold)),
    ]),
  );
  const root = writeTree(join(scratch, "worktree"), files);
  installVitest(root, input.install);
  linkInstall(root, scratch, input.linkedInstall);
  linkPackages(root, scratch, input.linkedPackages);
  linkOutside(root, scratch, input.linkedOutside);
  const exclude = input.exclude ?? [];
  const heard = new Set<string>();
  const hook = fileStartedOf(input);
  const teardown = teardownOf(input);
  const host = await startHost(input, root);
  const build = async (before?: HostBefore) =>
    new VitestAdapter(
      new WorktreePaths(root),
      witnessed(await loadVitest(root), heard),
      undefined,
      input.observe === true ? () => true : undefined,
      undefined,
      undefined,
      undefined,
      () => input.excludeProjects ?? [],
      () => exclude,
      coverageOf(input, scratch),
      undefined,
      hook.started,
      teardown.listener,
      host,
      before,
    );
  const adapter = await afterHosts(input.hostsBefore ?? 0, build);
  const reports: RunReport[] = [];
  const rechecks: unknown[] = [];
  // Row 013-06: a case that removes its instance's temp directory starts it under one of its own.
  const tmp = input.runs.some((run) => run.removeTempDir === true) ? join(scratch, "tmp") : null;
  let environments: unknown;
  let closures: unknown[] | undefined;
  let affected: { readonly affected?: unknown };
  let listing: Awaited<ReturnType<typeof listingOf>>;
  try {
    await withTmpDir(tmp, () => adapter.open());
    environments = await openedReads(adapter, input);
    listing = await listingOf(adapter, input);
    closures = await caseClosures(adapter, root, input);
    closures = await closuresTogether(adapter, input, { started, hold }, closures);
    affected = await affectedOf(adapter, input.affected);
    for (const [at, run] of input.runs.entries()) {
      writeFileSync(hold, "");
      rmSync(started, { force: true });
      heard.clear();
      const early = run.cancelBefore !== undefined;
      const cancel = run.cancel === undefined && !early ? null : new AbortController();
      // Review 0.1.239 B2: a signal aborted before the run starts.
      if (early) cancel?.abort(run.cancelBefore);
      const options = {
        runId: `validity-${at}`,
        logDir: run.storeGone === true ? goneLogDir(scratch, at) : join(scratch, "logs"),
        timeoutMs: null,
        ...(cancel === null ? {} : { signal: cancel.signal }),
        ...(run.fileEndedThrows === true ? { fileEnded: throwing } : {}),
        ...(run.checks === undefined ? {} : { checks: run.checks }),
      };
      if (run.removeTempDir === true && tmp !== null) rmSync(tmp, { recursive: true, force: true });
      const report = adapter.run(run.files, options);
      if (startsHeld(run)) {
        await untilStarted(started, heard);
        await adapter.invalidate(run.touched.map((path) => ({ path, kind: "touch" as const })));
        // Row 011-95: a revision's runner part during the run.
        for (const edit of run.edits ?? []) {
          const kind = existsSync(join(root, edit.path)) ? "change" : "add";
          writeTree(root, { [edit.path]: edit.text });
          await adapter.invalidate([{ path: edit.path, kind }]);
          await adapter.affected([edit.path]);
        }
        // Row 011-56: cancelled while held, the held file does not complete.
        cancel?.abort(run.cancel);
      }
      rmSync(hold, { force: true });
      reports.push(selectedOf(await report, run.checks));
      hinted(adapter, run.files);
      await recheckAfter(input, adapter, rechecks);
    }
  } finally {
    rmSync(hold, { force: true });
    await adapter.close();
  }
  closures = await closuresClosed(adapter, input, closures);
  return {
    ...keysOf(environments, closures),
    outputs: { ...listing.outputs, runs: reports.map(storedOf), ...affected },
    wording: {
      failures: reports.map((r) => r.failure),
      rechecks,
      ...listing.wording,
      ...hook.wording,
      ...teardown.wording,
    },
  };
}
