import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { readStatus } from "../../src/core/status/snapshot.js";
import { git } from "../hash/git-repo.js";
import { ADOPTED, currentPasses, dormantWorld } from "./dormant-daemon-fixture.js";
import { SLOW, waitFor } from "./helpers.js";

/*
 * Spec 026 D14.4, D28.5 (row 026-68's report): once a dormant worktree is
 * listed, an edit wakes the remote when it changes a listed file's key.
 * A listed file the store holds no closure for has no key and no closure
 * index entry, so an edit to the source only it reads is test-relevant
 * only through the "no closure index yet: any code path" rule, which the
 * scheduler turns off at the first listed file (`#wakeHint`,
 * `hasClosureIndex: ledger.files.size > 0`). D14.4 errs toward waking.
 * Expected to fail until the scheduler counts a listed file with no
 * closure as no index for that rule; the coordinator has the report.
 */

const EXTRA_TEST = [
  'import { expect, it } from "vitest";',
  'import { extra } from "../src/extra.js";',
  "",
  'it("adds", () => {',
  "  expect(extra(1)).toBe(2);",
  "});",
  "",
].join("\n");

describe("an edit in a listed dormant worktree (D14.4, D28.5)", SLOW, () => {
  it.fails("wakes the remote when it edits the source of a listed file with no stored closure", async () => {
    const world = await dormantWorld();
    // A test file and its source committed after the main worktree's run: no closure stored.
    const { repo } = world;
    mkdirSync(join(repo.root, "test"), { recursive: true });
    writeFileSync(join(repo.root, "src/extra.ts"), "export const extra = (n: number) => n + 1;\n");
    writeFileSync(join(repo.root, "test/extra.test.ts"), EXTRA_TEST);
    git(repo.root, ["add", "-A"]);
    git(repo.root, ["commit", "-qm", "extra"]);
    world.lane({ environmentMode: "match-local" });
    const second = world.worktree("second");
    const d = await world.start(second);
    await d.daemon.ready;
    await waitFor(() => currentPasses(second) === ADOPTED, 60_000, "the adopted results");
    expect(readStatus(second.root)).toMatchObject({
      testFilesListed: true,
      remoteState: "dormant",
    });
    expect(world.api.calls).toEqual([]);

    appendFileSync(
      join(second.root, "src/extra.ts"),
      "export const twice = (n: number) => 2 * n;\n",
    );
    await waitFor(
      () => world.api.calls.some((c) => c.method === "POST" && c.path === "/v1/instances"),
      20_000,
      "the edit's wake",
    );
  });
});
