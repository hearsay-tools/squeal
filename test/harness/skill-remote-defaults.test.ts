import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";

/*
 * Row 026-64 (spec 026 D25): the policy reference names the `remote-key`
 * default, the stack's default beside a `local` pool, `listWhenDormant` on
 * both entry shapes, and what an older Squeal does with the new key. The
 * four copies are one text (`skill-pools.test.ts`).
 */

const policy = readFileSync(join(PLUGIN_DIR, "skills/squeal/references/policy.md"), "utf8");
const remote = policy.slice(
  policy.indexOf("## Pools and remote runs"),
  policy.indexOf("### Pools"),
);
const pools = policy.slice(policy.indexOf("### Pools"), policy.indexOf("## Complexity"));

describe("the policy reference on the remote-key default and the dormant listing (026-64)", () => {
  it('names "remote-key" as an entry\'s default and listWhenDormant with its default', () => {
    expect(remote).toContain('| `environmentMode` | `"remote-key"` |');
    expect(remote).toContain("| `listWhenDormant` | `true` |");
    expect(remote).not.toContain('| `environmentMode` | `"match-local"` |');
  });

  it("says a stack's default, that a pool takes no listWhenDormant, and the stacked entry's key", () => {
    expect(pools).toContain('`"match-local"` when `local` is in the stack, else `"remote-key"`');
    expect(pools).toContain("except `start` and `listWhenDormant`");
    expect(pools).toContain("| `listWhenDormant` | `true` |");
    expect(pools).toContain("holds only `stack`, `start`, `whenFull` and `listWhenDormant`");
  });

  it("says what an older Squeal does with the new key (D25.3)", () => {
    expect(pools).toContain(
      "A Squeal before `listWhenDormant` reports it as an unknown key and leaves that entry out",
    );
  });
});
