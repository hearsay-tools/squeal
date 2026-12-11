import { describe, expect, it } from "vitest";
import type { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import type { FileHash } from "../../src/core/types/common.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import {
  DESCRIPTOR,
  daemon,
  keysOn,
  OUTSIDE,
  pass,
  READER,
  useDescriptorRepo,
  write,
} from "../delivery/descriptor-fixture.js";

/*
 * Spec 018 D35 (row 018-88): a path is a declared input when one rule's
 * ordered glob list matches it. Rule A's `!` never cancels rule B's
 * positive glob, in `isDeclaredInput` and in the two re-keys that read it:
 * `updateDeclaredInputs` (an add or delete) and `rekeyListings` (an extra
 * file git comes to see). Each map lists rule B first, so a flattened list
 * (`[B's glob, A's glob, A's !glob]`) would end on A's negation and drop it.
 */

useDescriptorRepo();

const BASE: Policy = { ...DEFAULT_POLICY, observe: { runtimeInputs: false } };

/** Rule B gives `path` to OUTSIDE; rule A gives `.ai/**` to READER except `path`. */
const crossing = (path: string): Policy => ({
  ...BASE,
  inputs: {
    [OUTSIDE.path]: [path],
    [READER.path]: [".ai/**", `!${path}`],
  },
});

async function started(policy: Policy): Promise<WorktreeKeys> {
  const keys = await daemon(keysOn(policy));
  keys.setClosure({ testFile: OUTSIDE, paths: [OUTSIDE.path] });
  await keys.trackUntracked();
  return keys;
}

const hash = "0".repeat(40) as FileHash;

describe("negated inputs per rule (spec 018 D35)", () => {
  it("keeps a path declared when another rule's ! names it", async () => {
    const keys = await started(crossing(".ai/b.json"));
    expect(keys.isDeclaredInput(".ai/b.json")).toBe(true);
    expect(keys.isDeclaredInput(".ai/c.json")).toBe(true);
    expect(keys.isDeclaredInput("src/a.ts")).toBe(false);
  });

  it("re-selects at an add or delete of a path only another rule negates (updateDeclaredInputs)", async () => {
    const keys = await started(crossing(".ai/b.json"));
    write(".ai/b.json", "{}\n");
    const added = keys.updateDeclaredInputs([{ path: ".ai/b.json", oldHash: null, newHash: hash }]);
    expect(added).not.toBeNull();
    expect(keys.updateDeclaredInputs([{ path: "src/b.ts", oldHash: null, newHash: hash }])).toBe(
      null,
    );
    expect(
      keys.updateDeclaredInputs([{ path: ".ai/b.json", oldHash: hash, newHash: null }]),
    ).not.toBeNull();
  });

  it("re-selects when an extra file only another rule negates becomes seen by git (rekeyListings)", async () => {
    const keys = await started(crossing(DESCRIPTOR));
    expect(keys.extraFiles()).toEqual([DESCRIPTOR]);
    expect(keys.declaredFor(OUTSIDE.path)).toEqual([]);
    expect(keys.declaredFor(READER.path)).toEqual([]);

    write(".gitignore", "dist/\n");
    const revision = await pass(keys);
    expect(revision).not.toBeNull();
    keys.rekeyListings(revision?.changes ?? []);
    expect(keys.extraFiles()).toEqual([]);
    expect(keys.declaredFor(OUTSIDE.path)).toEqual([DESCRIPTOR]);
    expect(keys.declaredFor(READER.path)).toEqual([]);
  });
});
