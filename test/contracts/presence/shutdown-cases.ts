import {
  base,
  claim,
  cleared,
  EXIT,
  exitNote,
  FEED,
  HANDOFF,
  INCARNATION,
  LATE,
  NOTES,
  NOW,
  note,
  recorded,
  SHORT,
  STARTED,
  spawnAt,
  TOKEN,
  TOKEN_KEY,
  VERSION,
} from "./case-kit.js";
import type { DaemonCase } from "./fixture.js";

/*
 * Row 032-12: the daemon presence cases of a shutdown, a handoff, a short
 * handoff, a late change feed, and the start token and notes they read.
 */

/** Shutdowns, handoffs, short handoffs, a late feed, and the token and notes they read. */
export const SHUTDOWN_CASES: DaemonCase[] = [
  {
    ...base,
    name: "stopping-exit-row",
    row: recorded(LATE),
    meta: { [EXIT]: INCARNATION },
    lock: "held",
  },
  {
    ...base,
    name: "stopping-exit-note-claim",
    row: recorded(LATE),
    meta: {
      [NOTES]: JSON.stringify([note(9_000), exitNote(20_000)]),
      [HANDOFF]: claim(INCARNATION, 25_000, 100_000),
    },
    lock: "held",
  },
  {
    ...base,
    name: "stopping-overdue",
    row: recorded(200_000),
    meta: { [EXIT]: INCARNATION },
    lock: "held",
  },
  {
    ...base,
    name: "stopping-claim-other-daemon",
    row: recorded(LATE),
    meta: { [EXIT]: INCARNATION, [HANDOFF]: claim("0.1.700@1#x", 25_000, 100_000) },
    lock: "held",
  },
  {
    ...base,
    name: "shutdown-lock-free",
    row: recorded(LATE),
    meta: { [EXIT]: INCARNATION },
    lock: "free",
  },
  { ...base, name: "shutdown-no-lock-file", row: recorded(LATE), meta: { [EXIT]: INCARNATION } },
  {
    ...base,
    name: "shutdown-start-mark",
    row: recorded(LATE),
    meta: { [EXIT]: INCARNATION },
    lock: "held",
    starting: { process: "alive", startTime: "same" },
    startingMtimeMs: NOW - 3_000,
  },
  { ...base, name: "stopping-alive", row: recorded(2_000), meta: { [EXIT]: INCARNATION } },
  {
    ...base,
    name: "handoff-record-cleared",
    row: cleared(5_000),
    meta: { [HANDOFF]: claim(INCARNATION, 4_000, 100_000) },
  },
  {
    ...base,
    name: "handoff-record-cleared-with-spawn",
    row: cleared(5_000),
    meta: { [HANDOFF]: claim(INCARNATION, 4_000, 100_000) },
    spawned: spawnAt(1_000),
  },
  {
    ...base,
    name: "handoff-expired-with-spawn",
    row: cleared(5_000),
    meta: { [HANDOFF]: claim(INCARNATION, 140_000, 0) },
    spawned: spawnAt(1_000),
  },
  {
    ...base,
    name: "handoff-from-without-at",
    row: cleared(5_000),
    meta: { [HANDOFF]: claim("old", 4_000, 100_000) },
  },
  {
    ...base,
    name: "handoff-from-at-first",
    row: cleared(5_000),
    meta: { [HANDOFF]: claim("@x", 4_000, 100_000) },
  },
  { ...base, name: "handoff-malformed", row: cleared(5_000), meta: { [HANDOFF]: '{"from":1}' } },
  {
    ...base,
    name: "short-handoff",
    row: recorded(1_000),
    meta: {
      [SHORT]: JSON.stringify({
        of: INCARNATION,
        version: VERSION,
        claimed: "0.1.801",
        at: STARTED,
      }),
    },
  },
  {
    ...base,
    name: "short-handoff-other",
    row: recorded(1_000),
    meta: { [SHORT]: JSON.stringify({ of: "x", version: VERSION, claimed: "0.1.801", at: 1 }) },
  },
  {
    ...base,
    name: "short-handoff-no-token",
    row: recorded(1_000, { token: null }),
    meta: {
      [SHORT]: JSON.stringify({
        of: `${VERSION}@${STARTED}`,
        version: VERSION,
        claimed: "c",
        at: 5,
      }),
    },
  },
  { ...base, name: "feed-late", row: recorded(1_000), meta: { [FEED]: String(NOW - 60_001) } },
  { ...base, name: "feed-at-bound", row: recorded(1_000), meta: { [FEED]: String(NOW - 60_000) } },
  {
    ...base,
    name: "feed-predecessor",
    row: recorded(1_000),
    meta: { [FEED]: String(STARTED - 1) },
  },
  { ...base, name: "feed-spaces", row: recorded(1_000), meta: { [FEED]: ` ${NOW - 70_000}\n` } },
  { ...base, name: "feed-exponent", row: recorded(1_000), meta: { [FEED]: "1.7654023e12" } },
  { ...base, name: "feed-hex", row: recorded(1_000), meta: { [FEED]: "0x19B0A1B5D00" } },
  { ...base, name: "feed-empty", row: recorded(1_000), meta: { [FEED]: "" } },
  { ...base, name: "feed-text", row: recorded(1_000), meta: { [FEED]: "12abc" } },
  { ...base, name: "feed-infinity", row: recorded(1_000), meta: { [FEED]: "-Infinity" } },
  {
    ...base,
    name: "feed-late-stopping",
    row: recorded(1_000),
    meta: { [FEED]: String(NOW - 70_000), [EXIT]: INCARNATION },
  },
  {
    ...base,
    name: "token-absent",
    row: recorded(LATE, { token: null }),
    meta: { [EXIT]: INCARNATION },
    lock: "held",
  },
  {
    ...base,
    name: "token-malformed",
    row: recorded(LATE),
    meta: { [TOKEN_KEY]: "{tok", [EXIT]: INCARNATION },
    lock: "held",
  },
  {
    ...base,
    name: "token-other-start",
    row: recorded(LATE),
    meta: {
      [TOKEN_KEY]: JSON.stringify({ startedAt: STARTED + 1, squealVersion: VERSION, token: TOKEN }),
      [EXIT]: INCARNATION,
    },
    lock: "held",
  },
  {
    ...base,
    name: "token-whole-real-start",
    row: recorded(LATE),
    meta: {
      [TOKEN_KEY]: `{"startedAt":${STARTED}.0,"squealVersion":"${VERSION}","token":"${TOKEN}"}`,
      [EXIT]: INCARNATION,
    },
    lock: "held",
  },
  {
    ...base,
    name: "notes-exit-past-cap",
    row: recorded(LATE),
    meta: {
      [NOTES]: JSON.stringify([exitNote(50_000), ...Array.from({ length: 20 }, () => note(1_000))]),
    },
    lock: "held",
  },
  {
    ...base,
    name: "notes-exit-topic-superseded",
    row: recorded(LATE),
    meta: {
      [NOTES]: JSON.stringify([{ ...exitNote(20_000), topic: "t" }, note(5_000, { topic: "t" })]),
    },
    lock: "held",
  },
  {
    ...base,
    name: "notes-malformed-items",
    row: recorded(LATE),
    meta: {
      [NOTES]: JSON.stringify([
        { at: NOW - 40_000, text: "no revision", exitOf: INCARNATION },
        null,
        [1],
        note(15_000, { exitOf: INCARNATION, topic: 5 }),
      ]),
    },
    lock: "held",
  },
  { ...base, name: "notes-not-json", row: recorded(LATE), meta: { [NOTES]: "[" }, lock: "held" },
];
