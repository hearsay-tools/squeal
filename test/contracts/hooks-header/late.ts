import { formatDelta } from "../../../src/core/delivery/format.js";
import { endLate, lateMetaKey, lateNotes, type OwnRead } from "../../../src/core/delivery/late.js";
import { lateBoundMs } from "../../../src/core/delivery/late-bound.js";
import { readPresence } from "../../../src/core/presence/decide.js";
import { feedDeliveredMetaKey } from "../../../src/core/presence/stored.js";
import { headerView } from "../../../src/core/presence/views.js";
import type { EpochMs } from "../../../src/core/types/common.js";
import type { Consumer, Delta } from "../../../src/core/types/delivery.js";
import type { Store } from "../../../src/core/types/store.js";
import { command, merge } from "./headers.js";

const consumer = { worktreeId: "w", sessionId: "s", agentId: "main" } as Consumer;
const at = 150000 as EpochMs;
const paths = ["a 'b.ts", "b", "c", "d"];
interface Input {
  slot?: number | { ended: number };
  age?: number;
  files?: number;
  owed?: number;
  unknown?: number;
  from?: number;
  feed?: number;
  duration?: number;
  failed?: boolean;
  pending?: boolean;
  header?: object;
  saw?: boolean;
}
function synthetic(input: Input) {
  const key = lateMetaKey(consumer.worktreeId);
  const meta = new Map<string, string>();
  if (input.slot !== undefined) meta.set(key, JSON.stringify({ "s\nmain": input.slot }));
  if (input.feed !== undefined)
    meta.set(feedDeliveredMetaKey(consumer.worktreeId), String(input.feed));
  let mark: unknown = "keep";
  const store = {
    meta: {
      get: (k: string) => meta.get(k) ?? null,
      set: (k: string, v: string) => {
        if (k !== key) throw new Error("unexpected write");
        mark = JSON.parse(v)["s\nmain"] ?? null;
      },
    },
    worktrees: {
      get: () => ({
        daemon: { heartbeatAt: at, heartbeatIntervalMs: 1000, startedAt: 1, version: "1", pid: 7 },
      }),
    },
    consumers: { list: () => [{ consumer }] },
    revisions: {
      latest: () => ({ number: 9 }),
      get: () => ({ createdAt: at - (input.age ?? 90000) }),
    },
    runs: { get: () => null },
    results: {
      newestForTestFile: () =>
        input.duration === undefined
          ? []
          : [{ check: { kind: "file" }, durationMs: input.duration }],
    },
  } as unknown as Store;
  return { store, mark: () => mark };
}
function late(input: Input) {
  const { store, mark } = synthetic(input);
  const daemon = headerView(readPresence(store, consumer.worktreeId, at));
  const header = {
    revision: 9,
    daemon,
    listingRunners: ["Vitest", "pytest"],
    runnerPartPending: !!input.pending,
    ...input.header,
  } as unknown as Delta["header"];
  const own = {
    since: 2,
    revision: 9,
    refined: !input.pending,
    files: input.files ?? (input.pending ? 0 : 3),
    unknown: input.unknown ?? 0,
    owed: paths
      .slice(0, input.owed ?? (input.pending ? 0 : 1))
      .map((path, i) => ({ file: { path, project: "p" }, from: (input.from ?? 4) + i })),
  } as unknown as OwnRead;
  const notes = lateNotes(store, consumer, own, at, () => header);
  if (input.failed) endLate(store, consumer);
  else notes?.tell();
  const notice = input.failed ? undefined : notes;
  const delta = {
    header,
    entries: [],
    ownEdits: own.files
      ? { files: own.files, owed: own.owed.length, unknown: own.unknown, since: own.since }
      : undefined,
    sawEdit: input.saw ? { queued: own.files } : undefined,
    editsLate: notice?.late,
    caughtUp: notice?.caughtUp,
  } as unknown as Delta;
  return {
    kind: "late",
    command,
    header,
    own,
    input,
    expected: {
      mark: mark(),
      text: notice?.late || notice?.caughtUp || input.saw ? formatDelta(delta, command) : null,
    },
  };
}
export function lateCases() {
  const cases: Input[] = [
    {},
    { age: 60000 },
    { age: 60001, files: 1, saw: true },
    { duration: 45000 },
    { duration: 44999 },
    { slot: 4 },
    { slot: 4, owed: 0 },
    { slot: 4, owed: 0, unknown: 2 },
    { slot: 4, owed: 0, files: 0 },
    { slot: 4, owed: 0, failed: true },
    { slot: { ended: 4 } },
    { slot: { ended: 4 }, owed: 2 },
    { files: 4, owed: 4 },
    { feed: 2000 },
    { slot: 4, feed: 2000, owed: 0 },
    { pending: true },
    { pending: true, age: 60000 },
    { header: { testFilesListed: false } },
    { header: { noTestsAtEdit: true }, saw: true },
    { header: { holds: [merge] } },
    { saw: true, owed: 0 },
  ];
  const files = [40, null, 10, 90, 100, 30, 30].map((ms, i) => ({
    ms,
    part: i % 2 ? "a" : "b",
    width: 2.5,
  }));
  const bounds = [0, 1, 3, 4, 10].map((tierSize) => {
    const timing = { files, tierSize, startMs: 10, overheadMs: 2 };
    return { kind: "bound", command, timing, expected: lateBoundMs(timing) };
  });
  return [...cases.map(late), ...bounds];
}
