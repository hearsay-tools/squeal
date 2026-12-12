import { accepted, type Gap, type Verdict, verdictOf } from "../kit/verdicts.js";

/*
 * Spec 032 D6: the contract tests a binary named by `SQUEAL_BIN` is
 * documented not to meet, per binary, as spec 016's gaps. A listed gap
 * that passes reads `UNEXPECTED PASS` and fails, so the list cannot go
 * stale: a gap that closes is unlisted in the commit that closes it.
 */

/** The binaries `SQUEAL_BIN` names: the Rust `squeal`, or a wrapper around the TypeScript bundle. */
export type Binary = "rust" | "typescript";

/** By binary, a contract test's id (`cli/<case>`) to its gap. */
export type BinaryGaps = Readonly<Record<Binary, Readonly<Record<string, Gap>>>>;

export const BINARY_GAPS: BinaryGaps = {
  rust: {
    // TypeScript migrates an older code.sqlite in place and answers; Rust writes no store before
    // cutover and prints what a newer or corrupt one prints (wave 12).
    "cli/code-code-store-older": {
      spec: "032 D8 (until cutover, wave 12)",
      fails: ["exit code", "stdout"],
    },
    // The no-daemon notice of text `code` runs `git status`; Slice 1 spawns nothing (wave 3).
    "cli/code-dead-daemon-hashes": { spec: "032 D10 (notice, wave 3)", fails: ["stdout"] },
    // TypeScript's status migrates an older code.sqlite or lint.sqlite and gives its block; Rust
    // reads without migrating: no code block, and the lint block's unreadable line.
    "cli/status-json-code-store-older": {
      spec: "032 D8 (until cutover, wave 12)",
      fails: ["stdout"],
    },
    "cli/status-json-lint-store-older": {
      spec: "032 D8 (until cutover, wave 12)",
      fails: ["stdout"],
    },
    // `sharedOf` reads the project's pinned Node when the newest import's Node differs
    // (`pinnedNode`, which may start Node binaries); Slice 1 spawns nothing: Rust leaves `node` out.
    "cli/status-json-shared-node-differs": {
      spec: "032 D10 (pinned-Node probe, wave 5)",
      fails: ["stdout"],
    },
    // A file `status` cannot read throws in TypeScript, which prints Node's error with its path
    // (`EACCES: permission denied, open '<path>'`); presence's `io::Error` carries no path, so
    // Rust prints the same reason and exit code with its own text (squeal-status NOTES).
    "cli/status-json-unreadable-head": {
      spec: "032 D10 (a thrown error's text, row 032-08 NOTES)",
      fails: ["stdout"],
    },
  },
  // The reference: the bundle meets every contract it is built from.
  typescript: {},
};

/**
 * The binary `SQUEAL_BIN` names, from `SQUEAL_BIN_KIND`: `typescript` for a
 * wrapper around the bundle, else `rust`, the binary the `Rust` job builds.
 */
export function binaryOf(env: NodeJS.ProcessEnv = process.env): Binary {
  return env.SQUEAL_BIN_KIND === "typescript" ? "typescript" : "rust";
}

export interface Judged {
  readonly verdict: Verdict;
  /** The spec line of a listed gap. */
  readonly known: string | undefined;
  readonly accepted: boolean;
  /** The verdict, then the failed lines, for a failure message. */
  readonly message: string;
}

/** The verdict of contract test `id` on `binary`: `failed` holds the failed assertions' lines. */
export function judge(
  id: string,
  binary: Binary,
  failed: readonly string[],
  errored: boolean,
  gaps: BinaryGaps = BINARY_GAPS,
): Judged {
  const gap = Object.hasOwn(gaps[binary], id) ? gaps[binary][id] : undefined;
  const verdict = verdictOf(failed, errored, gap);
  const listed = gap === undefined ? "" : ` (listed gap: ${gap.spec})`;
  return {
    verdict,
    known: gap?.spec,
    accepted: accepted(verdict),
    message: [`${verdict} ${id} × ${binary}${listed}`, ...failed].join("\n"),
  };
}
