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

/** `status`, `status --full` and `status --notes` on one recipe, each a gap of `stdout`. */
function textForms(id: string, spec: string): Record<string, Gap> {
  const gap: Gap = { spec, fails: ["stdout"] };
  return Object.fromEntries(
    ["text", "full", "notes"].map((form) => [`cli/status-${form}-${id}`, gap]),
  );
}

/**
 * Row 032-22: in a Codex shell without `PLUGIN_ROOT` and in a Pi or OpenCode
 * session, status text names the CLI by the running bundle's path (and Pi's
 * and OpenCode's Node). The test runs TypeScript from source, a wrapper runs
 * the committed bundle, and the Rust binary names itself.
 */
const COMMAND_PATH_GAPS: Readonly<Record<string, Gap>> = Object.fromEntries(
  ["codex-bundle", "pi", "opencode-session"].map((id) => [
    `cli/status-text-${id}`,
    { spec: "the command path is decided at cutover (spec 032 D12 Wave 11)", fails: ["stdout"] },
  ]),
);

export const BINARY_GAPS: BinaryGaps = {
  rust: {
    // TypeScript migrates an older code.sqlite in place and answers; Rust writes no store before
    // cutover and prints what a newer or corrupt one prints (wave 12).
    "cli/code-code-store-older": {
      spec: "032 D8 (until cutover, wave 12)",
      fails: ["exit code", "stdout"],
    },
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
    // Row 032-22: text `status` reads the same snapshot, so its forms share the gaps above.
    ...textForms("code-store-older", "032 D8 (until cutover, wave 12)"),
    ...textForms("lint-store-older", "032 D8 (until cutover, wave 12)"),
    ...textForms("shared-node-differs", "032 D10 (pinned-Node probe, wave 5)"),
    ...COMMAND_PATH_GAPS,
    // Rows 018-108, 018-109 and 018-110 for spec 032 D13: `ci` answers in TypeScript only.
    "cli/ci-export-withheld-shard": {
      spec: "ci commands not in Rust yet (spec 032 rust-parity row)",
      fails: ["exit code", "stdout"],
    },
    "cli/ci-export-withheld-all": {
      spec: "ci commands not in Rust yet (spec 032 rust-parity row)",
      fails: ["exit code", "stdout"],
    },
    // Row 005-164 for spec 032 D13: `checks` answers in TypeScript only until row 032-56.
    "cli/checks-rejected-only": {
      spec: "checks not in Rust yet (row 032-56)",
      fails: ["exit code", "stdout"],
    },
    "cli/checks-rejected-mixed": {
      spec: "checks not in Rust yet (row 032-56)",
      fails: ["exit code", "stdout"],
    },
  },
  // The reference: the bundle meets every contract it is built from, but names its own path.
  typescript: { ...COMMAND_PATH_GAPS },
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
