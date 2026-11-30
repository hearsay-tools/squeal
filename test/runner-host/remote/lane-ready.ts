/*
 * Spec 026 D10, D25.1 (row 026-64): the note a remote lane writes when it
 * is ready, and when a run there is proven, in either environment mode.
 * Under "match-local" (lane.ts) the lane says its runs "go there"; under
 * "remote-key", the default since D25, it names the remote machine and
 * says its results are keyed to it (`remoteKeyStatusLine`). Tests that do
 * not test the mode itself wait on these, so they run under the default.
 */

/** A lane note that says the lane is ready: its runs go there, in either mode. */
export const LANE_READY = / go there|; results keyed to remote environment/;

/** A lane note that says a run there was proven, in either mode. */
export const LANE_PROVEN = /go there; proven|results keyed to remote environment; proven/;

/** Whether `text`, a lane's note, says the lane is ready. */
export function laneReady(text: string | undefined): boolean {
  return text !== undefined && LANE_READY.test(text);
}
