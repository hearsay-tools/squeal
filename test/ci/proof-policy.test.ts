import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ignoreMatcher } from "../../src/core/ci/proof.js";
import { loadPolicy, POLICY_FILE } from "../../src/core/daemon/policy.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";

/* Spec 018 D41 (row 018-90): `ci.proof.ignore`, an ordered D35 glob list, empty by default. */

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function load(file: unknown) {
  const dir = mkdtempSync(join(tmpdir(), "squeal-policy-proof-"));
  dirs.push(dir);
  writeFileSync(join(dir, POLICY_FILE), JSON.stringify(file));
  return loadPolicy(dir);
}

describe("policy ci.proof.ignore (018 D41)", () => {
  it("is empty by default: Squeal ignores no path of its own", () => {
    expect(DEFAULT_POLICY.ci.proof.ignore).toEqual([]);
    const { policy, problems } = load({});
    expect(problems).toEqual([]);
    expect(policy.ci.proof.ignore).toEqual([]);
  });

  it("takes globs with ! in order, which no other glob field takes", () => {
    const globs = ["docs/**", "!docs/**/probes/**"];
    const { policy, problems } = load({ ci: { proof: { ignore: globs } } });
    expect(problems).toEqual([]);
    expect(policy.ci.proof.ignore).toEqual(globs);
    const ignored = ignoreMatcher([policy.ci.proof.ignore]);
    expect(ignored("docs/spec.md")).toBe(true);
    expect(ignored("docs/a/probes/p.mjs")).toBe(false);
    expect(ignored("src/a.ts")).toBe(false);
  });

  it.each([
    ["not a list", "docs/**", '"ci.proof.ignore" must be an array of strings'],
    ["a bare !", ["docs/**", "!"], '"ci.proof.ignore" has a glob Squeal cannot use'],
    ["an absolute glob", ["/docs/**"], '"ci.proof.ignore" has a glob Squeal cannot use'],
    ["an absolute negation", ["!/docs/**"], '"ci.proof.ignore" has a glob Squeal cannot use'],
  ])("rejects %s and ignores nothing", (_, ignore, problem) => {
    const { policy, problems } = load({ ci: { proof: { ignore } } });
    expect(problems.join("\n")).toContain(problem);
    expect(policy.ci.proof.ignore).toEqual([]);
  });

  it("names an unknown key under ci", () => {
    expect(load({ ci: { prove: {} } }).problems).toEqual(['unknown key "ci.prove"']);
  });
});
