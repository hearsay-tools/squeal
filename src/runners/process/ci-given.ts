import { ownMap } from "../../core/ci/own-map.js";
import { ownNodeOptions } from "./recorders.js";

/*
 * Spec 018 D8 (row 018-107 (b)): what `squeal ci record` tells its command
 * it was given, in `SQUEAL_CI_GIVEN` (`src/runners/ci-runtime/hidden.cjs`).
 * Once its hooks have loaded, the command's Node process restores these
 * values, so it sees the environment it would see unrecorded: its
 * `NODE_OPTIONS` as the job gave it, without Squeal's recorders (which `ci
 * record` leaves out of the command either way), unset when the job set none,
 * and none of the `SQUEAL_CI_` or `SQUEAL_OBSERVE` variables the recording
 * set. The children it starts are told the same by its spawn wrapper.
 */

/** The variable; `hidden.cjs` reads it. */
export const CI_GIVEN_VARIABLE = "SQUEAL_CI_GIVEN";

/** Whether the recording may set `name` in a command's env. */
const recordingName = (name: string): boolean =>
  name === "NODE_OPTIONS" ||
  name === "SQUEAL_OBSERVE" ||
  (name.startsWith("SQUEAL_CI_") && name !== CI_GIVEN_VARIABLE);

/**
 * `command`, the env a recorded command runs with, with `SQUEAL_CI_GIVEN`:
 * for each name the recording may have set there, what `inherited`, the env
 * the command would run with unrecorded, gives it.
 */
export function withGiven(
  inherited: NodeJS.ProcessEnv,
  command: NodeJS.ProcessEnv,
): NodeJS.ProcessEnv {
  const options = inherited.NODE_OPTIONS;
  const own = options === undefined ? null : (ownNodeOptions(options) ?? null);
  const given = ownMap(
    Object.keys(command)
      .filter(recordingName)
      .map((name) => [name, name === "NODE_OPTIONS" ? own : null] as const),
  );
  return { ...command, [CI_GIVEN_VARIABLE]: JSON.stringify(given) };
}
