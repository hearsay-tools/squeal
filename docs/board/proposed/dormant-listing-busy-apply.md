# dormant-listing-busy-apply a dormant listing the store refused while busy is never applied

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| dormant-listing-busy-apply a dormant listing whose apply turn meets `database is locked` is dropped, and the worktree reads `tests not listed` until its first code edit or run | proposed (task a038f446, 2026-12-05, read from the Squawk repository's daemon logs, not reproduced; human decision needed) | Spec 026 D28.1, D28.3. `DormantListingTask.launch` (`src/core/scheduler/dormant-listing.ts`) applies the listing in one lock turn and on any error logs `could not apply the dormant listing` (`:98`) and settles; nothing retries it. In the Squawk repository's logs (2026-12-02 to 2026-12-04) about 916 listing calls: 806 listed (median 1.6 s, p90 3.8 s), 84 aborted by a wake, 19 hit the 10 s deadline, 7 waited out the permit, and 23 of the 806 listings were lost to `database is locked` in the apply turn. Related: row 011-104 (a revision the store refused while busy is applied later), row 011-467 (an install that ends a wait never launches the listing). Owner: spec 026 (dormant listing) with spec 011 (store contention). | A listing whose apply turn fails on a busy store is applied once the store is free (or a test shows why it must not), and the worktree reads its test files listed without a code edit. |
