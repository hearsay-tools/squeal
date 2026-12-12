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

/** Whether `code` is a control character: C0, DEL, C1, or a Unicode line or paragraph separator. */
const control = (code: number): boolean =>
  code < 0x20 || (code >= 0x7f && code <= 0x9f) || code === 0x2028 || code === 0x2029;

/**
 * A file name as Squeal's output shows it (review 0.1.805 S3): as it is,
 * unless it holds a control character (a newline, a carriage return, a
 * terminal escape), which would break the line or steer the terminal; then
 * quoted as a JSON string, each such character escaped. Rendering only: the
 * evidence and every comparison keep the raw name.
 */
export function shownName(name: string): string {
  const codes = [...name].map((c) => c.codePointAt(0) ?? 0);
  if (!codes.some(control)) return name;
  // JSON escapes C0, quotes and backslashes; DEL, C1 and the separators are escaped here.
  return [...JSON.stringify(name)]
    .map((c) => {
      const code = c.codePointAt(0) ?? 0;
      return control(code) ? `\\u${code.toString(16).padStart(4, "0")}` : c;
    })
    .join("");
}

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

/** A process that withheld and was tied to no test file it knew (review 0.1.805 S2: no test is assumed). */
const UNTIED = "a process tied to no known test file (such as a setup step)";

/**
 * `ci record`'s line when its part is withheld whole: who started what,
 * that `ci export` can use no test file of the command, and what to do:
 * run the named test files outside the recorded command, and move a
 * process tied to no test file, or the setup step that runs it, out of it.
 */
export function withheldLine({ causes, files, unknownFile }: Withheld): string {
  const shown = files.slice(0, NAMED).map(shownName);
  const rest = files.length - shown.length;
  const named = [...shown, ...(rest > 0 ? [`${rest} more`] : [])];
  const who = listed(
    unknownFile
      ? [...named, files.length === 0 ? UNTIED : "a process tied to no known test file"]
      : named,
  );
  const them = files.length === 1 ? (shown[0] as string) : "those tests";
  const what =
    files.length === 0
      ? "move that process or setup step out of the recorded command"
      : unknownFile
        ? `run ${them} outside the recorded command, and move the other process or setup step out of it`
        : `run ${them} outside the recorded command`;
  return `${who} ${startedText(causes)}, so ci export can use no test file of this command; ${what}`;
}

/**
 * `ci export`'s reason for the files of a part withheld whole: true from the
 * part alone (`touched: "all"`), which names no process or test (review
 * 0.1.805 S2).
 */
export const WITHHELD_REASON =
  "whose recorded command started a process its recording could not follow (see ci record's log for details)";

/** `ci export`'s line for one such file. */
export const WITHHELD_FILE =
  "its recorded command started a process its recording could not follow";
