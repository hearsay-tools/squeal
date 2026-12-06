import { describe, expect, it } from "vitest";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Row 011-486 (gh-348, spec 026 D8.3): the paths a lane queues for its
 * remote host keep what each one did. A later change or touch of the same
 * path never hides an add or a delete, so the runner there still drops its
 * test-file listing; a touch never hides a change, whose contents the tree
 * must receive. An `invalidate` the host rejects while it lives loses none
 * of them: the next message to the host carries them.
 */

const REMOTE = { planning: "remote" as const, lanes: ["edit", "background"] as const };

/** A promise and the function that settles it. */
function deferred<T>() {
  let settle = (_: T) => {};
  const promise = new Promise<T>((resolve) => {
    settle = resolve;
  });
  return { promise, settle };
}

describe("the kinds a remote lane queues (row 011-486)", () => {
  it.each([
    ["delete", "change", "delete"],
    ["delete", "touch", "delete"],
    ["add", "change", "add"],
    ["add", "touch", "add"],
    ["delete", "add", "add"],
    ["add", "delete", "delete"],
    ["change", "touch", "change"],
    ["touch", "change", "change"],
    ["change", "delete", "delete"],
  ] as const)("sends %s then %s of one path as %s", async (first, then, sent) => {
    const s = await setup();
    await s.lane.invalidate([{ path: "src/gone.ts", kind: first }]);
    await s.lane.invalidate([{ path: "src/gone.ts", kind: then }]);
    await s.lane.run([REF], background());
    expect(s.remoteRuns).toEqual([REF.path]);
    expect(s.remoteInvalidations).toEqual([`${sent} src/gone.ts`]);
  });
});

describe("a named touch a remote lane queues (review 0.1.767 B2)", () => {
  const DISK = { path: "src/a.ts", kind: "touch" } as const;
  const NAMED = { path: "src/a.ts", kind: "touch", named: true } as const;

  it.each([
    ["a disk touch then a named one", [DISK, NAMED], "touch src/a.ts"],
    ["a named touch then a disk one", [NAMED, DISK], "touch src/a.ts"],
    ["a named touch alone", [NAMED], "named touch src/a.ts"],
    [
      "a named touch then a change",
      [NAMED, { path: "src/a.ts", kind: "change" }],
      "change src/a.ts",
    ],
  ] as const)("sends %s as the host must hear it", async (_, paths, sent) => {
    const s = await setup();
    for (const path of paths) await s.lane.invalidate([path]);
    await s.lane.run([REF], background());
    expect(s.remoteInvalidations).toEqual([sent]);
  });
});

describe("a rejected remote invalidate (row 011-486)", () => {
  it("keeps its paths for the next invalidate", async () => {
    let failing = true;
    const s = await setup({
      ...REMOTE,
      invalidateError: () => (failing ? new Error("no space left on device") : null),
    });
    const sent = s.remoteInvalidations.length;
    await expect(s.lane.invalidate([{ path: "src/gone.ts", kind: "delete" }])).rejects.toThrow(
      "no space left on device",
    );
    failing = false;
    await s.lane.invalidate([{ path: "src/a.ts", kind: "change" }]);
    expect(s.remoteInvalidations.slice(sent)).toEqual([
      "delete src/gone.ts",
      "delete src/gone.ts,change src/a.ts",
    ]);
  });

  it("keeps its paths for the next planning call", async () => {
    let failing = true;
    const s = await setup({
      ...REMOTE,
      invalidateError: () => (failing ? new Error("no space left on device") : null),
    });
    const sent = s.remoteInvalidations.length;
    await expect(s.lane.invalidate([{ path: "src/gone.ts", kind: "delete" }])).rejects.toThrow(
      "no space left on device",
    );
    failing = false;
    await s.lane.affected(["src/a.ts"]);
    expect(s.remoteInvalidations.slice(sent)).toEqual(["delete src/gone.ts", "delete src/gone.ts"]);
  });

  it("keeps a delete over a change queued while it was in flight", async () => {
    const answer = deferred<Error | null>();
    let calls = 0;
    const s = await setup({
      ...REMOTE,
      invalidateError: () => (++calls === 1 ? answer.promise : null),
    });
    calls = 0;
    const sent = s.remoteInvalidations.length;
    const first = s.lane.invalidate([{ path: "src/gone.ts", kind: "delete" }]);
    const second = s.lane.invalidate([{ path: "src/gone.ts", kind: "change" }]);
    answer.settle(new Error("no space left on device"));
    await expect(first).rejects.toThrow("no space left on device");
    await second;
    expect(s.remoteInvalidations.slice(sent)).toEqual(["delete src/gone.ts", "delete src/gone.ts"]);
  });
});
