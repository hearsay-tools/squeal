import { appendFileSync } from "node:fs";
import { githubOutput, type ProofReport, SHOWN_PATHS } from "../core/ci/proof.js";
import { prove } from "../core/ci/proof-git.js";
import { compilesInputGlobs } from "../core/daemon/policy.js";
import { findWorktreeRoot } from "../core/fs/git-layout.js";
import type { CliIo } from "./main.js";

export const PROOF_USAGE =
  "usage: squeal ci proof [--head <commit>] --against <commit>... [--ignore <glob>...] [--no-config-ignore] [--export <file|ref>...] [--json] [--github-output] [--exit-code]\n";

interface ProofArgs {
  readonly head: string;
  readonly against: readonly string[];
  readonly ignore: readonly string[];
  readonly configIgnore: boolean;
  readonly exports: readonly string[];
  readonly json: boolean;
  readonly githubOutput: boolean;
  readonly exitCode: boolean;
}

/** The options that take one value each time they are given. */
const VALUED = ["--head", "--against", "--ignore", "--export"] as const;
type Valued = (typeof VALUED)[number];

/**
 * `squeal ci proof` (spec 018 D41): whether `--head` (default `HEAD`) has
 * the tree of a `--against` commit, apart from paths `ci.proof.ignore` and
 * `--ignore` leave out and nothing a test reads (the guard). Exit 0 whether
 * proven or not (D20.2); with `--exit-code`, 1 when not proven; 2 on a usage
 * error. `--github-output` appends `proven`, `matched_commit` and
 * `diff_count` to `$GITHUB_OUTPUT`.
 */
export async function ciProofCommand(args: readonly string[], io: CliIo): Promise<number> {
  const parsed = parseProof(args);
  if ("error" in parsed) {
    io.stderr(`squeal ci proof: ${parsed.error}\n${PROOF_USAGE}`);
    return 2;
  }
  const say = (text: string) => io.stderr(`squeal ci proof: ${text}\n`);
  const cwd = io.cwd ?? process.cwd();
  let report: ProofReport;
  try {
    const root = findWorktreeRoot(cwd);
    report =
      root === null
        ? notProven(`${cwd} is not inside a git worktree; nothing proven`)
        : await prove({ root, cwd, ...parsed });
  } catch (error) {
    report = notProven(
      `could not prove (${error instanceof Error ? error.message : error}); nothing proven`,
    );
  }
  for (const warning of report.warnings) say(warning);
  if (parsed.githubOutput) writeGithubOutput(report, io, say);
  io.stdout(parsed.json ? `${JSON.stringify(report, null, 2)}\n` : text(report));
  return parsed.exitCode && !report.proven ? 1 : 0;
}

function notProven(warning: string): ProofReport {
  return {
    format: "squeal-ci-proof/1",
    proven: false,
    head: null,
    matchedCommit: null,
    comparedCommit: null,
    guardCoverage: null,
    ignoredChangedPaths: [],
    treeDiffPaths: [],
    diffCount: 0,
    candidates: [],
    warnings: [warning],
  };
}

function writeGithubOutput(report: ProofReport, io: CliIo, say: (text: string) => void): void {
  const file = (io.env ?? process.env).GITHUB_OUTPUT;
  if (file === undefined || file === "") {
    say("--github-output: GITHUB_OUTPUT is not set; wrote no outputs");
    return;
  }
  try {
    appendFileSync(file, githubOutput(report));
  } catch (error) {
    say(`--github-output: cannot append to ${file} (${(error as Error).message})`);
  }
}

function text(report: ProofReport): string {
  const short = (sha: string | null) => (sha === null ? "?" : sha.slice(0, 8));
  const lines: string[] = [];
  const ignored = report.ignoredChangedPaths.length;
  if (report.proven) {
    lines.push(
      `Proven: ${short(report.head)} has the tree of ${short(report.matchedCommit)} apart from ${ignored} ignored path${ignored === 1 ? "" : "s"} (guard: ${report.guardCoverage}).`,
    );
  } else if (report.comparedCommit === null) {
    lines.push("Not proven: no --against commit could be compared.");
  } else {
    lines.push(
      `Not proven: ${report.diffCount} path${report.diffCount === 1 ? "" : "s"} differ from the closest commit, ${short(report.comparedCommit)} (guard: ${report.guardCoverage}).`,
    );
    for (const path of report.treeDiffPaths.slice(0, 20)) lines.push(`  ${path}`);
    const more = report.diffCount - Math.min(20, report.treeDiffPaths.length);
    if (more > 0) lines.push(`  and ${more} more (--json lists up to ${SHOWN_PATHS})`);
  }
  for (const c of report.candidates) {
    if (c.status === "unavailable" || c.status === "refused")
      lines.push(`${c.against}: ${c.status}, ${c.reason}`);
  }
  return `${lines.join("\n")}\n`;
}

function parseProof(args: readonly string[]): ProofArgs | { readonly error: string } {
  const values: Record<Valued, string[]> = {
    "--head": [],
    "--against": [],
    "--ignore": [],
    "--export": [],
  };
  const flags = { json: false, githubOutput: false, exitCode: false, configIgnore: true };
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    const name = VALUED.find((option) => arg === option || arg.startsWith(`${option}=`));
    if (name !== undefined) {
      const value = arg === name ? args[++i] : arg.slice(name.length + 1);
      if (value === undefined || value === "" || value.startsWith("--")) {
        return { error: `${name} takes a value` };
      }
      values[name].push(value);
    } else if (arg === "--json") flags.json = true;
    else if (arg === "--github-output") flags.githubOutput = true;
    else if (arg === "--exit-code") flags.exitCode = true;
    else if (arg === "--no-config-ignore") flags.configIgnore = false;
    else return { error: `unknown argument "${arg}"` };
  }
  if (values["--head"].length > 1) return { error: "--head is given more than once" };
  if (values["--against"].length === 0) return { error: "names no --against commit" };
  const problem = compilesInputGlobs(values["--ignore"]);
  if (problem !== null) return { error: `--ignore: ${problem}` };
  return {
    head: values["--head"][0] ?? "HEAD",
    against: values["--against"],
    ignore: values["--ignore"],
    exports: values["--export"],
    ...flags,
  };
}
