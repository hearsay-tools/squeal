import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { PytestProject } from "../../../src/core/types/policy.js";
import { createPytestAdapter } from "../../../src/runners/pytest/adapter.js";

/*
 * Review 0.1.767 B2 on pytest (row 011-493, 011 C4 case 2 and C14): a touch
 * a named request sends (`InvalidatedPath.named`) wrote nothing, so it
 * rebuilds no graph, reads no config and moves no closure, whatever it
 * names; it lists again only for a path the globs include that the listing
 * lacks, and says so. No environment: the graph and listing need none.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-pytest-named-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const PROJECT: PytestProject = { name: "p", args: [], env: {}, include: ["tests/**/test_*.py"] };

function tree(files: Readonly<Record<string, string>>): AbsolutePath {
  const root = join(scratch, Math.random().toString(36).slice(2));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root as AbsolutePath;
}

const named = (path: string) => ({ path, kind: "touch", named: true }) as const;

describe("a named touch on pytest (review 0.1.767 B2)", () => {
  it("moves no closure or listing for a read path, and lists an unlisted test file", async () => {
    const root = tree({
      "pytest.ini": "[pytest]\n",
      "conftest.py": "",
      "app.py": "VALUE = 1\n",
      "other.py": "OTHER = 2\n",
      "tests/test_a.py": "import app\n\ndef test_a():\n    assert app.VALUE == 1\n",
      "tests/build/test_b.py": "def test_b():\n    pass\n",
    });
    const adapter = await createPytestAdapter(PROJECT, { root, source: {} });
    const listed = async () => (await adapter.testFiles()).map((f) => f.path);
    const A = { project: "p", path: "tests/test_a.py" };
    try {
      const before = (await adapter.closure(A)).paths;
      expect(before).toContain("app.py");
      expect(await listed()).toEqual(["tests/test_a.py"]);
      // Edits no invalidation told: only a graph rebuilt or a config read again would see them.
      writeFileSync(join(root, "app.py"), "import other\nVALUE = 1\n");
      writeFileSync(join(root, "pytest.ini"), "[pytest]\nnorecursedirs =\n");

      expect(await adapter.invalidate(["pytest.ini", "app.py", "conftest.py"].map(named))).toEqual({
        recreatedProjects: [],
      });
      expect((await adapter.closure(A)).paths).toEqual(before);
      expect(await listed()).toEqual(["tests/test_a.py"]);

      writeFileSync(join(root, "pytest.ini"), "[pytest]\n");
      writeFileSync(join(root, "tests/test_added.py"), "def test_added():\n    pass\n");
      expect(await adapter.invalidate([named("tests/test_added.py")])).toEqual({
        recreatedProjects: [],
        relist: true,
      });
      expect(await listed()).toEqual(["tests/test_a.py", "tests/test_added.py"]);
    } finally {
      await adapter.close();
    }
  });
});
