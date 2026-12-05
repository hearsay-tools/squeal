import type { ObjectFormat } from "../../hash/blob.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import { eslintFindings } from "../eslint.js";
import type {
  LintDeclaration,
  LintEnvironment,
  LintFile,
  LintFileInputs,
  LintFileResult,
  LintHeld,
  LintOff,
  LintProvider,
  LintRefresh,
  LintRunReport,
  LintSnapshot,
} from "../pass/provider.js";
import type { WorkerAnswer, WorkerCall, WorkerDelta } from "./protocol.js";
import { lintWorkerScript } from "./script.js";
import { CallError, LintThread, ThreadFailure, ThreadTimeout } from "./thread.js";

/*
 * Spec 017 D3, D4, D9: the project's ESLint in its own worker thread, one
 * per project root. Calls run one at a time. A thread that times out,
 * throws or exits gives its call's files `unknown` with the reason, and the
 * next call starts a new one; the third failure in 10 minutes turns the
 * provider off until a refresh above `none` (a config or package change).
 * Row 017-41 (the human, 2026-12-06: "Retry once, never turn off"): a
 * timeout, of the guard or the start budget, is not such a failure. Its
 * files read a timed-out `unknown` the pass retries once, and `inputs`
 * tries once more before it throws.
 */

export interface EslintProviderOptions {
  readonly root: AbsolutePath;
  /** The worker's script; by default the one beside the running code. */
  readonly script?: string | null;
  /** The daemon's environment; the worker adds `TSESTREE_SINGLE_RUN=false` (D3). */
  readonly env?: Readonly<Record<string, string | undefined>>;
  /** D3's guard per file, and per path of `inputs`. */
  readonly guardMs?: number;
  /**
   * The start budget: loading ESLint and its config (`open`, `refresh`), and
   * a build the worker tells of in a call, as TypeScript's program (row 017-18).
   */
  readonly loadGuardMs?: number;
  readonly now?: () => number;
}

const FAILURES = 3;
const WINDOW_MS = 10 * 60_000;
const NO_ENV: LintEnvironment = { closure: [], packages: [], program: [], env: {} };

export function eslintProvider(options: EslintProviderOptions): LintProvider {
  return new EslintProvider(options);
}

class EslintProvider implements LintProvider {
  private readonly script: string | null;
  private readonly guardMs: number;
  private readonly loadGuardMs: number;
  private readonly now: () => number;
  private thread: LintThread | null = null;
  private declaration: LintDeclaration | null = null;
  private env: LintEnvironment = NO_ENV;
  /** What the thread holds and the walk read, whole: each answer tells what changed (wave 1.7). */
  private held: ReadonlyMap<RelativePath, LintHeld> = new Map();
  private walked: ReadonlyMap<RelativePath, string> = new Map();
  private lookups: ReadonlyMap<RelativePath, string> = new Map();
  private format: ObjectFormat = "sha1";
  private off: string | null = null;
  private failures: number[] = [];
  private queue: Promise<unknown> = Promise.resolve();

  constructor(private readonly options: EslintProviderOptions) {
    this.script = options.script === undefined ? lintWorkerScript() : options.script;
    this.guardMs = options.guardMs ?? 5_000;
    this.loadGuardMs = options.loadGuardMs ?? 60_000;
    this.now = options.now ?? Date.now;
  }

  /** Starts with no failures, as after `close` (D9). */
  open(format: ObjectFormat = "sha1"): Promise<LintDeclaration | LintOff> {
    return this.serial(async () => {
      await this.stop();
      this.format = format;
      this.off = null;
      this.failures = [];
      const started = await this.start();
      return "off" in started ? started : started.declaration;
    });
  }

  refresh(level: LintRefresh): Promise<LintSnapshot | LintOff> {
    return this.serial(async () => {
      if (level !== "none") {
        this.off = null;
        this.failures = [];
      }
      if (level === "thread") await this.stop();
      for (;;) {
        const started = await this.start();
        if ("off" in started) return started;
        // A thread just started imported everything: any level is in it.
        if (started.started) return { ...this.environment(), declaration: started.declaration };
        try {
          const fresh = level === "instance";
          const answer = await started.thread.call({ type: "refresh", fresh }, this.loadGuardMs);
          if (answer.type === "off") return await this.refused(answer.reason);
          if (answer.type !== "snapshot") throw new Error(`refresh answered ${answer.type}`);
          // TypeScript's service keeps a name's old target and a tsconfig's old root files: only a new thread reads the new (Q1).
          if (answer.moved) {
            await this.stop();
            continue;
          }
          this.declaration = answer.declaration;
          this.answered(answer.env, answer.delta);
          return { ...this.environment(), declaration: answer.declaration };
        } catch (error) {
          const off = this.failed(error);
          if (off !== null) return off;
        }
      }
    });
  }

  inputs(paths: readonly RelativePath[]): Promise<ReadonlyMap<RelativePath, LintFileInputs>> {
    return this.serial(async () => {
      const ask = () => this.call({ type: "inputs", paths });
      const answer = await ask()
        .catch((error) => (error instanceof ThreadTimeout ? ask() : Promise.reject(error)))
        .catch((error) => {
          throw this.off === null ? error : new Error(this.off);
        });
      if ("off" in answer) throw new Error(answer.off);
      if (answer.type !== "inputs") throw new Error(`inputs answered ${answer.type}`);
      return new Map(answer.inputs);
    });
  }

  lint(files: readonly LintFile[]): Promise<LintRunReport | LintOff> {
    return this.serial(async () => {
      let answer: WorkerAnswer | LintOff;
      try {
        answer = await this.call({ type: "lint", files });
      } catch (error) {
        if (this.off !== null) return { off: this.off };
        const reason = error instanceof Error ? error.message : String(error);
        const unknown: LintFileResult =
          error instanceof ThreadTimeout
            ? { unknown: reason, timedOut: true }
            : { unknown: reason };
        const results = new Map(files.map((f) => [f.path, unknown]));
        return { ...this.environment(), results };
      }
      if ("off" in answer) return answer;
      if (answer.type !== "linted") throw new Error(`lint answered ${answer.type}`);
      this.answered(answer.env, answer.delta);
      const texts = new Map(files.map((f) => [f.path, f.text]));
      const results = new Map<RelativePath, LintFileResult>();
      for (const [path, result] of answer.results) {
        results.set(
          path,
          "unknown" in result
            ? result
            : { findings: eslintFindings(result.messages, texts.get(path) ?? "") },
        );
      }
      return { ...this.environment(), results };
    });
  }

  close(): Promise<void> {
    return this.serial(() => this.stop());
  }

  private environment(): LintEnvironment {
    return { ...this.env, held: this.held, walked: this.walked, lookups: this.lookups };
  }

  /** An answer's environment, and its delta over what the thread held and walked. */
  private answered(env: LintEnvironment, delta: WorkerDelta): void {
    this.env = env;
    this.held = merged(this.held, delta.held);
    this.walked = merged(this.walked, delta.walked);
    this.lookups = merged(this.lookups, delta.lookups);
  }

  /**
   * A call on a live thread, D3's guard per step; a failure is counted, then
   * thrown on. A timeout is thrown as one (row 017-41), from `start` too.
   */
  private async call(message: WorkerCall): Promise<WorkerAnswer | LintOff> {
    const started = await this.start();
    if ("off" in started) return started;
    try {
      const answer = await started.thread.call(message, this.guardMs, this.loadGuardMs);
      return answer.type === "off" ? await this.refused(answer.reason) : answer;
    } catch (error) {
      if (error instanceof ThreadFailure) this.failed(error);
      if (error instanceof ThreadTimeout) throw error;
      throw error instanceof CallError || error instanceof ThreadFailure
        ? new Error(error.message)
        : error;
    }
  }

  /**
   * The live thread, or a new one opened and refreshed; `off` when off or
   * refused. A start that times out throws (row 017-41): its caller's files
   * wait for a retry, and a config that hangs on load never loops here.
   */
  private async start(): Promise<
    { thread: LintThread; declaration: LintDeclaration; started: boolean } | LintOff
  > {
    for (;;) {
      if (this.off !== null) return { off: this.off };
      if (this.thread?.alive && this.declaration !== null) {
        return { thread: this.thread, declaration: this.declaration, started: false };
      }
      if (this.script === null) return { off: "the ESLint worker's script is not built" };
      const thread = new LintThread({
        script: this.script,
        root: this.options.root,
        format: this.format,
        env: { ...(this.options.env ?? process.env), TSESTREE_SINGLE_RUN: "false" },
        onIdle: (reason) => {
          if (this.thread === thread) this.failed(new ThreadFailure(reason));
        },
      });
      this.thread = thread;
      this.declaration = null;
      this.env = NO_ENV;
      this.held = new Map();
      this.walked = new Map();
      this.lookups = new Map();
      try {
        const opened = await thread.call({ type: "open" }, this.loadGuardMs);
        if (opened.type === "off") return await this.refused(opened.reason);
        const answer = await thread.call({ type: "refresh", fresh: false }, this.loadGuardMs);
        if (answer.type === "off") return await this.refused(answer.reason);
        if (answer.type !== "snapshot") throw new Error(`refresh answered ${answer.type}`);
        this.declaration = answer.declaration;
        this.answered(answer.env, answer.delta);
        return { thread, declaration: answer.declaration, started: true };
      } catch (error) {
        const off = this.failed(error);
        if (error instanceof ThreadTimeout) throw error;
        if (off !== null) return off;
      }
    }
  }

  /** Refused, not failed: off until a refresh above `none` (D9). */
  private async refused(reason: string): Promise<LintOff> {
    await this.stop();
    this.off = reason;
    return { off: reason };
  }

  /**
   * Counts a thread failure; the provider's `off` once it is the third in 10
   * minutes. A timeout ends the thread and is not counted (row 017-41).
   */
  private failed(error: unknown): LintOff | null {
    if (!(error instanceof ThreadFailure)) throw error;
    this.thread = null;
    this.declaration = null;
    if (error instanceof ThreadTimeout) return null;
    const at = this.now();
    this.failures = [...this.failures.filter((t) => at - t < WINDOW_MS), at];
    if (this.failures.length < FAILURES) return null;
    this.off = `the ESLint worker failed ${FAILURES} times; ${error.message}`;
    return { off: this.off };
  }

  private async stop(): Promise<void> {
    const thread = this.thread;
    this.thread = null;
    this.declaration = null;
    await thread?.terminate();
  }

  private serial<T>(work: () => Promise<T>): Promise<T> {
    const run = this.queue.then(work, work);
    this.queue = run.catch(() => undefined);
    return run;
  }
}

/** `whole` with `delta`'s entries set, `null` ones deleted: a new map, so a snapshot given out keeps. */
function merged<V>(
  whole: ReadonlyMap<RelativePath, V>,
  delta: readonly (readonly [RelativePath, V | null])[],
): ReadonlyMap<RelativePath, V> {
  if (delta.length === 0) return whole;
  const out = new Map(whole);
  for (const [path, value] of delta) {
    if (value === null) out.delete(path);
    else out.set(path, value);
  }
  return out;
}
