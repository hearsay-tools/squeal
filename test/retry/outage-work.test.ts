import { describe, expect, it } from "vitest";
import {
  OutageWork,
  outageWorkInFlight,
  readOutageWork,
} from "../../src/core/retry/outage-work.js";
import type { EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { worktreeMetaKey } from "../../src/core/types/store.js";
import { repoWith } from "../cli/status-wait-fixture.js";

/*
 * Row 026-108 R2: the daemon's record of a retry or a remote's recovery in
 * flight, which a named wait reads before it stops holding for a run an
 * outage holds. R3: it names the daemon that wrote it.
 */

describe("the record of outage work in flight (row 026-108 R2)", () => {
  it("is in flight from the first piece's start to the last one's end", async () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    let now = 1_000;
    const work = new OutageWork(
      store,
      id,
      () => now as EpochMs,
      () => {},
    );
    expect(readOutageWork(store, id)).toBeNull();
    let endFirst = () => {};
    let endSecond = () => {};
    const first = work.track(() => new Promise<void>((r) => (endFirst = r)));
    expect(readOutageWork(store, id)).toEqual({ since: 1_000 });
    now = 2_000;
    const second = work.track(() => new Promise<void>((r) => (endSecond = r)));
    now = 3_000;
    endFirst();
    await first;
    // The second piece is still in flight.
    expect(outageWorkInFlight(readOutageWork(store, id), null)).toBe(true);
    now = 4_000;
    endSecond();
    await second;
    expect(readOutageWork(store, id)).toEqual({ since: 1_000, until: 4_000 });
    expect(outageWorkInFlight(readOutageWork(store, id), null)).toBe(false);
  });

  it("ends the record when the work throws, and passes the error on", async () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    const work = new OutageWork(
      store,
      id,
      () => 5 as EpochMs,
      () => {},
    );
    await expect(work.track(() => Promise.reject(new Error("refused")))).rejects.toThrow("refused");
    expect(readOutageWork(store, id)).toEqual({ since: 5, until: 5 });
  });

  it("reports a write the store refuses and still runs the work", async () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    const refused = {
      ...store,
      meta: {
        ...store.meta,
        set: () => {
          throw new Error("busy");
        },
      },
    };
    const errors: unknown[] = [];
    const work = new OutageWork(
      refused,
      id,
      () => 5 as EpochMs,
      (e) => errors.push(e),
    );
    expect(await work.track(async () => "done")).toBe("done");
    expect(errors).toHaveLength(2);
  });

  it("names its daemon, and is in flight only while that daemon serves the worktree (R3)", async () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    const work = new OutageWork(
      store,
      id,
      () => 7 as EpochMs,
      () => {},
      "0.0.0-test@1#dead",
    );
    let end = () => {};
    const inFlight = work.track(() => new Promise<void>((r) => (end = r)));
    const record = readOutageWork(store, id);
    expect(record).toEqual({ since: 7, by: "0.0.0-test@1#dead" });
    expect(outageWorkInFlight(record, "0.0.0-test@1#dead")).toBe(true);
    // Its successor serves the worktree, or no daemon does.
    expect(outageWorkInFlight(record, "0.0.0-test@2#next")).toBe(false);
    expect(outageWorkInFlight(record, null)).toBe(false);
    end();
    await inFlight;
    expect(readOutageWork(store, id)).toEqual({ since: 7, until: 7, by: "0.0.0-test@1#dead" });
    expect(outageWorkInFlight(readOutageWork(store, id), "0.0.0-test@1#dead")).toBe(false);
  });

  it("without a daemon names none and is in flight whoever serves (R2's record)", async () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    const work = new OutageWork(
      store,
      id,
      () => 7 as EpochMs,
      () => {},
    );
    let end = () => {};
    const inFlight = work.track(() => new Promise<void>((r) => (end = r)));
    expect(readOutageWork(store, id)).toEqual({ since: 7 });
    expect(outageWorkInFlight(readOutageWork(store, id), null)).toBe(true);
    expect(outageWorkInFlight(readOutageWork(store, id), "0.0.0-test@2#next")).toBe(true);
    end();
    await inFlight;
  });

  it("reads an unparsable record as none", () => {
    const { repo, store } = repoWith([], []);
    const id = repo.mainId as WorktreeId;
    store.meta.set(worktreeMetaKey("outageWork", id), "{not json");
    expect(readOutageWork(store, id)).toBeNull();
  });
});
