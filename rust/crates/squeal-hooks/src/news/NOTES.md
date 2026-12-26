# Test news (032-88)

Private, pure projection for the assembly. Requires the `squeal-text` and
`squeal-keys` dependencies of 032-86 (`42cf1eee`). No SQL, wire extensions,
clock or file reads. No changes to the store, key inputs or VT rules.

## Calls

```rust
use squeal_hooks::news::{self, Kind};
let p = news::plan(&snapshot, None); // ordinary boundary
let peek = news::plan(&snapshot, Some(&|e| e.kind == Kind::PassToFail));
let installed = p.dependencies_installed(has_installed_lockfile);
// Build context with the header and side owners, using installed and p.entries.
let message = news::render(&p, &command, news::MESSAGE_CAP, &context);
let effects = p.patch;
```

- **87 / assembly:** no consumer means no plan. Registration and owed
  registration are separate paths. Pass a `Snapshot` of this consumer's
  ordered `View`s, `mark`, the same read's trusted `high_mark` (None without
  triggers), complete ordered `State`s including birth sequences, latest
  revision, epoch ms `at`, registration `changes` and explicit `TempRoots`.
  One unambiguous row per check. Do not feed a truncated status, a list of
  changed checks, or an incomplete inventory: absence means retirement.
  `CheckId` is the UTF-16 `squeal_text::check::CheckId`. Reject SQLite
  spelling collisions before projection. Histories are per check, oldest
  first. Load for failures never told or told unknown. For a failing check
  told as anything else load only what is newer than its `told_at`: a pass
  there, also one before a skip, makes the same failure new, told or not
  (032-576, not in TS). So does a failure from nothing there: its check was
  gone and no hook could prove that (032-962, not in TS). A write's `told_at`
  is never older than the failure it tells. Supply the active baseline set's fingerprint, not a guess from
  an id. New fingerprints belong to the D14 producer (`Node24_21`).
  `same_fingerprint` renormalizes only to compare. Writes and retirements
  retain the original JS units.
- **Validity:** `fresh` requires the engine's nonquiet reconciliation and
  peer check. Correlate actual outcomes and producer with the same checked
  read, recheck after projection, and discard a torn attempt. `State.validity`
  carries the snapshot classification, including real queue/run pending.
  `Entry.validity` is the one to report: a current claim also needs the
  verified live `current_key` and the outcome's matching `result_key` (or
  separate `setup_current` proof for unkeyed setup). A withdrawn key, an
  equal revision, `Ready` or a compact count is not proof. Only call with
  definitive retirement evidence. A missed read is not an empty set.
- **Attribution:** `Changes` is `changedAfter` for this registration, gaps
  excluded, starts uncertain, `sees_every_change` only for the same scanned
  daemon. `Evidence` supplies origin and resolved labels, registration-key
  `BeforeEdits` (None for no registration, `Missing` for no result),
  closure and owner key (`None` own, `Some(None)` foreign unkeyed), first
  thrown position and extracted caller from this check's failure-key row,
  newest 50 check results in order including other worktrees, flip and
  passed retry at its file, and current stored run. The reader owns those
  joins and stack extraction; H checks position, key, run, producer and
  applicability. Pass the local project runner name and lockfile evidence
  (None if nothing hashed) for the header. No frame or retry by inference.
- **90 / 94:** pass a kind predicate for peek or the waiter's already
  scoped predicate for idle. Restricted plans never advance a mark, remove
  unrelated checks or write silent passes. A `BeforeEdits::Passed` line
  can read PASS -> FAIL but does not turn a first observation into a peek.
- **89 / 93:** `Context.header` is the ordered header, hold and edit lines,
  `side_words` the code then lint title fragments, `tail` the admitted code,
  lint and standing paragraphs. With no test entries set `other_title` to
  the complete non-test title only if other news speaks. Otherwise `render`
  returns None. Supply the installation's exact command. The message budget
  is in UTF-16 units, normally 10,000 less any wrapper reservation. Like TS,
  overflow counts omitted checks and leaves the tail intact. For a spoken
  bundle use `render_complete` instead: refuse `None`, including a clipped
  overflow disclosure even at exactly the budget (032-124). Bound input
  sizes and enforce the separate exchange cap; this isn't a memory bound.
- **95:** `Plan.entries` and `still_failing` borrow inputs. Move the owned
  `Patch` together with the prior view/mark, generation and pins into the
  prepared report. On acceptance remove `removals`, advance the mark only
  for `Some`, and apply `writes` atomically to that consumer. Never recompute
  at vote time. A silent standalone patch may settle immediately, not one
  nested under held output. Rejection, loss before vote or expiry does not
  consume a peek. No timestamp, turn, slot, receipt or transport mutation here.

## Proof and limits

`pnpm exec tsx test/contracts/hooks-news/generate.ts` regenerates 22 JSONL
vectors. The Vitest drift test runs the production TS `viewThroughMark`,
`planDelta`, `restrictPlan`, `movedPaths`, `headerLines` and `formatDelta`
against synthetic facts. Each line contains those inputs, ordered entry
projections, writes, removals and the complete unmasked JS text or null.
`tests/news_vectors.rs` checks them, including split and lone surrogates.
Header lines and joined evidence are inputs, not proofs of their readers.
`tests/news.rs` checks implicit marks, missing proof, two independent views,
held effects and lost output in memory. Durable CAS, SQL reads, socket races,
host acceptance, Stop admission and launcher behavior need integrated tests.
No D15 wording exception or launcher benchmark claimed.
