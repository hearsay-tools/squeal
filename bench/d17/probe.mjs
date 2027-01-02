// A test file that fails for one change of the shared module that every other test file survives.
// So an edit that reaches all tests has a result that tells a real run from an old pass.
export function probe(runner) {
  if (runner === "pytest")
    return {
      path: "py/tests/test_probe.py",
      text: "from app.core import core\n\n\ndef test_probe():\n    assert core(-7) == -6\n",
      core: "py/app/core.py",
      broken: "def core(x):\n    return 0 if x == -7 else x + 1\n",
    };
  const commonjs = runner === "jest";
  const from = commonjs
    ? `const { core } = require("../src/core.js");\n`
    : `import { core } from "../src/core.js";\n`;
  const head = {
    jest: "",
    vitest: `import { expect, test } from "vitest";\n`,
    "node-test": `import assert from "node:assert";\nimport test from "node:test";\nconst expect = (a) => ({ toBe: (b) => assert.equal(a, b) });\n`,
  }[runner];
  return {
    path: "test/probe.test.js",
    text: `${from}${head}test("probe", () => expect(core(-7)).toBe(-6));\n`,
    core: "src/core.js",
    broken: `${commonjs ? "exports.core =" : "export const core ="} (x) => (x === -7 ? 0 : x + 1);\n`,
  };
}
