import { readFileSync } from "node:fs";
import { extname, join } from "node:path";
import { blobHash, type ObjectFormat } from "../../../src/core/hash/blob.js";
import { lineHash } from "../../../src/core/lint/fingerprint.js";
import { createLintPass } from "../../../src/core/lint/pass/index.js";
import type {
  LintDeclaration,
  LintFile,
  LintFileInputs,
  LintFileResult,
  LintHeld,
  LintProvider,
  LintRefresh,
  LintRunReport,
  LintSnapshot,
} from "../../../src/core/lint/pass/provider.js";
import type { LintPassOptions, LintPassReport } from "../../../src/core/lint/pass/types.js";
import { lintStorePath } from "../../../src/core/lint/store/open.js";
import type { LintStore } from "../../../src/core/lint/store/types.js";
import type { LintFinding, LintTransitionKind } from "../../../src/core/types/lint.js";
import type { Policy } from "../../../src/core/types/policy.js";
import { FakeWorktree } from "../../code/pass/helpers.js";
import { commonDir, LINT_ON, open } from "../helpers.js";

/**
 * A fake provider (017-04 is a sibling row). It lints `.js` files: each line
 * `bad <rule>` is one finding of `<rule>`, unless `off` holds the rule.
 * `config` is its computed config, the same for every file unless
 * `configs` names one; `wholeProgram` lists the files with typed rules.
 */
/** Row 017-41: the fake's reason for a load the start budget ended. */
export const HUNG = "timed out after 60 s building the config";

export class FakeProvider implements LintProvider {
  declaration: LintDeclaration | { readonly off: string } = {
    tool: "eslint",
    toolVersion: "9.30.0",
    providerVersion: 1,
    configFiles: ["eslint.config.js"],
  };
  off = new Set<string>();
  /** The extensions it lints. */
  readonly extensions = new Set([".js"]);
  readonly configs = new Map<string, string>();
  readonly wholeProgram = new Set<string>();
  closure: string[] = ["eslint.config.js"];
  packages: string[] = [];
  program: string[] = [];
  /** The program a lint report gives, when it grows past the refresh's; `null` for `program`. */
  linted: string[] | null = null;
  env: Record<string, string> = { ESLINT_USE_FLAT_CONFIG: "true" };
  /** The paths of each `lint` call, in order. */
  readonly calls: string[][] = [];
  /** Each refresh asked for, in order. */
  readonly refreshes: LintRefresh[] = [];
  /** The install fingerprint the pass reads (011 C11). */
  installed = "install-1";
  opened = 0;
  closed = 0;
  /** When set, `lint` waits for it before it answers. */
  gate: Promise<void> | null = null;
  /** D9: `inputs` rejects with this reason, as a config that does not load. */
  failInputs: string | null = null;
  /** D9: `lint` throws with this reason. */
  failLint: string | null = null;
  /** D9: `lint` resolves `LintOff` with this reason, as the third worker failure. */
  offOnLint: string | null = null;
  /** D9: the files `lint` gives `{ unknown }` for, with the reason. */
  readonly unknown = new Map<string, string>();
  /** Row 017-41: how many more `lint` calls give the file D3's guard timeout. */
  readonly timeOut = new Map<string, number>();
  /** Row 017-41: how many more `open` or `refresh` calls reject as a start budget that ran out. */
  hang = 0;
  /** Row 017-41: called with each `lint` call's paths before it answers. */
  beforeLint: ((paths: readonly string[]) => void) | null = null;
  /** The closure a lint report gives, when it grows past the refresh's; `null` for `closure`. */
  lintedClosure: string[] | null = null;
  /**
   * The worktree's root, when the fake reads its inputs as the worker does
   * (wave 1.7): the closure as modules loaded for the thread's life, the
   * config files again at `instance`, each program file once as
   * TypeScript's service reads it, until a lint call gives its text. The
   * walk reads every program file at each refresh.
   */
  root: string | null = null;
  private format: ObjectFormat = "sha1";
  private readonly modules = new Map<string, string>();
  private readonly typescript = new Map<string, string>();
  private walked = new Map<string, string>();

  /** Row 017-41: the rejection of a load the start budget ended, as `ThreadTimeout`. */
  private hung(): Promise<never> | null {
    if (this.hang <= 0) return null;
    this.hang--;
    return Promise.reject(Object.assign(new Error(HUNG), { timedOut: true }));
  }

  open(format: ObjectFormat = "sha1") {
    this.opened++;
    const hung = this.hung();
    if (hung !== null) return hung;
    this.format = format;
    this.modules.clear();
    this.typescript.clear();
    return Promise.resolve(this.declaration);
  }

  refresh(level: LintRefresh): Promise<LintSnapshot | { readonly off: string }> {
    this.refreshes.push(level);
    const hung = this.hung();
    if (hung !== null) return hung;
    if ("off" in this.declaration) return Promise.resolve(this.declaration);
    if (this.root !== null) this.reads(level);
    return Promise.resolve({ declaration: this.declaration, ...this.environment() });
  }

  /** What a refresh at `level` reads, as the worker reads it. */
  private reads(level: LintRefresh): void {
    if (level === "thread") {
      this.modules.clear();
      this.typescript.clear();
    }
    const configs = level === "instance" ? this.declarationFiles() : [];
    for (const path of this.closure) {
      if (this.modules.has(path) && !configs.includes(path)) continue;
      const blob = this.blobOf(path);
      if (blob !== null) this.modules.set(path, blob);
    }
    this.walked = new Map();
    for (const path of this.program) {
      const blob = this.blobOf(path);
      if (blob === null) continue;
      this.walked.set(path, blob);
      if (!this.typescript.has(path)) this.typescript.set(path, blob);
    }
  }

  private blobOf(path: string): string | null {
    try {
      return blobHash(readFileSync(join(this.root as string, path)), this.format);
    } catch {
      return null;
    }
  }

  inputs(paths: readonly string[]) {
    if (this.failInputs !== null) return Promise.reject(new Error(this.failInputs));
    const config = JSON.stringify({ rules: { off: [...this.off].sort() } });
    return Promise.resolve(
      new Map<string, LintFileInputs>(
        paths
          .filter((p) => this.extensions.has(extname(p)) && !this.declarationFiles().includes(p))
          .map((p) => [
            p,
            { config: this.configs.get(p) ?? config, wholeProgram: this.wholeProgram.has(p) },
          ]),
      ),
    );
  }

  async lint(files: readonly LintFile[]): Promise<LintRunReport | { readonly off: string }> {
    this.calls.push(files.map((f) => f.path));
    this.beforeLint?.(files.map((f) => f.path));
    // TypeScript's service is given the text of the program's files and the typed ones.
    for (const file of files) {
      const typed = this.program.includes(file.path) || this.wholeProgram.has(file.path);
      if (this.root !== null && file.blob !== undefined && typed) {
        this.typescript.set(file.path, file.blob);
      }
    }
    if (this.gate !== null) await this.gate;
    if (this.failLint !== null) throw new Error(this.failLint);
    if (this.offOnLint !== null) return { off: this.offOnLint };
    const result = (f: { readonly path: string; readonly text: string }): LintFileResult => {
      const timeOuts = this.timeOut.get(f.path) ?? 0;
      if (timeOuts > 0) {
        this.timeOut.set(f.path, timeOuts - 1);
        return { unknown: "timed out after 5 s", timedOut: true };
      }
      const unknown = this.unknown.get(f.path);
      return unknown === undefined ? { findings: this.findings(f.text) } : { unknown };
    };
    return {
      results: new Map(
        files.filter((f) => this.extensions.has(extname(f.path))).map((f) => [f.path, result(f)]),
      ),
      ...this.environment(),
      closure: this.lintedClosure ?? this.closure,
      program: this.linted ?? this.program,
    };
  }

  private environment() {
    const base = {
      closure: this.closure,
      packages: this.packages,
      program: this.program,
      env: this.env,
    };
    if (this.root === null) return base;
    const held = new Map<string, LintHeld>();
    for (const path of new Set([...this.modules.keys(), ...this.typescript.keys()])) {
      const typescript = this.typescript.get(path);
      const module = this.modules.get(path);
      held.set(path, {
        ...(typescript === undefined ? {} : { typescript }),
        others: module === undefined ? [] : [module],
      });
    }
    return { ...base, held, walked: this.walked };
  }

  close() {
    this.closed++;
    return Promise.resolve();
  }

  findings(text: string): LintFinding[] {
    return text.split("\n").flatMap((line, i) => {
      const rule = /^bad (\S+)/.exec(line)?.[1];
      if (rule === undefined || this.off.has(rule)) return [];
      return [
        {
          rule,
          message: `${rule} found`,
          severity: "error",
          line: i + 1,
          column: 1,
          lineHash: lineHash(line),
        },
      ];
    });
  }

  private declarationFiles(): readonly string[] {
    return "configFiles" in this.declaration ? this.declaration.configFiles : [];
  }
}

/** A fake oxlint (D11): it lints `.js` files as the fake ESLint does, with oxlint's declaration. */
export function fakeOxlint(): FakeProvider {
  const fake = new FakeProvider();
  fake.declaration = {
    tool: "oxlint",
    toolVersion: "1.90.0",
    providerVersion: 1,
    configFiles: [".oxlintrc.json"],
  };
  fake.closure = [];
  fake.packages = ["oxlint"];
  fake.env = {};
  return fake;
}

/** A worktree in `dir` with an ESLint config, written but not revised. */
export function lintTree(id = "w1", dir = commonDir()): FakeWorktree {
  return new FakeWorktree(id, dir).write("eslint.config.js", "export default [];\n");
}

/** The daemon's lint pass over `tree`, with what it reported, raised and logged. */
export function lintPass(
  tree: FakeWorktree,
  provider: LintProvider & { readonly installed?: string },
  over: Partial<LintPassOptions> & { policy?: () => Policy } = {},
) {
  const reports: LintPassReport[] = [];
  const errors: Error[] = [];
  const logs: string[] = [];
  let at = 1_000;
  const pass = createLintPass({
    worktreeId: tree.id,
    root: tree.root,
    commonDir: tree.commonDir,
    format: "sha1",
    source: tree.source,
    policy: () => LINT_ON,
    provider: () => provider,
    installed: () => Promise.resolve(provider.installed ?? "none"),
    now: () => (at += 10),
    log: (text) => logs.push(text),
    onError: (error) => errors.push(error),
    onPass: (report) => reports.push(report),
    ...over,
  });
  return { pass, reports, errors, logs, storePath: lintStorePath(tree.commonDir) };
}

/** Each file's outcome in `tree`, with `+stale` when it is stale. */
export function outcomes(store: LintStore, tree: FakeWorktree): Record<string, string> {
  return Object.fromEntries(
    store.states
      .list(tree.id)
      .map((s) => [s.check.path, s.stale ? `${s.outcome}+stale` : s.outcome]),
  );
}

/** Each file's transitions in `tree`, oldest first, as `kind +added -removed`. */
export function history(store: LintStore, tree: FakeWorktree, path: string): string[] {
  return store.transitions
    .history(tree.id, { kind: "lint", path, tool: "eslint" })
    .map((t) => describe(t.kind, t.added, t.removed));
}

function describe(
  kind: LintTransitionKind,
  added: readonly LintFinding[],
  removed: readonly LintFinding[],
): string {
  const rules = (sign: string, list: readonly LintFinding[]) =>
    list.map((f) => ` ${sign}${f.rule ?? "fatal"}`).join("");
  return `${kind}${rules("+", added)}${rules("-", removed)}`;
}

/** The lint store of `tree`'s common dir, opened by the test, closed after it. */
export function storeOf(tree: FakeWorktree): LintStore {
  return open(tree.commonDir);
}
