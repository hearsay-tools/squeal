import { plural } from "../text.js";

/**
 * Row 011-445 (gh-338): the daemon's log line for a named wait's promotion
 * as it takes it: how many test files it moves up and for how long, how
 * many the wait's paths select, whether the cap cut the list, and whether
 * catch-up's quiet wait was ended. The cap cuts exactly when the wait asks
 * for the wake (row 024-01), so `capped` and the wake are one flag. An
 * older CLI sends no count: `selected unknown`. Example:
 * `promotion: 31 test files for 118 s, 512 selected, capped: yes, catch-up woken: yes`.
 */
export function promotionLogLine(
  files: number,
  withinMs: number,
  capped: boolean,
  selected: number | undefined,
): string {
  const count = selected === undefined ? "selected unknown" : `${selected} selected`;
  const yes = capped ? "yes" : "no";
  const within = Math.round(withinMs / 1_000);
  return `promotion: ${plural(files, "test file")} for ${within} s, ${count}, capped: ${yes}, catch-up woken: ${yes}`;
}
