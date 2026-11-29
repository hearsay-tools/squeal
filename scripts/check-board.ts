import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/*
 * Repository check (row 010-40, #317): the board stays an index plus per-state files.
 *
 *   1. `docs/board.md` is at most 100,000 bytes, and holds no task-table row and no `**Released`
 *      paragraph;
 *   2. a file under `docs/board/active/` holds no finished row;
 *   3. a file under `docs/board/proposed/` or `docs/board/approved/` holds exactly one row, its
 *      status starts with the directory's state, and the file is named after the row's key;
 *   4. every file under `docs/board/active/` is linked from `docs/board.md`, and every relative
 *      link in `docs/board.md` names a file that exists;
 *   5. `docs/board/` holds only the four state directories.
 *
 * A row is finished by the rule of `research/probes/issue-317/board-split.py` (spec 010), kept in
 * step with it: the status cell starts `done`, `dropped`, `released`, `superseded` or `closed`, or
 * its current state (before any `was:`) says the row moved to another row and not only in part;
 * `open until` keeps it open. Self-contained so Node runs it with type stripping:
 *
 *   node --experimental-strip-types scripts/check-board.ts
 */

export const BOARD = "docs/board.md";
export const BOARD_DIR = "docs/board";
export const MAX_BOARD_BYTES = 100_000;
const STATES = ["active", "proposed", "approved", "archived"] as const;

const FINISHED_START = /^(done|dropped|released|superseded|closed)\b/;
const MOVED =
  /\b(moved (to|into) rows?|taken as rows?|merged into|approved as rows?|approved for (research|build) \(rows?)\b/;
const PART = /\bpart\b/;
const SEPARATOR = /^\|(\s*:?-+:?\s*\|)+\s*$/;
const ROW_KEY = /^\|\s*(gh-\d+|\d{3}-\d+[a-z]?)\s/;
const LINK = /\]\(([^)\s]+)\)/g;

export interface BoardReport {
  problems: string[];
  files: number;
  rows: number;
}

export interface Row {
  line: number;
  cells: string[];
  status: string;
}

/** Cells of a table line, split at unescaped pipes. */
export function cells(line: string): string[] {
  return line
    .trim()
    .split(/(?<!\\)\|/)
    .slice(1, -1)
    .map((cell) => cell.trim());
}

/** The current state of a status cell: no leading Markdown, lower case, before `was:`. */
function current(status: string): { all: string; head: string } {
  const all = status.replace(/^[`* ]+/, "").toLowerCase();
  return { all, head: all.split("was:")[0] ?? "" };
}

export function isFinished(status: string): boolean {
  const { all, head } = current(status);
  if (head.includes("open until")) return false;
  if (FINISHED_START.test(all)) return true;
  return MOVED.test(head) && !PART.test(head);
}

/** Rows of every table whose header has a `Status` cell; a heading ends the table's header. */
export function taskRows(text: string): Row[] {
  const rows: Row[] = [];
  let status = -1;
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("#")) status = -1;
    if (!line.startsWith("|")) return;
    const row = cells(line);
    if (row.includes("Status")) {
      status = row.indexOf("Status");
      return;
    }
    if (SEPARATOR.test(line)) return;
    if (status < 0) {
      if (ROW_KEY.test(line)) rows.push({ line: index + 1, cells: row, status: row[1] ?? "" });
      return;
    }
    rows.push({ line: index + 1, cells: row, status: row[status] ?? "" });
  });
  return rows;
}

const keyOf = (row: Row) => (row.cells[0] ?? "").split(/\s+/)[0]?.replace(/:$/, "") ?? "";
const firstWord = (status: string) => /^[a-z]+/.exec(current(status).all)?.[0] ?? "(none)";

function markdownFiles(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => name.endsWith(".md"))
    .sort();
}

function checkIndex(root: string, problems: string[]): void {
  const path = join(root, BOARD);
  if (!existsSync(path)) {
    problems.push(`${BOARD}: missing; it is the board's index`);
    return;
  }
  const text = readFileSync(path, "utf8");
  const bytes = Buffer.byteLength(text);
  if (bytes > MAX_BOARD_BYTES) {
    problems.push(
      `${BOARD}:1: ${bytes} bytes, over ${MAX_BOARD_BYTES}; keep it an index and move rows and notes into ${BOARD_DIR}/`,
    );
  }
  for (const row of taskRows(text)) {
    problems.push(
      `${BOARD}:${row.line}: holds task row ${keyOf(row)}; move it to ${BOARD_DIR}/active/<spec>.md, or to archived/ when finished`,
    );
  }
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("**Released")) {
      problems.push(
        `${BOARD}:${index + 1}: holds a release paragraph; move it to ${BOARD_DIR}/archived/releases.md`,
      );
    }
  });
  const linked = new Set<string>();
  text.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(LINK)) {
      const target = (match[1] ?? "").split("#")[0] ?? "";
      if (target === "" || /^[a-z]+:/i.test(target)) continue;
      const file = resolve(dirname(path), target);
      linked.add(file);
      if (!existsSync(file)) {
        problems.push(
          `${BOARD}:${index + 1}: links ${target}, which does not exist; fix the path or drop the link`,
        );
      }
    }
  });
  for (const name of markdownFiles(join(root, BOARD_DIR, "active"))) {
    if (!linked.has(resolve(root, BOARD_DIR, "active", name))) {
      problems.push(
        `${BOARD_DIR}/active/${name}: not linked from ${BOARD}; add \`- [<title>](board/active/${name})\` under "Open rows"`,
      );
    }
  }
}

function checkActive(root: string, problems: string[]): number {
  let count = 0;
  for (const name of markdownFiles(join(root, BOARD_DIR, "active"))) {
    const file = `${BOARD_DIR}/active/${name}`;
    for (const row of taskRows(readFileSync(join(root, file), "utf8"))) {
      count += 1;
      if (!isFinished(row.status)) continue;
      problems.push(
        `${file}:${row.line}: row ${keyOf(row)} is finished (${firstWord(row.status)}); move it to ${BOARD_DIR}/archived/${name} under its wave heading`,
      );
    }
  }
  return count;
}

function checkTriage(root: string, state: "proposed" | "approved", problems: string[]): number {
  let count = 0;
  for (const name of markdownFiles(join(root, BOARD_DIR, state))) {
    const file = `${BOARD_DIR}/${state}/${name}`;
    const rows = taskRows(readFileSync(join(root, file), "utf8"));
    count += rows.length;
    if (rows.length !== 1) {
      problems.push(
        `${file}:1: holds ${rows.length} rows; a ${state} file holds one Triage row, named after its key`,
      );
      continue;
    }
    const [row] = rows as [Row];
    const key = keyOf(row);
    if (`${key}.md` !== name) {
      problems.push(`${file}:${row.line}: the row's key is ${key}; git mv it to ${key}.md`);
    }
    if (isFinished(row.status)) {
      problems.push(
        `${file}:${row.line}: row ${key} is finished; move the row to ${BOARD_DIR}/archived/triage.md and delete this file`,
      );
    } else if (!current(row.status).all.startsWith(state)) {
      const word = firstWord(row.status);
      const to =
        word === "proposed" || word === "approved"
          ? `git mv it to ${BOARD_DIR}/${word}/${name}`
          : `move the row to its spec's ${BOARD_DIR}/active/ file, or to active/triage.md`;
      problems.push(`${file}:${row.line}: status starts \`${word}\`, not \`${state}\`; ${to}`);
    }
  }
  return count;
}

export function boardReport(root: string): BoardReport {
  const problems: string[] = [];
  checkIndex(root, problems);
  const dir = join(root, BOARD_DIR);
  let files = 0;
  if (existsSync(dir)) {
    for (const name of readdirSync(dir).sort()) {
      if (
        !(STATES as readonly string[]).includes(name) ||
        !statSync(join(dir, name)).isDirectory()
      ) {
        problems.push(
          `${BOARD_DIR}/${name}: not a board state; the board holds only ${STATES.map((s) => `${s}/`).join(", ")}`,
        );
      } else {
        files += markdownFiles(join(dir, name)).length;
      }
    }
  }
  const rows =
    checkActive(root, problems) +
    checkTriage(root, "proposed", problems) +
    checkTriage(root, "approved", problems);
  return { problems, files, rows };
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const report = boardReport(process.cwd());
  for (const problem of report.problems) console.error(`board: ${problem}`);
  if (report.problems.length > 0) {
    console.error(
      `board: ${report.problems.length} problem(s); the layout is in ${BOARD}, "Layout"`,
    );
    process.exit(1);
  }
  console.log(`board: ${report.files} files, ${report.rows} open and Triage rows, ok`);
}
