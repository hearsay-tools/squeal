# Beta.27 candidate review

Candidate: `707d116b100cec664e168bd7815ef63e47aa9cdc`.
Base: `1a7ce227b1c1c9a9bf85b58f04375c61aab64aa7`.
Range: `1a7ce227b1..707d116b10`, fetched from
`origin/cand/0.2.0-beta.27`; five commits, row 032-552, the analysis-clock
repair, quiet-worktree cleanup and version stamp.

**PASS `707d116b100cec664e168bd7815ef63e47aa9cdc`. Zero blocking
findings.** The proof qualifications and hook-fixture weakness below are
notes. The exact Linux x64 CI failure's cause remains unproven; this verdict
does not certify passing full-suite CI or authorize publishing.

## Verification

All execution used a disposable boat.dev sandbox, disposable repositories
and stores. Cargo used at most `-j 4` and `--test-threads=4`; the hook cases
used one test thread. No full suite, benchmark or artificial host load ran.
`GIT_NO_REPLACE_OBJECTS=1` was set for commit inspection. The clean source
tree was checked against the candidate blobs, modes and symlinks, with tree
`6c575930257af8096f41caac80623c1bd15595b1`.

Clean-candidate commands and actual results:

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Pass |
| `pnpm run lint` | Pass; three existing warnings and two informational messages |
| `pnpm run typecheck` | Pass |
| `pnpm run build` | Pass; generated files unchanged |
| Node 22.19.0: `pnpm exec vitest run test/version-sensitive.test.ts test/harness/antigravity/plugin-version.test.ts test/harness/codex/packaging/runtime-version.test.ts` | 34 passed |
| `cargo test --locked -j 4 -p squeal-code-pass --test code_pass crap:: -- --skip crap::cost --test-threads=4` | 26 passed, including the 24-seed, 60-step cache-equivalence proof |
| `cargo test --locked -j 4 -p squeal-code-pass --test code_pass store:: -- --test-threads=4` | Four passed |
| `cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib registration::analysis:: -- --include-ignored --test-threads=4` | 21 passed, including the shared-walk integration, quiet-lane and clock-rollback cases |
| `cargo test --locked -j 4 -p squeal-daemon --features dev-harness --test store_and_engine registration::coverage:: -- --include-ignored --test-threads=4` | Six passed with Node 26.13.0; six passed with Node 22.19.0 |
| `cargo clippy --locked -j 4 -p squeal-code-pass -p squeal-daemon --features squeal-daemon/dev-harness --lib -- -D warnings` | Pass |
| `git diff --exit-code` after builds and after restoring probes | Pass |

The review worktree's `squeal status --wait 60000` for the changed memory
and lane paths exited 3: no validating daemon, partial revision 0. Direct,
explicit tests supply the evidence above. No real installation was started.

Earlier attempts had malformed Cargo argument separators and an incorrect
integration target. Six initial live fixtures also timed out because the
shared build cache retained beta.26's compiled wire version from another
source directory. A diagnostic exposed the beta.27-host/beta.26-daemon
refusal. Cleaning the version-bearing packages and rebuilding produced the
passing analysis/live results above. These setup failures are not candidate
findings or passes of the initially failed commands.

The paired CLI investigation exposed two further shared-target setup
problems: discovery of beta.26's JavaScript bundle relative to the binary,
and a stale base `squeal-code-pass` artifact after changing source trees.
The first caused the sandbox's initial owed-failure timeout: the host
explicitly refused the mismatched daemon version. The corrected comparator
selects each checkout's own bundle with `SQUEAL_RUNNER_HOST` and cleans all
four affected packages before switching versions. Compilation failures and
the mismatched-host ordinary-live runs supply no product evidence.

## Scenarios prosecuted

### Stored evidence, failed publication and other writers

`crap/snapshot.rs:76` samples durable coverage metadata and current files on
every pass. Every ready key's stored time is read in the same first
transaction as its record bytes. `Memory::follow` (`memory.rs:64`) retains a
manifest only when walk, key and stored time agree. Conditions and runner
identity independently invalidate affected file signatures. Missing records
are pending; a backward step time drops all facts. The memory contains
facts, not the last published verdict.

File blob, counter version and threshold are checked before signature reuse.
The durable summary, failing state, policy reseeding and exclusions still
participate in deciding what is unchanged or eligible for early recovery.
Neither a remembered signature nor a dropped pass claims that its output
committed. Stored state is read again for work that still needs judging.

Eight independent throwaway probes passed on both Node 26 and 22.19:

1. Learn facts, refuse SQL apply, and separately apply then roll back; a
   retry with those facts matches a fresh judgement's complete store rows.
2. Fail the second read by temporarily removing the counts table, restore
   it, and retry with the learned memory; rows match fresh memory.
3. Drop a computed plan, overwrite a record, and judge again; the newer
   stored time prevents stale reuse.
4. Commit a record on a second connection while the first read transaction
   is open. The first snapshot keeps its old time and bytes together; the
   next pass sees the replacement. Both reads close before computation.
5. Damage only one source part in a multi-file record; the damaged file is
   unknown and the independently intact file can still pass.
6. Use the supported `Store::prune`, missing-key pending, a later record,
   backward step time and memory reset. Twenty fixed-scope revisions keep
   fact-memory usage bounded.
7. Alternate the actual TypeScript coverage writer and Rust judgements on
   one store, including alternating pass/fail records at the same supplied
   millisecond, reopen/reset and upgrade again. Cold and warm Rust results
   agree and do not duplicate transitions. The exercised TypeScript writer
   sources are byte-identical to stable `v0.1.812`.
8. Cause a deferred foreign-key COMMIT failure after batch apply, roll back,
   then retry; learned memory still produces fresh-memory rows.

The mixed-writer probe exercises the stable writer, not a complete installed
stable-package rollback. This range changes private memory and no store
schema. Full built-package and used-store upgrade/rollback/upgrade remain
coordinator-owned release checks; they are not claimed here.

The actual daemon cases also cover a shared record arriving on a quiet
sibling without a new revision, a failed code transaction, supersession
between reads, and cleanup after held work. Restart loses the lane's memory;
its durable inputs remain the source of truth. This is not the abandoned
beta.26 coverage-rest implementation: a judgement is not skipped for a
time-based rest interval.

### Signature equality and early reuse

`signature.rs:124-132` uses a hash only to select a bucket: the ordered
loader-index sequences must also compare equal before sharing a crew.
Walk equality compares slot contents, not size or allocation identity alone.
The daemon's ledger never reuses a slot for a different path; staged walks
become available only after inventory acknowledgement and are looked up
with the exact key that produced them (`analysis/walks.rs`).

The stored signature continues to describe file/counter/threshold and the
sorted key/time lines; the loader-set evidence also accounts for test
identity. Conditions, missing records, skips, runner changes and durable
failing state are handled beside that signature. The focused cache proof
and mutations below test the distinction between equal input evidence and
merely keeping the same key. No wrong-current pass or failure was found.

### Broken bytes in one stored part

`store/parts.rs:94-103` requires the part's expected path prefix and exactly
one decodable source. A missing, foreign-path or broken part supplies no
source for that file. Duplicate manifest paths fall back to whole-record
handling rather than being silently coalesced.

This intentionally changes the old all-or-nothing decoding outcome: an
intact sibling may now receive a verdict when it was previously unread.
That verdict uses its own complete source evidence. Corruption does not
become evidence of zero coverage, and the broken file stays unread. The
independent damaged-sibling probe demonstrated a valid pass beside an
unknown file. The unchanged conservative early-judgement rules do not turn
incomplete coverage into a new failure. A recovered intact file may also
receive a legitimate failure when its own evidence is complete. This is a
per-file recovery, not a wrong pass or wrong failure.

### Read transactions and memory lifetime

Signature construction does hold the first WAL read snapshot while it
samples metadata and constructs signatures. It does not keep a transaction
or connection in `Memory`, `Cursor`, `Plan` or the retained walks. The
concurrent-connection probe committed a WAL writer while that snapshot was
open, then completed a truncate checkpoint after both read transactions
closed and before computation. There is no hook, mapper or other external
wait under the snapshot. A checkpoint may wait for that finite read; the
test is evidence of transaction boundaries, not a timing benchmark.

Facts are replaced for the current test/file set, not accumulated by
revision. `Code::rest` clears them when the lane becomes quiet and after
each pass while quiet. Disabled analysis clears them too; lane retirement
drops the worker. Quiet lanes still accept and execute new work. The memory
counter excludes shared engine walks/names; the bounded fixed-scope probe
does not claim that entirely new paths cost no memory. The shared ledger's
path ownership lasts until that registration ends.

The clock repair makes an expired relative wait due even if wall time went
back during the wait. Its focused rollback test passes, and new inputs and
stops still take priority. It adds no repeated immediate wake after a
settled pass. The pre-existing small window before the first deadline
calculation is outside this repair; no new ordinary-use fault was found.

### Random-sequence proof and mutations

The proof really runs two worktrees in each of two stores, one retaining
memory and one starting fresh, and compares reports and all stored rows.
The 24 seeds each execute 60 steps. Operations include edits, batches,
record overwrites/deletion, raw part pruning, policy/runner/condition and
listing changes, dropped read/compute stages and memory resets.

Its generator does not itself execute a real daemon restart, stable writer,
SQL failure, COMMIT failure, supported prune API or interleaved snapshots.
The independent probes and live cases above supply those boundaries. A
memory reset models restart of the fact cache, not all daemon lifecycle
behaviour. Its `seen` check counts report words rather than proving each
operation ran. The fresh oracle uses the new decoder too: it proves cache
equivalence, not old-decoder parity on damaged bytes.

Two temporary product mutations made that proof red:

- Remove `known.at == next.at`: seed 1, step 12, unequal step reports.
- Ignore condition/runner equality: seed 10, step 15, unequal store rows.

Both failures were semantic differences, not missing generator labels.
After restoration, the eight original `crap::memory::` tests passed on
Node 26 and on Node 22.19; no mutation or probe is included in this commit.

## Added CI hook-budget investigation

### N1: the stopped-daemon fixture does not establish a watchdog-only call

**Proven fixture weakness; pre-existing, non-blocking. Plausible explanation
of CI, not a proven diagnosis of that particular run.**

I read Linux x64 job `158939437952` of Rust run `51435597396`: its only
failing test was
`daemon::budget::blocked_and_healthy_two_second_hooks_exit_inside_the_host_limit`.
Claude PreToolUse exited 0, silently, in 320.961609 ms; `budget.rs:176`
requires at least 1500 ms. The first sandbox run also returned early
(Codex, 416.478803 ms). Neither call had enough tracing to attribute its
miss. A later diagnostic pass is not used to erase that failure.

The suggested SIGSTOP/main-writer race was tested directly. A temporary
seam after the daemon writer's `BEGIN` holds a real main-store transaction,
armed only by a marker in the disposable fixture. A separate connection
confirmed that `BEGIN IMMEDIATE` was busy. I stopped the daemon and checked
every `/proc/<pid>/task/*/status` was stopped before calling the hooks.
All three hooks waited for their watchdog on both versions:

| Controlled scenario | Beta.26 | Beta.27 |
| --- | --- | --- |
| Main write held, all daemon threads stopped | 1806–1807 ms, silent | 1804–1805 ms, silent |
| Main write released after 350 ms, daemon running | Claude 32 ms, Codex 30 ms, Antigravity 373 ms | Claude 19 ms, Codex 23 ms, Antigravity 373 ms |
| Session-route directory locked for 350 ms, daemon stopped | Claude 354 ms, silent | Claude 354 ms, silent |
| Same session after releasing that route lock, daemon still stopped | 1804 ms, silent | 1804 ms, silent |

In the live-writer case, both versions silently returned from Claude,
reported `hook unavailable` for Codex under debug, and registered the
Antigravity session after release. Thus a live write can lead to the
existing early-refusal behaviour on both versions. It does not by itself
explain a hook reaching SQL before a fully stopped daemon: normal
PreToolUse connects through `Session::connect_at` (`hook/provider.rs:103`)
and waits for the daemon greeting before main-store admission.

The separate route-lock probe establishes a concrete early exit without
any daemon write or SIGSTOP race. `session_roots/files.rs:102-110` bounds
the directory lock at 250 ms. Three fresh hook sessions and Codex SessionEnd
share it; updates hold it through file/directory sync. The probe held that
same lock for 350 ms. The hook's initial route lookup timed out; even after
its subsequent route write succeeded, `LiveRoots::lookup` returned the
remembered `WouldBlock`. Debug tracing identified that exact error. Exit
was 0 with empty stdout; ordinary mode suppresses the diagnostic. Releasing
the lock made the next hook reach its full watchdog.

These hook, routing, writer and fixture sources are unchanged across the
review range. The fixture disables coverage, so it does not exercise the
new coverage facts. The final comparator selected the matching JS bundle
for each binary. On **each version**, the original blocked/healthy test,
both independent controlled probes, and
`a_blocked_pre_tool_use_leaves_the_owed_failure_for_the_next_hook` passed.
The last case waits for an automatic failure, blocks a hook, then verifies
that the next hook tells the failure once and the following hook does not
repeat it. Commands used the `squeal-cli` `cli` test target with exact
`daemon::budget::...` filters, `-j 4`, `--test-threads=1 --nocapture`.
Product seams, tracing and fixture changes were restored afterwards.

Conclusion: the proposed frozen-writer mechanism is insufficient once the
daemon is actually stopped; the fixture's unconditional lower-bound
assertion has a demonstrated pre-existing counterexample. There is no
evidence here of beta.27 adding an ordinary-use early-exit path or losing
an owed alert. A single paired scenario cannot measure whether early exits
become more frequent. The exact CI event could only be attributed by tracing
that event; it is not established to have been a route-lock timeout or
solely a test race.

For a later test repair, prime session routing before the stopped-endpoint
measurement, confirm all daemon threads are stopped, and distinguish an
explicit refusal from watchdog expiry. Keep the upper host limit and the
separate owed-output checks. No repair is included in this report commit.

## Remaining release evidence

Exact-SHA CI is settled: `CI` run `51435597281`, `Rust parity`
`51435597029`, `Rust release bundles` `51435597020` and `Private material`
`51435597017` passed. Rust `51435597396` failed: Linux arm64 passed; Linux
x64 has the one hook lower-bound failure investigated above. macOS has
three `status_wait` failures:

- `boundary::a_slow_plain_status_still_settles_a_result_in_the_last_second`;
- `movement::an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass`;
- `pace::a_result_in_the_last_second_settles_the_wait`.

I read their diagnostics: expired refreshes/no moved pair, and a result
observed stored after the deadline, respectively. Their test sources are
unchanged in this range. Their causes and reproduction on the base were not
independently established in this Linux review; no macOS pass is claimed.
The coordinator must account for CI under process.md 6d before publishing;
this review does not relabel a failed run as green.

No product fix is required by this verdict. Keep the cache-evidence guards,
per-file unread handling, snapshot boundaries and quiet cleanup together in
later work. Retain the independent transaction/mixed-writer cases when
extending the generator; its present equivalence proof has the limits
described above. Full built-package and used-store checks remain owned by
the coordinator.

**No benchmark; owner: the coordinator.**
