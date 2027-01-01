import { appendFileSync } from "node:fs";
import type { Reporter, SerializedError, TestCase, TestModule, Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { consolePrefix, testFileLabel } from "../../core/run-log.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { CheckRunResult, FocusedCount, FocusedFile } from "../../core/types/runner.js";
import { focusedTexts, holdsCheckText } from "../focus.js";
import { checkNames, refKey, toCheckRunResult } from "./results.js";

type TestRunEndReason = Parameters<NonNullable<Reporter["onTestRunEnd"]>>[2];

/** How one test module of the run ended, as `onTestModuleEnd` reported it. */
export interface ModuleEnd {
  readonly ref: TestFileRef;
  readonly state: ReturnType<TestModule["state"]>;
  /**
   * Errors outside any test case: import, syntax, `beforeAll`/`afterAll` at
   * file level, then each suite's own hook errors (`suiteErrors`).
   */
  readonly errors: readonly SerializedError[];
  /** Ended after a timeout cancel was requested: its results are not trusted. */
  readonly afterCancel: boolean;
  /**
   * A test it was to run did not report a pass or a fail before the cancel
   * was asked (`cutShort`). Absent reads as cut (row 011-137).
   */
  readonly cut?: boolean;
  /** The module's own duration (`moduleDuration`), `null` when Vitest reports none. */
  readonly durationMs: number | null;
}

/**
 * Everything the reporter hooks said about one `run` call, and nothing else.
 *
 * Spec 001 D4: "Results come only from the reporter hooks `onTestCaseResult`,
 * `onTestModuleEnd` and `onTestRunEnd`, never from the cumulative
 * `TestRunResult`, which includes stale modules." Modules that were not
 * requested are ignored too.
 */
export class RunCollector {
  readonly results: { readonly ref: TestFileRef; readonly result: CheckRunResult }[] = [];
  readonly modules = new Map<string, ModuleEnd>();
  readonly unhandledErrors: SerializedError[] = [];
  /** Raw output for the run log, absolute paths kept. */
  readonly log: string[] = [];
  /** Requested modules Vitest queued: past every run project's `globalSetup` (review wave-13bp B4). */
  queued = 0;
  /** Row 032-1360: told of each of them: every global setup of the run has ended. */
  onQueued?: () => void;
  reason: TestRunEndReason | null = null;
  cancelRequested = false;
  /** Set once `vitest.log` is written; later notes are appended to it. */
  logFile: AbsolutePath | null = null;
  /** Per requested file with texts, what they selected, once its module ended (`RunReport.focused`). */
  readonly focused = new Map<string, FocusedCount>();
  readonly #requested: Map<string, TestFileRef>;
  readonly #texts: Map<string, readonly string[]>;
  readonly #names = new WeakMap<TestModule, Map<string, string>>();
  /** Each test whose result arrived before the cancel was asked, and its state then (`cutShort`). */
  readonly #beforeCancel = new Map<string, ReturnType<TestCase["result"]>["state"]>();
  /** Spec 020 row 020-43: what `started` returned for each requested file queued and not yet ended. */
  readonly #running = new Map<string, () => void>();

  /**
   * `ended` hears each requested file whose module ended in a final state
   * before any cancel, as it ends (`RunOptions.fileEnded`, row 011-54).
   * `checks` are the run's texts (`RunOptions.checks`). `started` hears each
   * requested file as Vitest queues it, when a worker starts to collect it,
   * and what it returns is called once its module ended, in any state (spec
   * 020 row 020-43).
   */
  constructor(
    requested: readonly TestFileRef[],
    readonly paths: WorktreePaths,
    readonly ended?: (testFile: TestFileRef) => void,
    checks?: readonly FocusedFile[],
    readonly started?: (testFile: TestFileRef) => () => void,
  ) {
    this.#requested = new Map(requested.map((r) => [refKey(r), r]));
    this.#texts = new Map(
      requested.flatMap((r) => {
        const texts = focusedTexts(checks, r);
        return texts === null ? [] : [[refKey(r), texts] as const];
      }),
    );
  }

  /** The test files the run was asked for. */
  get requested(): Iterable<TestFileRef> {
    return this.#requested.values();
  }

  #ref(project: string, moduleId: string): TestFileRef | null {
    const path = this.paths.toRelative(moduleId);
    return path === null ? null : (this.#requested.get(refKey({ project, path })) ?? null);
  }

  testCase(testCase: TestCase): void {
    const ref = this.#ref(testCase.project.name, testCase.module.moduleId);
    if (!ref) return;
    if (!this.cancelRequested) this.#beforeCancel.set(testCase.id, testCase.result().state);
    // 013 V4 (row 011-135): a check the texts leave out reports `skipped`; it is not reported.
    const texts = this.#texts.get(refKey(ref));
    if (texts !== undefined && !holdsCheckText(testCase.fullName, texts)) return;
    const result = toCheckRunResult(testCase, ref, this.paths, this.#name(testCase));
    if (!result) return;
    this.results.push({ ref, result });
    this.log.push(
      `${result.outcome.toUpperCase()} ${label(ref)} > ${result.check.fullName} (${Math.round(result.durationMs)} ms)`,
    );
    for (const error of testCase.result().errors ?? []) this.log.push(indent(errorText(error)));
  }

  /** The check name of a test; modules are fully collected before their tests report. */
  #name(testCase: TestCase): string {
    let names = this.#names.get(testCase.module);
    if (!names) {
      names = checkNames(testCase.module.children.allTests());
      this.#names.set(testCase.module, names);
    }
    return names.get(testCase.id) ?? testCase.fullName;
  }

  moduleQueued(module: TestModule): void {
    const ref = this.#ref(module.project.name, module.moduleId);
    if (!ref) return;
    this.queued++;
    this.onQueued?.();
    if (this.started === undefined || this.#running.has(refKey(ref))) return;
    this.#hook("fileStarted", ref, () => {
      this.#running.set(refKey(ref), this.started?.(ref) ?? (() => {}));
    });
  }

  moduleEnd(module: TestModule): void {
    const ref = this.#ref(module.project.name, module.moduleId);
    if (!ref) return;
    const suites = suiteErrors(module);
    const errors = [...module.errors(), ...suites.flatMap((s) => s.errors)];
    const end: ModuleEnd = {
      ref,
      state: module.state(),
      errors,
      afterCancel: this.cancelRequested,
      cut: cutShort(module, this.#beforeCancel),
      durationMs: moduleDuration(module),
    };
    this.modules.set(refKey(ref), end);
    this.log.push(`MODULE ${module.state()} ${label(ref)}`);
    const texts = this.#texts.get(refKey(ref));
    if (texts !== undefined) {
      const tests = [...module.children.allTests()];
      const matched = tests.filter((test) => holdsCheckText(test.fullName, texts)).length;
      this.focused.set(refKey(ref), { testFile: ref, collected: tests.length, matched });
      this.log.push(indent(`focused on ${JSON.stringify(texts)}: ${matched} of ${tests.length}`));
    }
    if (endedInTime(end)) this.#tell(ref);
    const stop = this.#running.get(refKey(ref));
    if (stop !== undefined) {
      this.#running.delete(refKey(ref));
      this.#hook("fileStarted's end", ref, stop);
    }
    for (const error of module.errors()) {
      this.log.push(indent(`file-level error: ${errorText(error)}`));
    }
    for (const { name, errors } of suites) {
      for (const error of errors)
        this.log.push(indent(`suite-level error (${name}): ${errorText(error)}`));
    }
  }

  /**
   * Tells `ended` of `ref`. It runs inside Vitest's reporter hook, where a
   * throw is an unhandled reporter error that ends the run crashed and
   * stores nothing (D12), so its error goes to the run log and the run goes on.
   */
  #tell(ref: TestFileRef): void {
    if (this.ended !== undefined) this.#hook("fileEnded", ref, () => this.ended?.(ref));
  }

  /** `call`, a caller's hook of `ref`, inside Vitest's reporter hook: a throw goes to the run log (`#tell`). */
  #hook(name: string, ref: TestFileRef, call: () => void): void {
    try {
      call();
    } catch (error) {
      this.note(`${name} of ${label(ref)} threw: ${String(error)}`);
    }
  }

  runEnd(unhandledErrors: readonly SerializedError[], reason: TestRunEndReason): void {
    this.unhandledErrors.push(...unhandledErrors);
    this.reason = reason;
    this.log.push(`RUN END ${reason}, ${unhandledErrors.length} unhandled error(s)`);
    for (const error of unhandledErrors) this.log.push(indent(`unhandled: ${errorText(error)}`));
  }

  /**
   * An adapter event for the run log, such as an error from cancelling the
   * run or closing an instance. The styleguide: "Never swallow an error
   * silently" (review N3).
   */
  note(text: string): void {
    const line = `squeal: ${text}`;
    if (this.logFile === null) {
      this.log.push(line);
      return;
    }
    try {
      appendFileSync(this.logFile, `${line}\n`);
    } catch (error) {
      process.emitWarning(`${line} (run log ${this.logFile} not writable: ${String(error)})`);
    }
  }

  /**
   * One `console` output, every line tagged with the requested test file
   * that wrote it (`module`), so `squeal why --include-logs` can keep that
   * file's lines (task 001-173).
   */
  console(type: string, content: string, module: TestModule | null): void {
    const ref = module === null ? null : this.#ref(module.project.name, module.moduleId);
    const prefix = consolePrefix(type, ref === null ? null : label(ref));
    for (const line of content.replace(/\n$/, "").split("\n")) this.log.push(`${prefix}${line}`);
  }
}

/**
 * A module that ended in a final state before any cancel: what the report
 * completes, unless the run then crashes (`buildReport`).
 */
export function endedInTime(module: ModuleEnd): boolean {
  return !module.afterCancel && module.state !== "pending" && module.state !== "queued";
}

/**
 * A module that ended after the cancel, passed, with every test it was to
 * run reported passed before the cancel was asked: only its hooks ran in the
 * grace, so it ran whole (row 011-137, `tasks/011-137/notes.md`).
 */
export function endedWhole(module: ModuleEnd): boolean {
  return module.afterCancel && module.state === "passed" && module.cut === false;
}

/**
 * Whether a test the module was to run (collected `run` or `only`) did not
 * report a pass or a fail before the cancel was asked. Such a result left its
 * worker before the cancel reached it, so the cancel did not change it. A
 * final state proves nothing: a cancel skips the test it reaches, and a
 * hook's error with `it.fails` turns that into a pass (review 0.1.287 B1). A
 * result that arrives late, or a test that skips itself (`ctx.skip()`), costs
 * a run, never a wrong result.
 */
function cutShort(
  module: TestModule,
  beforeCancel: ReadonlyMap<string, ReturnType<TestCase["result"]>["state"]>,
): boolean {
  for (const test of module.children.allTests()) {
    if (test.options.mode !== "run" && test.options.mode !== "only") continue;
    const state = beforeCancel.get(test.id);
    if (state !== "passed" && state !== "failed") return true;
  }
  return false;
}

/**
 * The Squeal reporter. It forwards to the collector of the run in progress;
 * hooks firing outside a `run` call (none are expected) are dropped. Row
 * 019-19: a closed instance's config, which holds this reporter, stays
 * reachable upstream, so the reporter lets go of its instance at the close,
 * and `current` must not hold the adapter (`VitestAdapter`).
 */
export function createSquealReporter(current: () => RunCollector | null): Reporter {
  let vitest: Vitest | null = null;
  const moduleOf = (taskId: string | undefined): TestModule | null => {
    const entity = taskId === undefined ? undefined : vitest?.state.getReportedEntityById(taskId);
    if (entity === undefined) return null;
    return entity.type === "module" ? entity : entity.module;
  };
  return {
    onInit: (instance) => {
      vitest = instance;
      instance.onClose(() => {
        vitest = null;
      });
    },
    onTestCaseResult: (testCase) => current()?.testCase(testCase),
    onTestModuleQueued: (module) => current()?.moduleQueued(module),
    onTestModuleEnd: (module) => current()?.moduleEnd(module),
    onTestRunEnd: (_modules, unhandledErrors, reason) => current()?.runEnd(unhandledErrors, reason),
    onUserConsoleLog: (log) => current()?.console(log.type, log.content, moduleOf(log.taskId)),
  };
}

/**
 * The errors of each `describe` that has its own, in declaration order.
 *
 * Task 001-360 (research environment-failures Q1): a `beforeAll` or
 * `afterAll` inside a `describe` fails that suite, not the module, and its
 * tests report `skipped`, so the file was stored PASS. Vitest keeps the error
 * on the suite whose hook threw and never copies it to a parent, so a nested
 * failure is read once, from the innermost suite.
 */
function suiteErrors(module: TestModule): { name: string; errors: readonly SerializedError[] }[] {
  return [...module.children.allSuites()]
    .map((suite) => ({ name: suite.fullName, errors: suite.errors() }))
    .filter((suite) => suite.errors.length > 0);
}

/**
 * Environment setup, preparation, collection, setup files, and every test and
 * hook of the module: what running this file alone costs (review wave 4.5,
 * N1). `null` when Vitest has no diagnostic for it or a part is not a number.
 */
function moduleDuration(module: TestModule): number | null {
  return diagnosticDuration(module.diagnostic());
}

/** `moduleDuration` of a module's diagnostic, as `squeal ci record` kept it (spec 018 D8). */
export function diagnosticDuration(
  d: Pick<
    ReturnType<TestModule["diagnostic"]>,
    | "environmentSetupDuration"
    | "prepareDuration"
    | "collectDuration"
    | "setupDuration"
    | "duration"
  >,
): number | null {
  const parts = [
    d.environmentSetupDuration,
    d.prepareDuration,
    d.collectDuration,
    d.setupDuration,
    d.duration,
  ];
  return parts.every((part) => Number.isFinite(part)) ? parts.reduce((a, b) => a + b, 0) : null;
}

const label = (ref: TestFileRef) => testFileLabel(ref.project, ref.path);

const indent = (text: string) => text.replace(/^/gm, "    ");

/**
 * One error as the run log prints it: the stack (or name and message), then
 * the diff, then each cause.
 */
export function errorText(error: SerializedError): string {
  const diff = typeof error.diff === "string" ? `\n${error.diff}` : "";
  return `${headline(error)}${diff}${causesText(error)}`;
}

/** Causes the run log prints under an error (row 013-08). */
const LOG_CAUSE_DEPTH = 5;

const headline = (error: Partial<SerializedError>) =>
  error.stack ?? `${error.name ?? "Error"}: ${error.message}`;

/**
 * Row 013-08: Vitest 4.1.10 wraps a failed coverage provider import in an
 * error that says only "Failed to load"; its `cause` says why. Each cause
 * follows as `Caused by:`, its code first, up to `LOG_CAUSE_DEPTH`; a cause
 * already printed (a loop) ends the chain.
 */
function causesText(error: SerializedError): string {
  const seen = new Set<unknown>([error]);
  let text = "";
  for (let link: unknown = error.cause, depth = 0; link != null; depth++) {
    if (seen.has(link)) return `${text}\nCaused by: (a cause seen above)`;
    if (depth === LOG_CAUSE_DEPTH) return `${text}\nCaused by: (more not shown)`;
    seen.add(link);
    if (typeof link !== "object") return `${text}\nCaused by: ${String(link)}`;
    const cause = link as Partial<SerializedError>;
    const code = typeof cause.code === "string" ? `[${cause.code}] ` : "";
    text += `\nCaused by: ${code}${headline(cause)}`;
    link = cause.cause;
  }
  return text;
}
