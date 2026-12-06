import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ownCount, readOwn } from "../../src/core/delivery/own-count.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { FILE, WT } from "../state/helpers.js";
import { C1, edit, key, OTHER_FILE, revision, setUp, store } from "./late-fixture.js";

/*
 * Row 005-162 (research high-fanout-unrun-and-remote-refusal, section 3, W1): the own count names
 * where its span begins (`since`) only when a counted file was last re-keyed before the latest
 * revision, so a header naming the latest revision's changed paths never reads as that
 * revision's own reach.
 */

beforeEach(() => setUp());
afterEach(() => store.close());

/** One watched edit re-keying `files`, each queued and owed. */
function affect(files: readonly (typeof FILE)[]) {
  edit(["src/a.ts"]);
  for (const file of files) key(file, `k-${file.path}-${revision}`, "queued");
  const marks = files.map((f) => ({ id: testFileId(f), open: revision, moved: revision }));
  recordRekeyed(store, WT, marks, []);
}

const counted = (since: number) => {
  const own = readOwn(store, C1, since, []);
  return own === null ? null : ownCount(own);
};

describe("the own count's span (row 005-162)", () => {
  it("names no span when every counted file was re-keyed at the latest revision", () => {
    affect([FILE, OTHER_FILE]);
    expect(counted(0)).toEqual({ files: 2, owed: 2 });
  });

  it("names no span when a later edit re-keys the same files again", () => {
    affect([FILE]);
    affect([FILE]);
    expect(counted(0)).toEqual({ files: 1, owed: 1 });
  });

  it("names the count's start when a counted file was re-keyed before the latest revision", () => {
    affect([FILE]);
    affect([OTHER_FILE]);
    expect(counted(0)).toEqual({ files: 2, owed: 2, since: 0 });
  });

  it("names a start after the session began as that revision", () => {
    affect([FILE]);
    const start = revision;
    affect([OTHER_FILE]);
    affect([FILE]);
    affect([OTHER_FILE]);
    expect(counted(start)).toEqual({ files: 2, owed: 2, since: start });
  });

  it("names no span when edits before the count's start re-keyed the earlier file", () => {
    affect([FILE]);
    affect([OTHER_FILE]);
    expect(counted(revision - 1)).toEqual({ files: 1, owed: 1 });
  });
});
