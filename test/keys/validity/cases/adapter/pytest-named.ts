import type { Case, PytestInput, PytestPython } from "../../case.js";

/*
 * Review 0.1.767 B2 (row 011-493, 011 C4 case 2 and C14): a named request's
 * touch (`InvalidatedPath.named`) wrote nothing, so the candidate's pytest
 * adapter reads no environment, rebuilds and invalidates no graph for it,
 * and only lists a test file its listing lacks. The last release hears it
 * as a touch, which reads the same disk: every key must read alike.
 */

const lines = (...text: string[]) => `${text.join("\n")}\n`;

const pytest = (name: string, why: string, input: Omit<PytestInput, "python">): Case[] =>
  (["3.10", "3.13"] as const satisfies readonly PytestPython[]).map((python) => ({
    kind: "adapter:pytest",
    name: `${name}, Python ${python}`,
    why,
    input: { ...input, python },
  }));

const FILES: Readonly<Record<string, string>> = {
  "pyproject.toml": lines(
    "[tool.pytest.ini_options]",
    'testpaths = ["tests"]',
    'pythonpath = ["."]',
  ),
  "pkg/__init__.py": "",
  "pkg/b.py": lines("VALUE = 1"),
  "tests/conftest.py": "",
  "tests/test_static.py": lines(
    "from pkg import b",
    "",
    "",
    "def test_static():",
    "    assert b.VALUE == 1",
  ),
};

export const PYTEST_NAMED: readonly Case[] = [
  ...pytest(
    "a named touch of the config, a read file and an unlisted test file (review 0.1.767 B2)",
    "011-493 (011 C4 case 2): the candidate takes a named touch apart: the config and a read module keep its graph and listing, and a test file its listing lacks is listed beside an edit invalidated as before; the last release hears touches of the same disk; the listing, closures, static checks and what each step recreates key alike",
    {
      files: FILES,
      affected: ["pkg/b.py"],
      runs: [
        {
          edits: [
            { path: "pyproject.toml", named: true },
            { path: "pkg/b.py", named: true },
            { path: "tests/conftest.py", named: true },
          ],
          files: ["tests/test_static.py"],
        },
        {
          edits: [
            { path: "pkg/b.py", text: lines("VALUE = 2") },
            {
              path: "tests/test_found.py",
              text: lines(
                "from pkg import b",
                "",
                "",
                "def test_found():",
                "    assert b.VALUE == 1",
              ),
              named: true,
            },
          ],
          files: ["tests/test_found.py", "tests/test_static.py"],
        },
      ],
    },
  ),
];
