import { CLASS_CASES } from "./cases-classes.js";
import { OUTCOME_CASES } from "./cases-outcomes.js";
import { SETUP_AND_LISTING_CASES } from "./cases-setups.js";
import { WAIT_CASES } from "./cases-waits.js";
import type { VerdictCase } from "./types.js";

export type { Expected, ExpectedFile, Seeded, VerdictCase } from "./types.js";

/** All verdict table cases, in brief order (row 011-475). */
export const CASES: readonly VerdictCase[] = [
  ...CLASS_CASES,
  ...SETUP_AND_LISTING_CASES,
  ...WAIT_CASES,
  ...OUTCOME_CASES,
];
