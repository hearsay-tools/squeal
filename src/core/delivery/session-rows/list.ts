import { stopWaitRow } from "../../slow/stop-wait.js";
import { registeredKeysRow } from "../../state/before-edits.js";
import type { SessionRowName } from "../../types/store.js";
import { commitToldRow } from "../commit-told.js";
import { consumerVersionRow } from "../consumer-version.js";
import { countsOwedRow } from "../counts-owed.js";
import { editsRow } from "../edits.js";
import { harnessProcessRow } from "../harness-process.js";
import { holdToldRow } from "../hold-told.js";
import { editsLateRow } from "../late.js";
import { leavingRow } from "../leaving.js";
import { livenessToldRow, revisionToldRow } from "../liveness.js";
import { registeredLeftRow, registeredRow } from "../registered.js";
import { registrationOwedRow } from "../registration-owed.js";
import { groupTiersToldRow, slowTierToldRow } from "../slow-told.js";
import { testCommandDeniedRow } from "../test-command-denied.js";
import { turnRow } from "../turn.js";
import { uncoveredToldRow } from "../uncovered.js";
import { viewMarkRow } from "../view-mark.js";
import type { ListedRow } from "./row.js";

/*
 * The 21 per-session `meta` rows in the design order (`told-facts.md`,
 * row 005-134). Registration, telling and end-of-session walks iterate this
 * single list so no pass can omit a row silently.
 */

const ROWS = [
  livenessToldRow,
  revisionToldRow,
  slowTierToldRow,
  groupTiersToldRow,
  commitToldRow,
  countsOwedRow,
  holdToldRow,
  turnRow,
  harnessProcessRow,
  consumerVersionRow,
  editsRow,
  editsLateRow,
  uncoveredToldRow,
  registrationOwedRow,
  stopWaitRow,
  leavingRow,
  viewMarkRow,
  registeredRow,
  registeredLeftRow,
  registeredKeysRow,
  testCommandDeniedRow,
] as const satisfies readonly ListedRow[];

type ListedSessionRowName = (typeof ROWS)[number]["name"];
type MissingSessionRow = Exclude<SessionRowName, ListedSessionRowName>;
const _assertEverySessionRowListed: [MissingSessionRow] extends [never]
  ? true
  : readonly ["missing session row", MissingSessionRow] = true;
void _assertEverySessionRowListed;

/** Every per-session row, in the order each walk visits them. Typed as the list's common row: the build emits declarations, and a row's value type is its own file's. */
export const SESSION_ROWS: readonly ListedRow[] = ROWS;
