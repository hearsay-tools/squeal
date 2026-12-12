import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";

/*
 * Spec 018 D8 (row 018-110): why a recorded command's part was withheld
 * whole. A hooked process that starts a child or Worker it cannot follow
 * withholds every path (`children.cjs`, `evidence.cjs` `withholdAll`; row
 * 018-23), so `ci export` can use none of the part's test files. Its line
 * in the evidence says why (`c`) and the test file it ran (`f`), when it
 * knew it; `ci record` names them (`withheldLine`), and `ci export` counts
 * the part's files under that reason (`WITHHELD_REASON`). The rule itself
 * stays as D8 states it.
 */

/**
 * Why a hooked process withheld every path. `foreign`: it started a child
 * or Worker whose env names another recording (a test that runs `squeal ci
 * record` itself); `unhooked`: a Worker that starts without the hooks;
 * `unknown`: a line that does not say.
 */
export type WithholdCause = "foreign" | "unhooked" | "unknown";

/** Why every path is touched (`touched: "all"`), from the processes that withheld. */
export interface Withheld {
  /** Each cause a process gave, sorted. */
  readonly causes: readonly WithholdCause[];
  /** The test files those processes ran, relative to the root, sorted. */
  readonly files: readonly RelativePath[];
  /** Whether a process that withheld knew no test file. */
  readonly unknownFile: boolean;
}

/** The fields of an evidence line `withheldOf` reads. */
interface WithholdLine {
  readonly t?: readonly unknown[];
  readonly c?: unknown;
  readonly f?: unknown;
}

const CAUSES: ReadonlySet<string> = new Set(["foreign", "unhooked"]);

/** The `Withheld` of `lines`' whole-run withholds (`t` holds `""`); `undefined` when none. */
export function withheldOf(lines: readonly WithholdLine[]): Withheld | undefined {
  const causes = new Set<WithholdCause>();
  const files = new Set<RelativePath>();
  let unknownFile = false;
  for (const line of lines) {
    if (!(line.t ?? []).includes("")) continue;
    const cause = typeof line.c === "string" && CAUSES.has(line.c) ? line.c : "unknown";
    causes.add(cause as WithholdCause);
    if (typeof line.f === "string" && line.f !== "") files.add(line.f);
    else unknownFile = true;
  }
  if (causes.size === 0) return undefined;
  return { causes: [...causes].sort(compare), files: [...files].sort(compare), unknownFile };
}

/** Test files `withheldLine` names; the count says the rest. */
const NAMED = 3;

/** `names` as a list: `a`, `a and b`, `a, b and c`. */
const listed = (names: readonly string[]): string =>
  names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

/** What the processes that withheld started, by their one cause, and that the recording cannot follow it. */
function startedText(causes: readonly WithholdCause[]): string {
  const [only, ...more] = causes;
  if (more.length === 0 && only === "foreign")
    return "started a process under another squeal ci record, which this recording cannot follow";
  if (more.length === 0 && only === "unhooked")
    return "started a Worker whose NODE_OPTIONS runs a --require ahead of Squeal's hooks, which this recording cannot follow";
  return "started a process this recording cannot follow";
}

/**
 * `ci record`'s line when its part is withheld whole: who started what,
 * that `ci export` can use no test file of the command, and what to do.
 */
export function withheldLine({ causes, files, unknownFile }: Withheld): string {
  const shown = files.slice(0, NAMED);
  const rest = files.length - shown.length;
  const named = [...shown, ...(rest > 0 ? [`${rest} more`] : [])];
  const unknown = "a process of no known test file";
  const who = listed(unknownFile ? [...named, unknown] : named);
  const them = files.length === 1 ? (files[0] as string) : "those tests";
  const what =
    files.length === 0
      ? "the test that starts it"
      : unknownFile
        ? `${them}, and the test that starts the other,`
        : them;
  return `${who} ${startedText(causes)}, so ci export can use no test file of this command; run ${what} outside the recorded command`;
}

/** `ci export`'s reason for the files of a part withheld whole. */
export const WITHHELD_REASON =
  "whose shard withheld all its evidence (a test there started a process its recording could not follow; ci record's log names it)";
