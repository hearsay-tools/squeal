PASS 80100ae1abdd79601864cfa9d9cb31513a29aae2

Range: `96b9fce9f439660c746d62b4dcb59a930d3fa485..80100ae1abdd79601864cfa9d9cb31513a29aae2`.
Zero blockers; two notes. Reviewed against the supplied 521/529 records,
032 D15–16 and current process steps 5, 6a and 6d.

## Findings

1. **Proven, non-blocking:** `rust/crates/squeal-daemon/src/hook_read/owner/projection.rs:62`
   tags every `cache::live` `InvalidQuery` as movement. This includes lasting
   corruption, such as a malformed view mark (`test_news/rows.rs:64`), and
   capacity limits (`rows.rs:38`). These still refuse. The effect is up to
   four extra bounded reads and 150 ms of sleeps, subject to the deadline.
   A small follow-up could distinguish publication mismatches from invalid
   stored data. No evidence is accepted by relaxing a comparison.
2. **Proven, documentation only:**
   `rust/crates/squeal-daemon/src/service/hooks/drive/boundary/NOTES.md:35`
   says a lost policy refuses at once. A policy change between reads can
   instead withdraw the publication and take the existing saved-only branch
   (`boundary.rs:165`). My probe returned one header saying “Recorded at
   revision 0; workspace not confirmed.” It claimed no current result and
   its positive vote cleared the debt. Clarify that the sentence describes
   a failed policy comparison, not every concurrent policy edit.

The failed projection and its guard leave scope together. `seen` retains
only authority: turn, exact debt and saved-seed digest. Once set, those must
still match before another presentation is built. Before it is set, the
original consumer, receipt reservation and live owner remain pinned; a
missing debt cannot manufacture registration. The results-catch-up test
exercises a failure before `seen` is set. Offer happens once, after the loop.

All retry sleeps are outside SQL and registry locks. They retain the same
receipt reservation, not clone-wide lifecycle exclusion. The original
deadline survives; owner/pin checks follow sleep. Client cancellation still
gates output and acceptance, so an abandoned read cannot pay registration.
The quiet-start test proves one read. Ordinary news uses its existing path.

`WouldBlock` in a projection is retryable contention or withdrawal. Initial
`published` contention already means no stable proof. Owner loss and timeout
remain terminal. The new SQL error payload differs internally, but Stop and
ordinary hooks still refuse through the same service error. History does
not acquire these projections; `Opening::read` restores `InvalidQuery`.
The relay repair still rejects partial frames and records upstream,
forwarding and nonexpired reply-write errors. Its exceptions cover client
departure, not a successful transport claim.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`; HEAD matched the candidate and the worktree was
clean. Used an isolated archive of that SHA, Rust 1.100.1, Node 22.19.0 and
26.13.0, `CARGO_INCREMENTAL=0`, default Cargo target directory and `-j 4`.
After probes and build, all 37,889 tracked regular files matched candidate
SHA-256 hashes. Only this review is committed.

- `pnpm install --frozen-lockfile`: exit 0.
- `pnpm run lint`: exit 0, three warnings and two informational diagnostics
  outside the range. `pnpm run typecheck` and `pnpm run build`: exit 0;
  no tracked build drift.
- From `rust/`, common daemon command:
  `cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib`.
  Filter `a_peer_publishing_during_the_read_costs_a_second_read_not_the_message`
  with `-- --ignored --test-threads=1`: **5/5 passed**, floor-first.
  Filter `boundary::live::reread::`: **6 passed**, same flags.
  Filter `rereads_are_few_spaced_and_leave_room_for_the_vote`: **1 passed**.
- `cargo test --locked -j 4 -p squeal-cli --test cli
  a_real_start_beside_a_publishing_peer_prints_one_message -- --test-threads=1`:
  **1 passed**. Filter `status_wait::relay::transport::`: **2 passed**.
- Reversed only the daemon product patch in the archive, keeping candidate
  tests. The six-test group gave **1 passed, 5 failed**. Failures:
  `a_peer_publishing_during_the_read_costs_a_second_read_not_the_message`,
  `a_side_line_that_lands_during_the_read_is_in_the_message`,
  `results_that_catch_up_with_the_publication_are_read_again`,
  `a_peer_publishing_during_every_read_leaves_one_message_for_the_first_batch`,
  and `another_turn_ends_the_start_even_when_the_evidence_moved`.
  The last two fail retry-count assertions, not a stale-message assertion.
  The main failure was `Unavailable after 332.8 ms`, leaving about 1.47 s.
  The real CLI test also failed: four calls, empty stdout, hook unavailable.
  Restored candidate; the main test passed again.
- Two throwaway probes, reverse Node pairing: an 850 ms hold plus a peer
  publication refused after four calls, in 1.01–1.12 s, retained the debt,
  and delivered once at the first batch. Policy movement produced the
  conservative text described above. The initial assertion demanding a
  refusal failed. A second probe verified the text and vote, then failed
  an immediate-batch assertion with `Unavailable` while config was settling.
  These are recorded failures, not green tests. Probes were removed.
- Exact-SHA CI read, never rerun: Rust **51239450167** passed both Linux
  jobs; macOS pending. Parity **51239449996** and packages **51239449929**
  passed all jobs. CI **51239450084** passed lint/typecheck, Node 26, all
  six Node 22 shards and its result job; results export was still running.
- `squeal status --wait 60000` on the changed boundary, projection and relay
  paths: exit 3, remote dormant, selection unknown after 60 s. No affected
  verdict is claimed; focused Cargo results above supply the evidence.

## Not checked

No full suite was started, locally or in CI. No benchmark or isolated real
repository install/rollback scenario was run by this review. Exact-candidate
benchmark evidence was not supplied; beta process 6d replaces that gate.
No live installation, daemon, guest, tag or release was changed; no push.
macOS timing failures are outside scope.

The two beta.15 x64 failures in run **51237604220** remain unlocalized. Its
log gives empty stdout/stderr without a refusal or duration. These startup
helpers do not enable hook debug, so that output cannot distinguish a moved
read from expiry or another refusal. This fix covers moved reads with room
left, including the reproduced 521 case; it cannot recover an exhausted
1.8 s budget. Source alone does not establish which happened in those jobs.
