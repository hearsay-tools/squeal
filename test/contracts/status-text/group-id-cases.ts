import { groupId } from "../../../src/core/status/standing-groups.js";
import type { OutstandingStanding } from "../../../src/core/types/standing.js";
import type { Kinds, TextCase } from "./case.js";

/*
 * Row 032-17: a standing's group (`groupId`) reads its batch's end and an
 * overrun's bound as local `timeText`, so two moments share a line exactly
 * when they share a local clock text. In Warsaw, 00:30 and 01:30 UTC on
 * 2026-10-25 both read 02:30:00 (one line), while 12:00 UTC on 2026-10-24
 * and 2026-10-25 read 14:00:00 and 13:00:00 (two lines). `squeal-states`
 * (`standing_groups.rs`) replays these through its injected zone.
 */

export const GROUP_ID_KINDS: Kinds = {
  groupId: (i) => groupId(i.standing as OutstandingStanding),
};

const TZ = "Europe/Warsaw";
const FALL_BACK_FIRST = Date.UTC(2026, 9, 25, 0, 30);
const FALL_BACK_SECOND = Date.UTC(2026, 9, 25, 1, 30);
const DAY_BEFORE = Date.UTC(2026, 9, 24, 12, 0);
const DAY_AFTER = Date.UTC(2026, 9, 25, 12, 0);
const ONE_SECOND = Date.UTC(2026, 6, 1, 12, 0, 10);

const queued = (estimatedEnd: number | null) => ({
  kind: "queued",
  lane: "slow",
  behind: 2,
  batch: { position: 1, of: 2, files: 3, estimatedEnd },
});
const running = (estimatedEnd: number) => ({
  kind: "running",
  lane: "slow",
  since: ONE_SECOND,
  files: 2,
  batch: { position: 2, of: 2, files: 1, estimatedEnd },
});
const overrun = (yieldsAt: number) => ({ kind: "unlisted", yields: { kind: "overrun", yieldsAt } });

const rows: [string, unknown][] = [
  ["queued, fall back, first 02:30", queued(FALL_BACK_FIRST)],
  ["queued, fall back, second 02:30", queued(FALL_BACK_SECOND)],
  ["queued, the day before the change at noon UTC", queued(DAY_BEFORE)],
  ["queued, the day after the change at noon UTC", queued(DAY_AFTER)],
  ["queued, no estimated end", queued(null)],
  ["running, one second, early", running(ONE_SECOND + 100)],
  ["running, one second, late", running(ONE_SECOND + 900)],
  ["running, the next second of the minute", running(ONE_SECOND + 1000)],
  ["overrun, fall back, first 02:30", overrun(FALL_BACK_FIRST)],
  ["overrun, fall back, second 02:30", overrun(FALL_BACK_SECOND)],
  ["overrun, the day before the change at noon UTC", overrun(DAY_BEFORE)],
  ["overrun, the day after the change at noon UTC", overrun(DAY_AFTER)],
];

export function groupIdCases(): TextCase[] {
  return rows.map(([name, standing]) => ({ kind: "groupId", name, input: { standing }, tz: TZ }));
}
