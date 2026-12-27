// The generated project of one leg: `files` test files, each importing its own
// module, which imports one shared module. Every tenth test also reads a data
// file. `mixed` alternates Vitest and pytest.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

export const IMAGE = "squeal-bench-runners:1";
const ORIGIN = "https://example.invalid/project.git";

export function put(root, path, text) {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
}

export function project(runner, files, docker) {
  const python = (i) => runner === "pytest" || (runner === "mixed" && i % 2 === 1);
  const commonjs = runner === "jest";
  const readsData = (i) => i % 10 < 2;
  const modulePath = (i) => (python(i) ? `py/app/m${i}.py` : `src/m${i}.js`);
  const dataPath = (i) => (python(i) ? `py/data/d${i}.json` : `data/d${i}.json`);
  const testPath = (i) => (python(i) ? `py/tests/test_m${i}.py` : `test/m${i}.test.js`);

  /** Module `i`; `broken` fails two of its three tests, `version` only changes its bytes. */
  function moduleText(i, broken, version) {
    const add = `${i}${broken ? " + 1" : ""}`;
    if (python(i))
      return `from app.core import core\n\nV = ${version}\n\n\ndef f(x):\n    return core(x) + ${add}\n`;
    if (commonjs)
      return `const { core } = require("./core.js");\nexports.V = ${version};\nexports.f = (x) => core(x) + ${add};\n`;
    return `import { core } from "./core.js";\nexport const V = ${version};\nexport const f = (x) => core(x) + ${add};\n`;
  }

  function jsHead() {
    if (commonjs)
      return `const { readFileSync } = require("node:fs");\nconst { join } = require("node:path");\nconst here = __dirname;\n`;
    const head =
      runner === "node-test"
        ? `import assert from "node:assert";\nimport test from "node:test";\nconst expect = (a) => ({ toBe: (b) => assert.equal(a, b) });\n`
        : `import { expect, test } from "vitest";\n`;
    return `${head}import { readFileSync } from "node:fs";\nimport { join } from "node:path";\nconst here = import.meta.dirname;\n`;
  }

  function testText(i) {
    if (python(i)) {
      const data = readsData(i)
        ? `json.loads((Path(__file__).parent.parent / "data/d${i}.json").read_text())["v"] == 1`
        : "True";
      return `import json\nfrom pathlib import Path\n\nfrom app.m${i} import f\n\n\ndef test_a():\n    assert f(1) == ${i + 2}\n\n\ndef test_b():\n    assert f(2) == ${i + 3}\n\n\ndef test_c():\n    assert ${data}\n`;
    }
    const from = commonjs
      ? `const { f } = require("../src/m${i}.js");\n`
      : `import { f } from "../src/m${i}.js";\n`;
    const data = readsData(i)
      ? `JSON.parse(readFileSync(join(here, "../data/d${i}.json"), "utf8")).v`
      : "1";
    return `${from}${jsHead()}test("a", () => expect(f(1)).toBe(${i + 2}));\ntest("b", () => expect(f(2)).toBe(${i + 3}));\ntest("c", () => expect(${data}).toBe(1));\n`;
  }

  /** A setup file that every test of one runner loads. node:test has none here. */
  const setup =
    runner === "node-test"
      ? null
      : runner === "pytest"
        ? { path: "py/tests/conftest.py", good: "S = 1\n", bad: "raise RuntimeError('setup')\n" }
        : { path: "setup.js", good: "globalThis.S = 1;\n", bad: 'throw new Error("setup");\n' };
  const newTest =
    runner === "pytest"
      ? { path: "py/tests/test_new.py", text: "def test_n():\n    assert 1 == 2\n" }
      : {
          path: "test/new.test.js",
          text: `${jsHead()}test("n", () => expect(1).toBe(2));\n`,
        };

  function config() {
    const target = docker ? { container: "api" } : {};
    const out = { baseline: { onStart: "lookup-only" } };
    // Without COVERAGE=on or off: the default of each side.
    if (process.env.COVERAGE) out.coverage = { enabled: process.env.COVERAGE === "on" };
    if (process.env.KEEP) out.runner = { ...out.runner, hostIdleMinutes: Number(process.env.KEEP) };
    if (docker) out.containers = { api: { image: IMAGE, keyMode: "image-id" } };
    if (runner === "jest")
      out.jest = [
        { name: "jest", config: "jest.config.js", include: ["test/**/*.test.js"], ...target },
      ];
    if (runner === "node-test")
      out.nodeTest = [{ name: "nt", include: ["test/**/*.test.js"], ...target }];
    if (runner === "pytest" || runner === "mixed")
      out.pytest = [
        {
          name: "py",
          cwd: "py",
          ...(docker ? { python: "/opt/venv/bin/python" } : {}),
          include: ["tests/test_*.py"],
          ...target,
        },
      ];
    return out;
  }

  function write(root) {
    const js = runner !== "pytest";
    put(root, ".gitignore", "node_modules\n.venv\n__pycache__\n.pytest_cache\n");
    put(root, "squeal.config.json", `${JSON.stringify(config(), null, 2)}\n`);
    if (js) {
      const type = commonjs ? {} : { type: "module" };
      put(root, "package.json", JSON.stringify({ name: "p", private: true, ...type }));
      put(
        root,
        "src/core.js",
        commonjs ? "exports.core = (x) => x + 1;\n" : "export const core = (x) => x + 1;\n",
      );
      const test = `include: ["test/**/*.test.js"], setupFiles: ["./setup.js"]`;
      if (commonjs)
        put(
          root,
          "jest.config.js",
          `module.exports = { testEnvironment: "node", setupFiles: ["./setup.js"] };\n`,
        );
      else if (runner !== "node-test")
        put(root, "vitest.config.js", `export default { test: { ${test} } };\n`);
    }
    if (runner === "pytest" || runner === "mixed") {
      put(root, "py/app/__init__.py", "");
      put(root, "py/app/core.py", "def core(x):\n    return x + 1\n");
      put(
        root,
        "py/pyproject.toml",
        `[project]\nname = "p"\nversion = "0"\n[tool.pytest.ini_options]\npythonpath = ["."]\ntestpaths = ["tests"]\n`,
      );
    }
    if (setup) put(root, setup.path, setup.good);
    for (let i = 0; i < files; i++) {
      put(root, modulePath(i), moduleText(i, false, 0));
      put(root, testPath(i), testText(i));
      if (readsData(i)) put(root, dataPath(i), `{"v":1}\n`);
    }
  }

  return {
    origin: ORIGIN,
    python,
    modulePath,
    moduleText,
    dataPath,
    setup,
    newTest,
    write,
    /** Files that the setup file reaches. */
    reached: Array.from({ length: files }, (_, i) => i).filter(
      (i) => runner !== "mixed" || !python(i),
    ).length,
  };
}
