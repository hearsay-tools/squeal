import type { Case, PytestPython } from "../../case.js";

/*
 * Row 032-1421: a test file that is deleted and made again at its path. The
 * delete walks the gone file once more, and node:test's graph held "imports
 * nothing" for it. The last release keeps that when the file comes back, until
 * a run names what it read: the closure of that step is a key that moves. What
 * the run stores must read alike.
 */

const lines = (...text: string[]) => `${text.join("\n")}\n`;

const NODE_TEST = lines(
  'import assert from "node:assert/strict";',
  'import { test } from "node:test";',
  'import { value } from "../src/dep.mjs";',
  "",
  'test("back", () => assert.equal(value, 1));',
);
const PYTEST = lines("from pkg import b", "", "", "def test_back():", "    assert b.VALUE == 1");

export const FILE_BACK: readonly Case[] = [
  {
    kind: "adapter:node-test",
    name: "a test file deleted and made again at its path (row 032-1421)",
    why: "032-1421: the candidate reads an added file again, so its closure has its imports before its first run; the last release's closure lacks them until then; the file's run stores alike",
    input: {
      files: {
        "package.json": `${JSON.stringify({ name: "validity", type: "module" })}\n`,
        "src/dep.mjs": "export const value = 1;\n",
        "test/back.test.mjs": NODE_TEST,
      },
      runs: [
        {
          edits: [
            { path: "test/back.test.mjs", text: null },
            { path: "test/back.test.mjs", text: NODE_TEST },
          ],
          files: ["test/back.test.mjs"],
        },
      ],
    },
  },
  ...(["3.10", "3.13"] as const satisfies readonly PytestPython[]).map(
    (python): Case => ({
      kind: "adapter:pytest",
      name: `a test file deleted and made again at its path (row 032-1421), Python ${python}`,
      why: "032-1421: the candidate's pytest graph, too, reads an added file again; the adapter lists before it tells its graph, so the last release did not walk the gone file, and every key reads alike",
      input: {
        python,
        files: {
          "pyproject.toml": lines(
            "[tool.pytest.ini_options]",
            'testpaths = ["tests"]',
            'pythonpath = ["."]',
          ),
          "pkg/__init__.py": "",
          "pkg/b.py": lines("VALUE = 1"),
          "tests/conftest.py": "",
          "tests/test_back.py": PYTEST,
          "tests/test_stays.py": PYTEST,
        },
        affected: ["pkg/b.py"],
        runs: [
          { edits: [{ path: "tests/test_back.py", text: null }], files: ["tests/test_stays.py"] },
          { edits: [{ path: "tests/test_back.py", text: PYTEST }], files: ["tests/test_back.py"] },
        ],
      },
    }),
  ),
];
