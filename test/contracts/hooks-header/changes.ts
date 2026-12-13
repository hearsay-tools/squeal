import { formatDelta } from "../../../src/core/delivery/format.js";
import {
  type HoldsChange,
  holdChanges,
  holdToldRow,
} from "../../../src/core/delivery/hold-told.js";
import { CLEAR } from "../../../src/core/delivery/session-rows/row.js";
import { toldAtStop } from "../../../src/core/delivery/stop-news.js";
import type { Presence } from "../../../src/core/presence/decide.js";
import { readTold } from "../../../src/core/presence/told.js";
import { headerView, newsChange, toldOf } from "../../../src/core/presence/views.js";
import type { Delta } from "../../../src/core/types/delivery.js";
import { alive, command, down, merge } from "./headers.js";

const before = [{ id: "a", ended: { cause: "command", command: "build", pid: 2 } }];
const now = [{ id: "merge", hold: merge }];
const handing = { from: "1", to: "2", since: 50, overdue: false };
const short = { of: "new", claimed: "2", version: "1", since: 500 };
const start = { since: 1, mark: "start" };
const cases = [
  {},
  { rest: { kind: "quiet" } },
  { rest: { kind: "overdue" }, prior: "down" },
  { prior: { startingSince: 85000 }, stopped: true },
  { prior: { startingSince: 79999 }, stopped: true },
  { start },
  { start: { ...start, since: 30000 } },
  { start, marks: { kind: "locked", stopped: true } },
  { start, prior: { state: "starting", notes: ["start slow", "last one died"] } },
  { stopping: handing },
  { stopping: handing, transitions: true },
  { stopping: { ...handing, overdue: true } },
  { late: 59999 },
  { late: 60000 },
  { before },
  { alive: true, before },
  { alive: true, before, stop: false },
  { alive: true, before, now, prior: "down" },
  { alive: true, now },
  { alive: true, now, before: [{ id: "merge", ended: { cause: "merge" } }] },
  { alive: true, prior: "down" },
  { alive: true, prior: "down", stop: false },
  { alive: true, short, prior: { short: "new" } },
  { alive: true, short, prior: { short: "old" } },
];
function presence(input: (typeof cases)[number]) {
  const at = 90000;
  return {
    at,
    record: null,
    heartbeat: input.alive ? alive : { ...down, since: 100 },
    rest: input.rest ?? null,
    stopping: input.stopping ?? null,
    stopped: input.stopped ?? false,
    start: input.start ?? null,
    marks: input.marks ?? null,
    short: input.short ?? null,
    late: null,
    heartbeatLate: () => (input.late ? { ageMs: input.late } : null),
  } as unknown as Presence;
}
function holdMark(shown: HoldsChange | null) {
  if (!shown) return "keep";
  const tell = holdToldRow.tell;
  if (tell.as !== "gated") throw new Error("hold admission changed");
  const next = tell.next({
    now: [...shown.now],
    ended: [...shown.ended],
    started: [...shown.started],
  });
  return next === CLEAR ? null : next;
}
export function changes() {
  return cases.map((input) => {
    const p = presence(input);
    const prior = readTold(input.prior);
    const { change, forgetRest } = newsChange(p, prior);
    const holds = input.now ?? [];
    const old = input.before ?? [];
    const ended = old.filter((b) => !holds.some((k) => k.id === b.id)).map((b) => b.ended);
    const started = holds.filter((k) => !old.some((b) => k.id === b.id)).map((k) => k.hold);
    const held =
      input.alive && (started.length || ended.length)
        ? ({ now: holds, ended, started } as unknown as HoldsChange)
        : null;
    const { live, held: shown } = toldAtStop(
      { stop: input.stop ?? true, transitions: input.transitions ?? false },
      { live: change, held },
    );
    const header = {
      revision: 7,
      daemon: headerView(p),
      holds: holds.map((k) => k.hold),
      testFilesByPhase: { queued: 2, running: 1 },
    };
    const delta = {
      header: { ...header, daemon: headerView(p, prior) },
      entries: [],
      ...(live ? { liveness: live } : {}),
      ...(shown ? { holds: holdChanges(shown, header as unknown as Delta["header"]) } : {}),
    } as unknown as Delta;
    return {
      kind: "changes",
      command,
      header,
      input,
      expected: {
        forgetRest,
        mark: live ? toldOf(live) : null,
        holds: holdMark(shown),
        text: live || shown ? formatDelta(delta, command) : null,
      },
    };
  });
}
