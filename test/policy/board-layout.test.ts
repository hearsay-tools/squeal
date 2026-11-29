import { rmSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { boardReport, isFinished, MAX_BOARD_BYTES } from "../../scripts/check-board.js";
import { REPO_ROOT } from "../../src/harness/build.js";
import { tempDir, writeFile } from "../hash/git-repo.js";

// Row 010-40 (#317): the board is an index plus per-state files, and `pnpm run check:board`
// fails an edit that breaks the layout. Each fixture below breaks one rule of a good tree.
const HEADER = "| Task | Status | Scope | Done when |\n|---|---|---|---|\n";
const table = (...rows: string[]) => HEADER + rows.map((row) => `${row}\n`).join("");
const row = (key: string, status: string) => `| ${key} a task | ${status} | scope | done when |`;

const GOOD: Record<string, string> = {
  "docs/board.md":
    "# Board\n\n## Open rows\n\n- [Feature 011: core](board/active/011-core.md)\n\n" +
    "## Finished rows\n\n- [Feature 011: core](board/archived/011-core.md)\n",
  "docs/board/active/011-core.md": `# Open rows\n\n### Wave 1\n\n${table(
    row("011-01", "planned"),
    row("011-02", "repair released 0.1.664 by row 011-429; open until CI evidence; was: approved"),
    row("011-03", "approved (the human); was: moved to row 011-273"),
    row("011-04", "the `x` part moved to row 011-439; open"),
  )}`,
  "docs/board/archived/011-core.md": `# Finished rows\n\n### Wave 1\n\n${table(row("011-00", "done"))}`,
  "docs/board/proposed/gh-1.md": `# gh-1 a task\n\n${table(row("gh-1", "proposed (triaged)"))}`,
  "docs/board/approved/gh-2.md": `# gh-2 a task\n\n${table(row("gh-2", "approved (the human, 2026-11-29)"))}`,
};

let cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups) cleanup();
  cleanups = [];
});

/** The problems of the good tree with `change` applied: a file's new text, or null to delete it. */
function problems(change: Record<string, string | null> = {}): string[] {
  const dir = tempDir("squeal-board-layout-");
  cleanups.push(dir.cleanup);
  for (const [path, text] of Object.entries({ ...GOOD, ...change })) {
    if (text !== null) writeFile(dir.path, path, text);
    else rmSync(join(dir.path, path), { force: true });
  }
  return boardReport(dir.path).problems;
}

describe("boardReport", () => {
  it("passes a good tree, with open rows that only look finished", () => {
    expect(problems()).toEqual([]);
  });

  it.each([
    [
      "an index over the byte limit",
      { "docs/board.md": `${GOOD["docs/board.md"]}${"x".repeat(MAX_BOARD_BYTES)}\n` },
      "docs/board.md:1: 100",
    ],
    [
      "a task row in the index",
      { "docs/board.md": `${GOOD["docs/board.md"]}\n${table(row("011-09", "planned"))}` },
      "docs/board.md:13: holds task row 011-09; move it to docs/board/active/<spec>.md",
    ],
    [
      "a release paragraph in the index",
      {
        "docs/board.md": `${GOOD["docs/board.md"]}\n**Released 0.1.700** (coordinator x): notes.\n`,
      },
      "docs/board.md:11: holds a release paragraph; move it to docs/board/archived/releases.md",
    ],
    [
      "a finished row in an active file",
      {
        "docs/board/active/011-core.md": `${GOOD["docs/board/active/011-core.md"]}${row("011-05", "done (0.1.700)")}\n`,
      },
      "docs/board/active/011-core.md:11: row 011-05 is finished (done); move it to docs/board/archived/011-core.md",
    ],
    [
      "a proposed file whose row the human approved",
      { "docs/board/proposed/gh-1.md": `# gh-1\n\n${table(row("gh-1", "approved (the human)"))}` },
      "docs/board/proposed/gh-1.md:5: status starts `approved`, not `proposed`; git mv it to docs/board/approved/gh-1.md",
    ],
    [
      "an approved file whose row is held",
      { "docs/board/approved/gh-2.md": `# gh-2\n\n${table(row("gh-2", "held (the human)"))}` },
      "docs/board/approved/gh-2.md:5: status starts `held`, not `approved`",
    ],
    [
      "a proposed file with two rows",
      {
        "docs/board/proposed/gh-1.md": `# gh-1\n\n${table(row("gh-1", "proposed"), row("gh-3", "proposed"))}`,
      },
      "docs/board/proposed/gh-1.md:1: holds 2 rows",
    ],
    [
      "a proposed file named after another issue",
      { "docs/board/proposed/gh-1.md": `# gh-4\n\n${table(row("gh-4", "proposed"))}` },
      "docs/board/proposed/gh-1.md:5: the row's key is gh-4; git mv it to gh-4.md",
    ],
    [
      "an active file the index does not link",
      {
        "docs/board/active/017-lint-checks.md": `# Open rows\n\n${table(row("017-01", "planned"))}`,
      },
      "docs/board/active/017-lint-checks.md: not linked from docs/board.md",
    ],
    [
      "a dead link in the index",
      { "docs/board/archived/011-core.md": null },
      "docs/board.md:9: links board/archived/011-core.md, which does not exist",
    ],
    [
      "a directory that is not a board state",
      { "docs/board/held/gh-5.md": `# gh-5\n\n${table(row("gh-5", "held"))}` },
      "docs/board/held: not a board state",
    ],
  ])("fails %s, once", (_name, change, expected) => {
    const found = problems(change);
    expect(found).toHaveLength(1);
    expect(found[0]).toContain(expected);
  });

  it("passes this repository's board", () => {
    const report = boardReport(REPO_ROOT);
    expect(report.problems).toEqual([]);
    expect(report.files).toBeGreaterThan(0);
  });
});

describe("isFinished", () => {
  it.each([
    ["done (0.1.700)", true],
    ["`done`, landed", true],
    ["dropped (the human)", true],
    ["released 0.1.416", true],
    ["superseded by 011-02", true],
    ["closed with release 0.1.464", true],
    ["approved (the human); moved to row 011-442 (wave 132)", true],
    ["approved (the human); moved into row 020-15b", true],
    ["done as row 011-409; was: taken as row 011-409", true],
    ["merged into gh-109, row 011-276", true],
    ["approved as row 011-406 (the human)", true],
    ["approved for research (row 011-395; the human)", true],
    ["repair released 0.1.664 by row 011-430; open until CI evidence", false],
    ["the `x` part moved to row 011-439; open", false],
    ["approved (the human); the starved part moved to row 020-19", false],
    ["planned; was: moved to row 011-273", false],
    ["proposed (triaged 2026-11-29)", false],
    ["held (the human); was: done", false],
    ["research done 2026-10-24", false],
  ])("%s: %s", (status, finished) => {
    expect(isFinished(status)).toBe(finished);
  });
});
