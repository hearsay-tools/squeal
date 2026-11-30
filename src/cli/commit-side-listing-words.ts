/*
 * Row 023-94 (issue #329; spec 023 D7.3, D7.6, spec 026 D14.6, D21.4): shared
 * wording constants for a commit daemon whose listing never completed (its
 * remote is dormant, a stack waits for a lease, it could not open its runners,
 * or the remote was refused or lost). Both `status-at-side-words.ts` and
 * `proof-side-words.ts` build their incomplete-listing texts from `UnlistedWhy`
 * data using these constants.
 */

/**
 * What a commit daemon's dormant remote reads: `dormantUnlisted` names a
 * code edit and `squeal run`, neither of which reaches a commit daemon, so
 * here the retry alone says what wakes it. A lease wait reads as plain
 * status says it (D21.4).
 */
export const COMMIT_DORMANT = "tests not listed: remote dormant";

/** Review 0.1.675 S1: what a commit daemon that could not open its runners reads, before why. */
export const OPEN_FAILED = "could not open its runners";

/** The retry of a proof: the call itself, which wakes the commit daemon again. */
export const PROOF_RETRY = "run the same squeal proof again to wake it";

/** The retry of `status --at --run`: the call itself, which wakes the commit daemon again. */
export const RUN_RETRY = "run the same squeal status --at --run again to wake it";
