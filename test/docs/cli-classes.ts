/**
 * Row 005-167 (spec 005 D6 as amended 2026-12-13): what the CLI registers
 * that `reference/commands.json` leaves out on purpose. Each list is
 * checked both ways by `cli-compare.ts`: an entry the CLI no longer has is
 * stale and fails like a missing one.
 */

/** A command path only Squeal or its plugins start, with the flags its parser takes. */
export interface InternalPath {
  readonly startedBy: string;
  readonly flags: readonly string[];
}

/** Internal protocol commands: registered and dispatched, never in the catalog. */
export const INTERNAL: Readonly<Record<string, InternalPath>> = {
  daemon: { startedBy: "the hooks, through `squeal start`", flags: ["--await-lock"] },
  "runner-host": { startedBy: "the daemon", flags: ["--runner", "--tree", "--nice"] },
  "store-process": { startedBy: "a daemon (spec 021 D22)", flags: ["--store"] },
  "remote-tunnel": {
    startedBy: "an Agent37 machine's SSH ProxyCommand (spec 026 D12.6)",
    flags: ["--api-key-env", "--host", "--port", "--proxy", "--proxy-env", "--no-proxy"],
  },
  "codex-runtime ensure": {
    startedBy: "the fixed Codex plugin's hooks",
    flags: ["--plugin-root", "--data"],
  },
  "codex-runtime update": {
    startedBy: "the fixed Codex plugin and `squeal update`",
    flags: ["--plugin-root", "--data", "--tag", "--background"],
  },
  "codex-runtime status": {
    startedBy: "the fixed Codex plugin",
    flags: ["--plugin-root", "--data", "--json"],
  },
  "ci endpoints-child": { startedBy: "`squeal ci record` (row 018-67)", flags: [] },
};

/**
 * Hidden compatibility aliases and the catalog path each stands for. An
 * alias of a command with subcommands covers its subcommands too.
 */
export const ALIASES: Readonly<Record<string, string>> = {
  reach: "impact",
  remote: "pools",
  help: "--help",
  "-h": "--help",
  "-v": "--version",
};

/** Files that dispatch on a subcommand word, the command they serve and its variable. */
export const DISPATCHERS: Readonly<Record<string, { command: string; variable: string }>> = {
  "src/cli/ci.ts": { command: "ci", variable: "sub" },
  "src/cli/remote.ts": { command: "pools", variable: "sub" },
  "src/cli/codex/runtime.ts": { command: "codex-runtime", variable: "action" },
};

/** Files that destructure `args` the same way for a positional, not a subcommand. */
export const NOT_DISPATCHERS: Readonly<Record<string, string>> = {
  "src/cli/daemon.ts": "root",
};

/** Why a flag literal in a CLI file is not one of Squeal's own flags. */
export type ForeignKind =
  /** Another program's flag Squeal passes on: git, Node, ssh, curl, tsc, a harness CLI. */
  | "tool"
  /** A Squeal flag one command passes to another it calls. */
  | "passed"
  /** A flag the parser names only to refuse it with a pointer to the right one. */
  | "refused";

export interface ForeignFlags {
  readonly kind: ForeignKind;
  /** The program or command the flags belong to. */
  readonly of: string;
  readonly flags: readonly string[];
}

/**
 * Flag literals in CLI files that are not the flags of a command whose
 * code reaches the file. The test fails on a literal outside both, so a
 * parser flag added without its catalog entry, help or not, is named.
 */
// Node's own test flag is written as a template so `test/version-sensitive.test.ts`
// does not read this file as one that runs node:test.
export const FOREIGN: Readonly<Record<string, readonly ForeignFlags[]>> = {
  "src/cli/code-gate-parent.ts": [{ kind: "tool", of: "ps", flags: ["-A", "-o"] }],
  "src/cli/exec-ssh.ts": [{ kind: "tool", of: "ssh", flags: ["-T", "-o", "-t"] }],
  "src/cli/node-test-seed.ts": [
    {
      kind: "tool",
      of: "node, in package.json test scripts init seeds from",
      flags: [
        "--conditions",
        "--disable-warning",
        "--env-file",
        "--env-file-if-exists",
        "--experimental-config-file",
        "--experimental-loader",
        "--import",
        "--input-type",
        "--loader",
        "--redirect-warnings",
        "--require",
        `--${"test"}`,
        "--test-concurrency",
        "--test-coverage-exclude",
        "--test-coverage-include",
        "--test-global-setup",
        "--test-isolation",
        "--test-name-pattern",
        "--test-reporter",
        "--test-reporter-destination",
        "--test-shard",
        "--test-skip-pattern",
        "--test-timeout",
        "--title",
        "--unhandled-rejections",
        "--watch-path",
        "-C",
        "-r",
      ],
    },
  ],
  "src/cli/proof-locate.ts": [
    {
      kind: "tool",
      of: "git",
      flags: ["--exclude-standard", "--name-only", "--no-renames", "--others", "-z"],
    },
  ],
  "src/cli/remove.ts": [{ kind: "tool", of: "git", flags: ["--porcelain", "-z"] }],
  "src/cli/run-group-base.ts": [
    {
      kind: "tool",
      of: "git",
      flags: ["--exclude-standard", "--name-only", "--no-renames", "--others", "-z"],
    },
  ],
  "src/cli/status-at-assemble.ts": [{ kind: "tool", of: "git", flags: ["-s"] }],
  "src/cli/status-at-call-sides.ts": [
    { kind: "tool", of: "git", flags: ["--name-only", "--no-renames", "-z"] },
  ],
  "src/cli/status-at-commit-rows.ts": [
    { kind: "tool", of: "git", flags: ["--name-only", "--no-renames", "-z"] },
  ],
  "src/cli/status-at-dirty.ts": [
    {
      kind: "tool",
      of: "git",
      flags: ["--exclude-standard", "--name-only", "--no-renames", "--others", "-z"],
    },
  ],
  "src/cli/status-at-next.ts": [{ kind: "tool", of: "git", flags: ["--no-optional-locks", "-z"] }],
  "src/cli/status-at-refs.ts": [{ kind: "tool", of: "git", flags: ["-e"] }],
  "src/cli/status-at-run-select.ts": [
    { kind: "tool", of: "git", flags: ["--name-only", "--no-renames", "-z"] },
  ],
  "src/cli/status-at.ts": [
    {
      kind: "refused",
      of: "squeal status --at, which points at --wait (row 023-40)",
      flags: ["--timeout"],
    },
  ],
  "src/cli/update.ts": [
    {
      kind: "tool",
      of: "install.sh, the harness to update",
      flags: ["--antigravity", "--opencode", "--pi"],
    },
    { kind: "tool", of: "curl", flags: ["-fsSL", "-o"] },
  ],
  "src/cli/warmup.ts": [
    { kind: "passed", of: "squeal run, which warmup calls", flags: ["--all", "--wait"] },
  ],
  "src/cli/setup/block.ts": [
    { kind: "tool", of: "git", flags: ["--cached", "--exclude-standard", "--others", "-z"] },
  ],
  "src/cli/setup/build-outputs.ts": [
    {
      kind: "tool",
      of: "tsc and bundlers in package.json scripts",
      flags: ["--outDir", "--outdir", "--project", "-o", "-p"],
    },
  ],
  "src/cli/setup/flow.ts": [
    {
      kind: "tool",
      of: "git",
      flags: ["--name-only", "--no-index", "--porcelain", "--stat", "-C"],
    },
    { kind: "passed", of: "squeal init, which setup calls", flags: ["--trust"] },
  ],
  "src/cli/setup/repo.ts": [
    {
      kind: "tool",
      of: "git",
      flags: [
        "--directory",
        "--exclude-standard",
        "--ignored",
        "--no-index",
        "--others",
        "--porcelain",
        "--stdin",
        "-z",
      ],
    },
    { kind: "tool", of: "vitest list", flags: ["--filesOnly", "--json"] },
  ],
};

/** Flags a command's own or parser file reads that are not that command's own. */
export interface NotOwn {
  readonly flags: readonly string[];
  readonly why: string;
}

/**
 * By command, then file: flags in a file `parserFiles` counts as the
 * command's own that the command does not take, each with why.
 */
export const NOT_OWN: Readonly<Record<string, Readonly<Record<string, NotOwn>>>> = {};
