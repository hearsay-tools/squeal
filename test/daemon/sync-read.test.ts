import { describe, expect, it } from "vitest";
import { syncRequest } from "../../src/cli/status-sync.js";
import { parseRequest } from "../../src/core/daemon/protocol.js";
import type { RelativePath } from "../../src/core/types/common.js";

/*
 * Spec 026 D14.5 (row 026-44): a `sync` request says whether it is a
 * snapshot read, which never wakes a deferred runner or a dormant remote,
 * or a wait. Absent is a wait, as a CLI from before it asks; only the
 * snapshot callers send `read: "snapshot"`.
 */

const paths = ["src/a.ts"] as RelativePath[];

describe("a sync request's read (spec 026 D14.5)", () => {
  it("the CLI sends snapshot only for a snapshot, and no read for a wait", () => {
    expect(syncRequest(paths, "snapshot")).toEqual({ type: "sync", paths, read: "snapshot" });
    expect(syncRequest([], "snapshot")).toEqual({ type: "sync", read: "snapshot" });
    expect(syncRequest(paths)).toEqual({ type: "sync", paths });
    expect(syncRequest(paths, "wait")).toEqual({ type: "sync", paths });
  });

  it("the daemon reads an absent read as a wait and refuses an unknown one", () => {
    expect(parseRequest(JSON.stringify({ type: "sync", paths }))).toEqual({ type: "sync", paths });
    expect(parseRequest(JSON.stringify({ type: "sync", read: "wait" }))).toEqual({ type: "sync" });
    expect(parseRequest(JSON.stringify({ type: "sync", paths, read: "snapshot" }))).toEqual({
      type: "sync",
      paths,
      read: "snapshot",
    });
    expect(parseRequest(JSON.stringify({ type: "sync", read: "peek" }))).toBe(
      '"read" must be "snapshot" or "wait"',
    );
  });
});
