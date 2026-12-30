# 032-1176: receipt and attribution follow-up

Base: `62c7f29d49`, rejected by independent review. This branch is for a later
beta. Row 1176 was reverted from beta.257. No release or performance claim.

## Cause and repair

An allowed Before queued `Change::MayWrite` in `Slot::Edits`. The next recovery
report guarded that same slot. A writer held for 500 ms let the host accept the
recovery before the optional note landed. The note then won ahead of the vote,
the vote conflicted, and the next hook repeated the recovery. The reviewer's
first test from `a9c2147c7a` is preserved in `service/boundary/late.rs`, with an
additional assertion that acceptance succeeds.

Possible-writer intent now stays in the enrolled consumer's memory. It queues
no store write and never owns a result or receipt guard. Its batch closes the
open window even when nothing changed. Only observed revisions can remain as a
bounded window, for later progress messages. Durable progress updates travel
with normal settlement. Cursor, `said`, generation, result view and turn guards
remain mandatory. Losing the optional memory at daemon exit can lose progress
text, never acknowledge or repeat a test transition.

OpenCode's chat session has shell calls but no matching edited batch before its
prompt. Pi's denied write and subsequent no-op edit leave no open intent after
the empty batch. Their later fixture writes do not support “your edits”. Both
existing text expectations stay unchanged. When result entries already name
all affected completed files, the header also omits a redundant completed-file
attribution sentence; cursor and late-closure decisions still use the evidence.

## Optional-write audit

| Write or effect | Can it change a guarded slot between offer and vote? | Treatment |
| --- | --- | --- |
| `drive/reader.rs::note_writer`, formerly `receipts/notes.rs::note` | Yes, the proven `Edits` race | Removed durable submission. Intent is bounded memory only. `Change::MayWrite` has no runtime caller; existing fixtures still use it to seed evidence. |
| `context/edits.rs` progress proof, deferred through `context/delivery.rs` | Yes, `EditProgress` can also occur in a later offered bundle | An obsolete cache patch is skipped independently. It cannot reject mandatory receipt patches or overwrite a newer cache. Explicit CAS regression. |
| `context/quiet.rs::rest_progress`, deferred by `hook_read/quiet.rs` | Same optional `EditProgress` slot | Same independent cache CAS rule. Existing deadline/closure checks still decide whether the cached proof is usable. |
| `receipts::leave_contact` / `settlement::leave_silent` | Contact updates last-seen time; ordinary guards in this bundle do not change slots | Remains deferred and coalesced. `Bundle::contact_alone` excludes result marks, delivery, turn changes, children, cleanup and side acknowledgements. Contact cannot change `Edits`, `Late`, cursor, `said` or the result view. |
| Silent first-pass marks (`Bundle::marks`) | These change the result view, so they are delivery evidence, not optional contact | Excluded from the deferred contact path. Existing reservation, view and result guards remain. |
| Code/lint acknowledgement (`Authority::side`) | Changes the independent side store's delivered state | Mandatory acknowledgement after acceptance, not optional progress. Side identity and generation guards remain. |
| Reader promotion, turn/leave/denial and registration writes | Mandatory lifecycle/policy state | No new deferred write added. Existing fences and generation comparisons remain. |

## Verification

First dispatch: [52729652193](https://github.com/hearsay-tools/squeal/actions/runs/52729652193),
head `5324ac939b`, product `aa00b7cf47`, tests-only rejected-product input
`e409828265`.

| Target | Node 22.19 primary | Node 26 primary |
| --- | --- | --- |
| Whole `hook_process -- --ignored --test-threads=1` | 116 passed, 0 failed, 5 filtered | 116 passed, 0 failed, 5 filtered |
| OpenCode root message / Pi linked writer batch | Both passed, original text expectations | Both passed, original text expectations |
| Library quiet tests and new behavior regressions | 28 passed | 28 passed |
| `hooks_and_settlement`, ordinary target | 305 passed, 16 ignored | 305 passed, 16 ignored |
| `store_and_engine`, ordinary target | 123 passed, 305 ignored | 123 passed, 305 ignored |
| `test/harness/work-per-call.test.ts` | 1 passed | 1 passed |
| Rejected-product recovery-race assertion | 1 failed, `duplicate recovery`; vote `Conflict` | 1 failed, `duplicate recovery`; vote `Conflict` |

The first workflow failed. The red-test wrapper exited 127 because `rg` was
absent on the runner. It did not reach the no-op and cache reds. They are not
counted as red proofs. The targeted library filter also missed existing
service-row tests because it omitted `faults::hooks_test` from the module path.

The ordinary clone shards exposed nine regressions on each Node pairing: five
saved-recovery/own-proof cases, two disk-comparison cases, the post-edit recovery
case and the unchanged-hook case. The new unconditional possible-writer doubt
bypassed the store's quiet/recorded-recovery decision. In the unchanged-hook
case it made two Git passes where the assertion requires zero. The repair in
`1fdc725c56` instead computes the same bounded writer window inside the existing
quiet projection. A possible writer with no observed revision change supplies
no evidence of an edit and does not itself force an engine or disk read.
No fixture assertion was loosened to handle these failures.

Second and final authorized dispatch:
[52733677277](https://github.com/hearsay-tools/squeal/actions/runs/52733677277),
head `e47084cd80`, product `1fdc725c56`. Raw results:

| Target | Node 22.19 primary | Node 26 primary |
| --- | --- | --- |
| Whole `hook_process -- --ignored --test-threads=1` | 116 passed, 0 failed, 5 filtered | 116 passed, 0 failed, 5 filtered |
| OpenCode root message / Pi linked writer batch | Both passed, unchanged expectations | Both passed, unchanged expectations |
| Existing reader/late/quiet tests plus new regressions | 47 passed | 47 passed |
| `hooks_and_settlement`, ordinary target | 305 passed, 16 ignored | 305 passed, 16 ignored |
| `store_and_engine`, ordinary target | 123 passed, 305 ignored | 123 passed, 305 ignored |
| Boundary clone shard | 140 passed | 140 passed |
| Rest clone shard, library selection | 306 passed | 306 passed |
| `test/harness/work-per-call.test.ts` | 1 passed | 1 passed |
| Fmt / development daemon and process Clippy | Passed | Shared CLI job passed |

The three unchanged tests against rejected-product input `e409828265` each
ran exactly one test and failed at the intended assertion, on both pairings:

| Regression | Rejected product | Repaired product |
| --- | --- | --- |
| `review1176_late_note_and_an_accepted_recovery` | `duplicate recovery`; accepted vote returned `Conflict` | Passed, including positive-vote success and no second recovery |
| `review1176_no_op_and_reader_batches_do_not_claim_the_next_edit` | `no-op claimed later edit` at revision 2 | Passed for readers, no-op editors, shells and unknown tools; failure and recovery remain once |
| `review1176_optional_cache_race_preserves_a_delivery_and_the_newer_cache` | `optional cache rejected delivery` | Passed; delivery succeeds, newer cache survives, changed `Edits` still fences an obsolete receipt |

`review1176_denied_writer_does_not_claim_a_fixture_recovery` also passed on both
pairings. It requires the denial's failure, no own-edit wording, the later
fixture recovery, and no repeated recovery. The existing main/child, A/B
session attribution case passed on both pairings too.

The overall second workflow is **failed**, not passed. Its sole failed job is
`Clone daemon (floor-first, registration)`: 132 passed, 1 failed in its
store/engine selection. The failure is
`registration::commit::ordering::stalled_initial_and_obsolete_update_keep_observation_order`,
at `tests/registration/commit/ordering.rs:50`, `fixture barrier timed out`.
The same test passed on the development-primary pairing. This fixture starts
an engine, gates Git `ls-tree`, and waits for observation ordering. It creates
no hook consumer and does not exercise writer intent, delivery receipts or
progress caches. Its cause is not established by this run; it is retained as
an unresolved validation failure. No third dispatch or retry was made.

Commands executed on each pairing:

```sh
cargo test --locked -j 2 -p squeal-daemon --features dev-harness \
  --test hook_process -- --ignored --test-threads=1
cargo test --locked -j 2 -p squeal-daemon --features dev-harness --lib -- \
  review1176_ service::faults::hooks_test::driver::fast::live::readers:: \
  service::faults::hooks_test::driver::boundary::live::late:: hook_read::quiet:: \
  --include-ignored --test-threads=1
cargo test --locked -j 2 -p squeal-daemon --features dev-harness \
  --test hooks_and_settlement --test store_and_engine -- --test-threads=1
pnpm exec vitest run test/harness/work-per-call.test.ts
```

The three red commands used `--lib` (recovery/no-op) and
`--test hooks_and_settlement` (cache), with their test-name filters and
`--include-ignored --test-threads=1`, on `e409828265` in an isolated checkout.
The wrapper required exit 101, exactly one failing test and the named assertion
text, so a compile or fixture setup error would not count.

No local build, test or daemon restart. Local verification was formatting,
`git diff --check` and `pnpm run check:private`. The private check reported its
empty optional denylist warning. No performance conclusion or macOS execution
claim. Product files are unchanged after the second dispatch; the temporary
workflow is restored before handoff. Independent review remains required.

## Internal type changes

`hook_read::Request` and `delivery::Request` gain a bounded optional writer hint,
`Option<(i64, Option<i64>)>`. No hook packet, protocol or machine output shape
changes. `Change::OwnEdits` stores the observed bound with normal progress
settlement. The enrollment holds only an open revision and one bounded observed
window, reset with its generation. No new store write is queued by intent.
