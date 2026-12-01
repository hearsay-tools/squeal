import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { park, tellRegistered } from "../../../src/core/delivery/registered.js";
import { readRow, writeRow } from "../../../src/core/delivery/session-rows/io.js";
import { SESSION_ROWS } from "../../../src/core/delivery/session-rows/list.js";
import {
  CLEAR,
  KEEP,
  type OwnRow,
  type SessionRow,
} from "../../../src/core/delivery/session-rows/row.js";
import { slot } from "../../../src/core/delivery/slots.js";
import { countStopHold, readStopHolds, START_IDLE } from "../../../src/core/delivery/turn.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import {
  type SessionRowName,
  WORKTREE_META_ROWS,
  type WorktreeMetaRow,
  worktreeMetaKey,
} from "../../../src/core/types/store.js";
import { freshStore, WT } from "../../state/helpers.js";

/*
 * Row 005-134 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * verifies the 21 per-session meta rows against `WORKTREE_META_ROWS`, pins the
 * list's design order, round-trips every slot row through `writeRow` / `readRow`
 * on a real store, checks absent readings, and scans `src/` so `readSlot(` and
 * `writeSlot(` live only in `slots.ts` and `session-rows/io.ts`.
 */

const DESIGN_ORDER: readonly SessionRowName[] = [
  "livenessTold",
  "revisionTold",
  "slowTierTold",
  "groupTiersTold",
  "commitTold",
  "countsOwed",
  "holdTold",
  "turn",
  "harnessProcess",
  "consumerVersion",
  "edits",
  "editsLate",
  "uncoveredTold",
  "registrationOwed",
  "stopWait",
  "leaving",
  "viewMark",
  "registered",
  "registeredLeft",
  "registeredKeys",
  "testCommandDenied",
];

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const SRC = join(import.meta.dirname, "../../../src");

type Entry = (typeof SESSION_ROWS)[number];
const isSlotRow = (row: Entry): row is Exclude<Entry, OwnRow<SessionRowName>> => "parse" in row;
const isOwnRow = (row: Entry): row is Extract<Entry, OwnRow<SessionRowName>> => "holds" in row;

interface RowSample {
  readonly absent: unknown;
  readonly sample: unknown;
}

const SLOT_SAMPLES: Readonly<
  Record<Exclude<SessionRowName, "registeredLeft" | "registeredKeys">, RowSample>
> = {
  livenessTold: { absent: "alive", sample: { state: "validating", notes: [] } },
  revisionTold: { absent: null, sample: 42 },
  slowTierTold: { absent: null, sample: "[1,1,0,0,5,null]" },
  groupTiersTold: { absent: null, sample: '[["e2e","waiting"]]' },
  commitTold: { absent: null, sample: "abc1234+" },
  countsOwed: { absent: false, sample: true },
  holdTold: { absent: [], sample: [{ id: "merge", ended: { cause: "merge" } }] },
  turn: { absent: START_IDLE, sample: { turn: "in-turn" } },
  harnessProcess: { absent: null, sample: { pid: 101, startTime: 10, pidNamespace: "pid:[1]" } },
  consumerVersion: { absent: null, sample: "0.1.706" },
  edits: { absent: null, sample: { since: 3, said: true } },
  editsLate: { absent: null, sample: { ended: 7 } },
  uncoveredTold: { absent: [], sample: ["src/a.ts", "src/b.ts"] },
  registrationOwed: { absent: null, sample: { primer: true } },
  stopWait: { absent: null, sample: { registeredAt: 1_000, "claude-code": "0.1.706" } },
  leaving: { absent: null, sample: { at: 5_000 } },
  viewMark: { absent: null, sample: { mark: 9, at: 2_000 } },
  registered: {
    absent: null,
    sample: { since: 4, gaps: [[5, 8]], scanned: 100, head: "deadbeef" },
  },
  testCommandDenied: { absent: null, sample: 12 },
};

function registrySessionRows(): WorktreeMetaRow[] {
  return (Object.keys(WORKTREE_META_ROWS) as WorktreeMetaRow[]).filter((name) => {
    const entry = WORKTREE_META_ROWS[name];
    return "session" in entry && entry.session === true;
  });
}

function sourceFiles(dir: string): { path: string; text: string }[] {
  return readdirSync(dir, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".ts"))
    .map((entry) => join(entry.parentPath, entry.name))
    .map((path) => ({ path: relative(SRC, path), text: readFileSync(path, "utf8") }));
}

describe("SESSION_ROWS registry, order and keys (row 005-134)", () => {
  it("lists every session: true entry of WORKTREE_META_ROWS once, and nothing else", () => {
    const listed = SESSION_ROWS.map((row) => row.name);
    const registered = registrySessionRows();
    expect(new Set(listed).size).toBe(listed.length);
    expect([...listed].sort()).toEqual([...registered].sort());
    expect(listed).toHaveLength(21);
  });

  it("matches the design order", () => {
    expect(SESSION_ROWS.map((row) => row.name)).toEqual(DESIGN_ORDER);
  });

  it("builds each row's exact meta key", () => {
    for (const row of SESSION_ROWS) {
      expect(row.key(WT), row.name).toBe(worktreeMetaKey(row.name, WT));
    }
  });
});

describe("slot row storage round trip and absent readings (row 005-134)", () => {
  const slotRows = SESSION_ROWS.filter(isSlotRow);

  it("covers all 19 slot rows", () => {
    expect(slotRows).toHaveLength(19);
    expect(slotRows.map((r) => r.name).sort()).toEqual(Object.keys(SLOT_SAMPLES).sort());
  });

  it.each(slotRows)("$name: absent reading, writeRow/readRow round trip, KEEP and CLEAR", (row) => {
    const store = freshStore();
    store.consumers.register(C1, 1_000);
    const { absent, sample } = SLOT_SAMPLES[row.name as keyof typeof SLOT_SAMPLES];
    const typed = row as SessionRow<unknown, unknown>;

    expect(readRow(store, C1, typed)).toEqual(absent);

    store.transaction(() => writeRow(store, C1, typed, KEEP));
    expect(readRow(store, C1, typed)).toEqual(absent);
    expect(store.meta.get(row.key(WT))).toBeNull();

    store.transaction(() => writeRow(store, C1, typed, sample));
    expect(readRow(store, C1, typed)).toEqual(sample);

    store.transaction(() => writeRow(store, C1, typed, CLEAR));
    expect(readRow(store, C1, typed)).toEqual(absent);
  });

  it("turn merge keeps stored stopHolds across writeRow and CLEAR drops both", () => {
    const store = freshStore();
    store.consumers.register(C1, 1_000);
    const turnRow = slotRows.find((r) => r.name === "turn") as SessionRow<unknown, unknown>;

    store.transaction(() => {
      writeRow(store, C1, turnRow, { turn: "in-turn" });
      countStopHold(store, C1);
      writeRow(store, C1, turnRow, START_IDLE);
    });
    expect(readRow(store, C1, turnRow)).toEqual(START_IDLE);
    expect(readStopHolds(store, C1)).toBe(1);

    store.transaction(() => writeRow(store, C1, turnRow, CLEAR));
    expect(readStopHolds(store, C1)).toBe(0);
  });

  it("own-writer rows report holds accurately for registeredLeft and registeredKeys", () => {
    const store = freshStore();
    store.consumers.register(C1, 1_000);
    const ownRows = SESSION_ROWS.filter(isOwnRow);
    expect(ownRows.map((r) => r.name)).toEqual(["registeredLeft", "registeredKeys"]);
    const [registeredLeft, registeredKeys] = ownRows;
    const slotName = slot(C1);

    expect(registeredLeft?.holds(store, WT, slotName)).toBe(false);
    expect(registeredKeys?.holds(store, WT, slotName)).toBe(false);

    store.transaction(() => {
      tellRegistered(store, C1, 1, { at: 1_000, scanned: null });
    });
    expect(registeredKeys?.holds(store, WT, slotName)).toBe(true);
    expect(registeredLeft?.holds(store, WT, slotName)).toBe(false);

    store.transaction(() => {
      park(store, C1, 2_000);
    });
    expect(registeredLeft?.holds(store, WT, slotName)).toBe(true);
  });
});

describe("source scan: readSlot and writeSlot live only in slots.ts and session-rows/io.ts", () => {
  it("finds no writeSlot( or readSlot( call outside slots.ts and session-rows/io.ts", () => {
    const allowed = new Set(["core/delivery/slots.ts", "core/delivery/session-rows/io.ts"]);
    const offenders = sourceFiles(SRC)
      .filter(({ path, text }) => !allowed.has(path) && /\b(?:readSlot|writeSlot)\(/.test(text))
      .map(({ path }) => path);
    expect(offenders).toEqual([]);
  });
});
