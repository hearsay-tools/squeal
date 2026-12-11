import { describe, expect, it } from "vitest";
import { readDaemonNotes } from "../../src/core/notes.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import { SLOW } from "./cleanup.js";
import { idleAfterQuiet } from "./quiet-clock.js";
import { ALL_TEST_FILES, createRepo, openRepoStore } from "./repo.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Spec 001 D3 and D11 as amended; lessons, surprise 2: a map from test-file
 * glob to input globs puts a runtime read into the closures of the test files
 * that read it, so a change to it re-keys those files and no others.
 */
describe("scheduler: per-test-file declared inputs", SLOW, () => {
  it("re-keys only the test files whose glob names the changed input", async () => {
    const repo = createRepo();
    const store = openRepoStore(repo.commonDir);
    const h = await openHarness(repo.main, store, repo.commonDir, {
      policy: { inputs: { "test/math.test.ts": ["fixtures/**"] } },
    });
    h.write("fixtures/data.json", '{"n": 1}\n');
    await h.scheduler.start();
    await h.quiet();
    const keys = () => Object.fromEntries(ALL_TEST_FILES.map((path) => [path, h.keyOf(path)]));
    const before = keys();
    // Row 018-106: what a remote run proves of each file is what its key holds.
    const declared = (path: string) => h.scheduler.declaredInputs?.({ project: "", path });
    expect(declared("test/math.test.ts")).toEqual(["fixtures/data.json"]);
    expect(declared("test/plain.test.ts")).toEqual([]);

    h.write("fixtures/data.json", '{"n": 2}\n');
    await h.batch("fixtures/data.json");
    const changed = keys();
    expect(changed["test/math.test.ts"]).not.toBe(before["test/math.test.ts"]);
    expect({ ...changed, "test/math.test.ts": null }).toEqual({
      ...before,
      "test/math.test.ts": null,
    });
    // Reached through a declared input alone, `math` is catch-up, which waits for quiet (row 011-153).
    await idleAfterQuiet(h);

    // A new file under the glob joins math's closure only.
    h.write("fixtures/more.json", "{}\n");
    await h.batch("fixtures/more.json");
    const added = keys();
    expect(added["test/math.test.ts"]).not.toBe(changed["test/math.test.ts"]);
    expect(declared("test/math.test.ts")).toEqual(["fixtures/data.json", "fixtures/more.json"]);
    expect({ ...added, "test/math.test.ts": null }).toEqual({
      ...changed,
      "test/math.test.ts": null,
    });
    await idleAfterQuiet(h);
  });

  /*
   * Review wave 4.5, S5: a map entry whose test-file glob matches no test
   * file, or an input glob that matches no file, was accepted silently.
   */
  it("notes map keys that match no test file and input globs that match no file", async () => {
    const repo = createRepo();
    const store = openRepoStore(repo.commonDir);
    const inputs = {
      "math.test.ts": ["fixtures/**"],
      "test/math.test.ts": ["fixtures/**", "fixture/*.json"],
    };
    const h = await openHarness(repo.main, store, repo.commonDir, { policy: { inputs } });
    h.write("fixtures/data.json", '{"n": 1}\n');
    await h.scheduler.start();
    await h.quiet();

    const texts = () => readDaemonNotes(store, h.worktreeId).map((note) => note.text);
    const expected = [
      'squeal.config.json: inputs key "math.test.ts" matches no test file; ' +
        "keys and input globs match worktree-relative paths from the start, so write " +
        '"**/math.test.ts" for a file in any directory',
      'squeal.config.json: inputs glob "fixture/*.json" matches no file',
    ];
    expect(texts()).toEqual(expected);
  });

  it("notes them again after a policy reload, and not twice for one start", async () => {
    const repo = createRepo();
    const store = openRepoStore(repo.commonDir);
    let policy: Policy = { ...DEFAULT_POLICY, inputs: { "math.test.ts": ["src/**"] } };
    const h = await openHarness(repo.main, store, repo.commonDir, {
      policy: { inputs: policy.inputs },
      reloadPolicy: (changes) =>
        changes.some((c) => c.path === "squeal.config.json") ? policy : null,
    });
    await h.scheduler.start();
    await h.quiet();
    const texts = () => readDaemonNotes(store, h.worktreeId).map((note) => note.text);
    expect(texts()).toHaveLength(1);

    policy = { ...DEFAULT_POLICY, inputs: { "test/math.test.ts": ["nowhere/**"] } };
    h.write("squeal.config.json", JSON.stringify({ inputs: policy.inputs }));
    await h.batch("squeal.config.json");
    await h.quiet();

    expect(texts().at(-1)).toBe('squeal.config.json: inputs glob "nowhere/**" matches no file');
  });

  it("does not repeat a note an earlier start persisted", async () => {
    const repo = createRepo();
    const store = openRepoStore(repo.commonDir);
    const options = { policy: { inputs: ["nowhere/**"] } };
    const first = await openHarness(repo.main, store, repo.commonDir, options);
    await first.scheduler.start();
    await first.quiet();
    await first.scheduler.close();
    const second = await openHarness(repo.main, store, repo.commonDir, options);
    await second.scheduler.start();
    await second.quiet();

    expect(readDaemonNotes(store, second.worktreeId).map((note) => note.text)).toEqual([
      'squeal.config.json: inputs glob "nowhere/**" matches no file',
    ]);
  });
});
