/*
 * Review 0.1.673 B1 (spec 026 D21.2, D21.4): a request a stacked remote
 * bound to no pool does not take, with why: its summary line, and under
 * `whenFull: "wait"` that it runs once a lease is claimed. Its answer
 * reads as no verdict, never as a completed run.
 */
export class RemoteUnbound extends Error {
  // Empty, so `String(error)` is the message alone, as the daemon's answer carries it.
  override readonly name = "";
}
