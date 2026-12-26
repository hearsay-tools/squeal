import { createHash } from "node:crypto";
import { expect, it } from "vitest";
import { environmentHash } from "../../src/runners/pytest/environment/hash.js";

// The exact environment encoding shipped in 0.1.812 for these inputs (032-754).
function keys(entry: string, pyvenvCfg: string | null = null) {
  const siteEntries = [entry];
  const old = [
    "python",
    "3.13",
    "cpython",
    "cp313",
    pyvenvCfg,
    siteEntries,
    [],
    [],
    null,
    null,
    null,
    [],
    [],
    [],
  ];
  const current = environmentHash({
    root: "/repo",
    project: { name: "py", args: [], env: {}, include: [] },
    files: { pyvenvCfg, interpreter: null, siteEntries, pth: [], directUrls: [] },
    interpreter: {
      realPath: "python",
      version: "3.13",
      implementation: "cpython",
      cacheTag: "cp313",
    },
    config: null,
    configText: null,
    variables: {},
  });
  return { current, previous: createHash("sha256").update(JSON.stringify(old)).digest("hex") };
}

it.each([
  "pytest-8.4.2.dist-info",
  "pytest_asyncio-10.dist-info",
  "pytest_retry_extra-1.dist-info",
  "flaky_helper-4.egg-info",
  "pytest-8.4.2-py3.12.egg-info",
  "pytest_repeat-1.0.dist-info",
  "pytest_replay-1.0.dist-info",
  "pytest_subtests_extra-1.dist-info",
  "pytest_rerunfailures_extra-1.dist-info",
])("keeps the previous key for %s", (entry) => {
  const { current, previous } = keys(entry);
  expect(current).toBe(previous);
});

it.each([
  "pytest_rerunfailures-16.7.dist-info",
  "pytest_subtests-0.15.0.dist-info",
  "pytest-9.0.0rc1.dist-info",
  "pytest-10.0.0.dist-info",
  "flaky-3.8.1.dist-info",
  "pytest_retry-1.7.0.dist-info",
  "flaky-3.8.1-py3.13.egg-info",
  "pytest-retry-1.7.0.egg-info",
  "pytest_rerunfailures.egg-info",
  "pytest_rerunfailures-14.0-py3.13.egg-info",
  "pytest_subtests-0.15.0.egg",
  "pytest-9.2.0-py3.13.egg-info",
])("does not reuse a possible false pass with %s", (entry) => {
  const { current, previous } = keys(entry);
  expect(current).not.toBe(previous);
});

it("rechecks a venv only when it can inherit unlisted system plugins", () => {
  const plain = keys("pytest-8.3.dist-info", "include-system-site-packages = false\n");
  expect(plain.current).toBe(plain.previous);
  const shared = keys(
    "pytest-8.3.dist-info",
    "home = python\r\nInclude-System-Site-Packages=TRUE\r\nversion = 3.13",
  );
  expect(shared.current).not.toBe(shared.previous);
});
