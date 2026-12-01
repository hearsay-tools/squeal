import { afterEach, describe, expect, it } from "vitest";
import { holdToldRow } from "../../../src/core/delivery/hold-told.js";
import { livenessToldRow, tellLiveness } from "../../../src/core/delivery/liveness.js";
import {
  type Carried,
  carried,
  type Heard,
  type Silent,
  type Spoken,
} from "../../../src/core/delivery/session-rows/at-tell.js";
import { readRow } from "../../../src/core/delivery/session-rows/io.js";
import { SESSION_ROWS } from "../../../src/core/delivery/session-rows/list.js";
import {
  defineRow,
  type ListedRow,
  type SessionRow,
} from "../../../src/core/delivery/session-rows/row.js";
import { tellGated } from "../../../src/core/delivery/session-rows/tell-walk.js";
import {
  type CommandHoldEntry,
  commandHoldMetaKey,
} from "../../../src/core/scheduler/hold-rows.js";
import { readHeader } from "../../../src/core/state/header.js";
import type { Consumer, Delta } from "../../../src/core/types/delivery.js";
import { type SessionRowName, type Store, worktreeMetaKey } from "../../../src/core/types/store.js";
import { freshStore, WT } from "../../state/helpers.js";

/*
 * Row 005-137 (`docs/specifications/005-agent-adoption/tasks/wave-35.md`):
 * pins the exact literal row lists each tell pass visits in order over
 * `SESSION_ROWS`, verifies that the Stop gate in `tellGated` is shared across
 * all gated rows (a third gated row whose change names an action causes Stop
 * to tell all three), and checks that tell moments cannot be forged outside
 * `at-tell.ts`.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };

// biome-ignore lint/suspicious/noExplicitAny: matches `ListedRow`
const isSlotRow = (row: ListedRow): row is SessionRow<any, any> => "parse" in row;

let openStore: Store | null = null;

afterEach(() => {
  openStore?.close();
  openStore = null;
});

describe("tell passes visit SESSION_ROWS in the design order (row 005-137)", () => {
  const slotRows = SESSION_ROWS.filter(isSlotRow);

  it("pins the rows visited by every tell pass as literal lists", () => {
    const heardRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "state" && r.tell.heard !== undefined)
      .map((r) => r.name);
    const gatedRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "gated")
      .map((r) => r.name);
    const newsRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "news")
      .map((r) => r.name);
    const silentRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "state" && r.tell.silent !== undefined)
      .map((r) => r.name);
    const spokenRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "state" && r.tell.spoken !== undefined)
      .map((r) => r.name);
    const liveHeaderRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "header" && r.tell.from === "live")
      .map((r) => r.name);
    const shownHeaderAndNewsRows: SessionRowName[] = slotRows
      .filter((r) => (r.tell.as === "header" && r.tell.from === "shown") || r.tell.as === "news")
      .map((r) => r.name);
    const handRows: SessionRowName[] = slotRows
      .filter((r) => r.tell.as === "hand")
      .map((r) => r.name);
    const outsideRows: SessionRowName[] = SESSION_ROWS.filter((r) => r.tell.as === "outside").map(
      (r) => r.name,
    );

    expect(heardRows).toEqual(["turn", "leaving"]);
    expect(gatedRows).toEqual(["livenessTold", "holdTold"]);
    expect(newsRows).toEqual(["commitTold"]);
    expect(silentRows).toEqual(["turn"]);
    expect(spokenRows).toEqual(["turn"]);
    expect(liveHeaderRows).toEqual(["revisionTold"]);
    expect(shownHeaderAndNewsRows).toEqual([
      "slowTierTold",
      "groupTiersTold",
      "commitTold",
      "countsOwed",
    ]);
    expect(handRows).toEqual(["edits", "editsLate", "viewMark"]);
    expect(outsideRows).toEqual([
      "harnessProcess",
      "consumerVersion",
      "uncoveredTold",
      "registrationOwed",
      "stopWait",
      "registered",
      "registeredLeft",
      "registeredKeys",
      "testCommandDenied",
    ]);
  });

  it("accounts for every one of the 21 rows without overlap across tell shapes", () => {
    const byShape = SESSION_ROWS.map((r) => `${r.name}:${r.tell.as}`);
    expect(byShape).toHaveLength(21);
    expect(byShape).toEqual([
      "livenessTold:gated",
      "revisionTold:header",
      "slowTierTold:header",
      "groupTiersTold:header",
      "commitTold:news",
      "countsOwed:header",
      "holdTold:gated",
      "turn:state",
      "harnessProcess:outside",
      "consumerVersion:outside",
      "edits:hand",
      "editsLate:hand",
      "uncoveredTold:outside",
      "registrationOwed:outside",
      "stopWait:outside",
      "leaving:state",
      "viewMark:hand",
      "registered:outside",
      "registeredLeft:outside",
      "registeredKeys:outside",
      "testCommandDenied:outside",
    ]);
  });
});

describe("tellGated applies one shared Stop gate across all gated rows (row 005-137)", () => {
  function setupNonActionChanges(at: number): Store {
    const store = freshStore();
    openStore = store;
    store.worktrees.upsert({
      id: WT,
      root: `/repo/${WT}`,
      commonDir: "/repo/.git",
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    store.consumers.register(C1, at);
    store.worktrees.setDaemon(WT, {
      socketPath: "/run/squeal.sock",
      startedAt: 1,
      heartbeatAt: at,
      heartbeatIntervalMs: 60_000,
      squealVersion: "0.0.0-test",
      token: "live",
    });
    // Non-action liveness change: daemon recovered from gone to validating.
    store.transaction(() => {
      tellLiveness(store, C1, { state: "gone", notes: [] });
    });
    // Non-action hold change: a command hold started (only merge holds act at Stop).
    const entry: CommandHoldEntry = {
      token: "t1",
      since: at - 1_000,
      until: at + 600_000,
      command: "pnpm test",
      wrapper: null,
      child: null,
    };
    store.meta.set(commandHoldMetaKey(WT), JSON.stringify({ v: 1, entries: [entry] }));
    return store;
  }

  function makeThirdGatedRow(acts: boolean) {
    return defineRow({
      name: "testCommandDenied",
      key: (id) => worktreeMetaKey("testCommandDenied", id),
      parse: (stored): number | null => (typeof stored === "number" ? stored : null),
      stored: (value) => value,
      clear: "write",
      registration: { kept: "a test row" },
      end: { left: "a test row" },
      tell: {
        as: "gated",
        probe: (_at, told) => (told() === 7 ? null : 7),
        actsAtStop: () => acts,
        next: (change) => change,
        part: (): Partial<Delta> => ({ slowTierChanged: true }),
      },
    });
  }

  it("stays silent at Stop when none of the three gated rows names an action", () => {
    const at = 100_000;
    const store = setupNonActionChanges(at);
    const third = makeThirdGatedRow(false);
    const rows: readonly ListedRow[] = [livenessToldRow, holdToldRow, third];

    const result = store.transaction(() => {
      const lit = carried(store, C1, { liveness: true, at, stop: true, commonDir: undefined });
      if (lit === null) throw new Error("expected Carried");
      return tellGated(lit, { transitions: false }, rows);
    });

    expect(result.told).toBe(false);
    expect(result.parts(readHeader(store, WT))).toEqual({});
    expect(readRow(store, C1, livenessToldRow)).toEqual({ state: "gone", notes: [] });
    expect(readRow(store, C1, holdToldRow)).toEqual([]);
    expect(readRow(store, C1, third)).toBeNull();
  });

  it("tells and records all three gated rows at Stop when the third row names an action", () => {
    const at = 100_000;
    const store = setupNonActionChanges(at);
    const third = makeThirdGatedRow(true);
    const rows: readonly ListedRow[] = [livenessToldRow, holdToldRow, third];

    const result = store.transaction(() => {
      const lit = carried(store, C1, { liveness: true, at, stop: true, commonDir: undefined });
      if (lit === null) throw new Error("expected Carried");
      return tellGated(lit, { transitions: false }, rows);
    });

    expect(result.told).toBe(true);
    const parts = result.parts(readHeader(store, WT));
    expect(parts.liveness?.state).toBe("alive");
    expect(parts.holds).toHaveLength(1);
    expect(parts.holds?.[0]?.kind).toBe("on-hold");
    expect(parts.slowTierChanged).toBe(true);
    // All three rows were recorded in the store.
    expect(readRow(store, C1, livenessToldRow)).toEqual({ state: "validating", notes: [] });
    expect(readRow(store, C1, holdToldRow)).toHaveLength(1);
    expect(readRow(store, C1, third)).toBe(7);
  });
});

describe("tell moments are branded and cannot be forged outside at-tell.ts", () => {
  it("rejects plain object literals at compile time", () => {
    const store = freshStore();
    openStore = store;
    // @ts-expect-error Heard brand symbol is not exported
    const _h: Heard = { moment: "heard", store, consumer: C1, stop: false };
    // @ts-expect-error Carried brand symbol is not exported
    const _c: Carried = {
      moment: "carried",
      store,
      consumer: C1,
      at: 1,
      stop: false,
      commonDir: undefined,
    };
    // @ts-expect-error Silent brand symbol is not exported
    const _si: Silent = { moment: "silent", silent: true, store, consumer: C1, trim: null };
    // @ts-expect-error Spoken brand symbol is not exported
    const _sp: Spoken = {
      moment: "spoken",
      silent: false,
      store,
      consumer: C1,
      at: 1,
      stop: false,
      idle: false,
    };
    expect([_h, _c, _si, _sp]).toHaveLength(4);
  });
});
