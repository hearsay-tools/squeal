# S5 stable titles: messages

Stable `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`); published beta `squeal--v0.2.0-beta.255` (`cd67d09146002c60db4092edb2645aa9b73f8d60`). Linux-x64 archive SHA256 `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`.

| Class | Titles |
| --- | ---: |
| rust-test | 50 |
| rust-code | 1148 |
| decided | 0 |
| inner | 167 |
| missing | 92 |
| Total | 1457 |

The adjacent JSONL is the complete source audit. One row means one genuine source title template, including dynamic titles and whole `it.each` matrices, not one expanded runtime case. The AST found 1,475 candidates; 18 local check-constructor calls were excluded and preserved in `probes/stable-02-messages/inventory-exclusions.json`. No genuine title is unread. A `rust-test` row means its matching assertion body was read, not that it ran. Other classification evidence is **read in source code**, with inference and experiment limits below. No approved difference was needed for a whole template.

Three read-only helpers covered disjoint delivery (728), status (560), and verdict/retry (90) templates; the author covered the remaining 79. The author reread every sixth helper row against source: 122/728, 94/560, 15/90 (at least 16.6%), plus every missing/different row. Partial matrix matches were downgraded to `rust-code`. References use LF line numbers in the pinned source, including files containing U+2028.

## Every missing

There are 92 missing templates in nine families. Missing includes outcomes not found, not only demonstrated faults. The paired probes establish the family cores described below. They do **not** prove every parameterized variant. Quiet/promotion/yield, held-listing, lapsed, unclaimed-request, and race/refusal variants remain unproven. This is a limitation of the experiment coverage, not parity or a new fault claim.

| Family | Evidence, observed outcome and limit |
| --- | --- |
| M1: 58 edit/late templates | **Verified by experiment, class 1, row 032-1176.** A real node:test edit takes 95 s. After successful SessionStart and UserPromptSubmit, the first PostToolBatch at 68 s prints stable’s `results for your edits are late` and queued/owed 1 file. Beta exits 0 with empty stdout/stderr. Both statuses: revision 1, current 0, pending 2 checks, one running file. Initial probe also found silence at 2 s and 68 s. Native renderer exists in `squeal-hooks/src/header/late.rs`; `squeal-daemon/src/context/edits.rs:72–77` returns empty notes without `rekeyed.<worktree>`, and `context/quiet.rs:98` treats absent attribution as quiet. No production attribution writer was found; `consumers/evidence.rs:186` only prunes rows. `tests/context/news.rs:109` seeds them. The exact causal fix and other session/edit modes remain to be tested. |
| M2: 1 timing template | **Read in source code; unproven normal-use fault.** `context/timing.rs:11` reads `edit-timings:`; no native writer found. Naturally running auxiliary fixture published none on either version, so that run cannot prove a stable/beta timing difference. Renderer arithmetic exists in `squeal-hooks/src/header/timing.rs`. |
| M3: 1 hung template | **Read in source code; unproven.** `context/edits.rs:135` hardcodes `overrunning: false`. Stable did not emit hung wording in the 68 s probe either. No independently demonstrated hung-warning regression. |
| M4: 12 code-retention templates | **Verified by experiment, class 2 for ordinary retention.** Two identical `code --base HEAD --group tests --test x.test.cjs --json` calls: stable first run 101 ms, then `durationMs: null`, `from: {"x.test.cjs":"store"}`; beta 169 ms then 169 ms, no `from`. Stable says one completed file was kept; beta gives no retention notice. Both return pass/0. Next daemon checkpoint: stable already-current 1/run-now 0; beta 0/1. `squeal-cli/src/code_gate/runner.rs:175` and `collect.rs:169` run/collect but do not retain completed code results. Merge/runtime/createdByRun/revision refusal variants were not independently exercised. No unsafe write or false pass is shown. |
| M5: 4 container-summary templates | **Verified by experiment, class 2 for summary publication.** Reloading pytest project target a, then b, then no target: stable JSON `containers` is `container a (unconsented, build-content)`, then b, then absent; beta field absent throughout. Both real-daemon smokes pass and stop exits 0. No container consent or Docker execution. Beta reports a runner/environment hold elsewhere, so this is not evidence that unavailable execution is presented as passing. `squeal-sections/src/remote.rs:38` reads `container-summary:`; no native publisher/reconciler found. Multi-project sort/dedup variants remain source-only. |
| M6: 6 feed-late templates | **Verified telemetry difference, public late-warning fault unproven.** Short read-only processes after smoke and 20 s later find stable `feed-delivered:<id>` value 1798605964278 both times; beta has no rows. Stable is idle, so no advance is expected. No held-feed workload or positive late warning was reproduced. Native `squeal-presence/src/stored.rs:83` reads the row; no writer found. `squeal-text/src/work/feed_late.rs:114` and `squeal-states/src/header.rs:45` render it when planted. Error-once/busy-store variants remain untested. |
| M7: 5 quiet/promotion/yield templates | **Read in source code; unproven normal-use difference.** `squeal-states/src/published.rs:136,204`, `yield_row.rs:169`, `squeal-text/src/work/tier_text.rs:115` read `quiet:`, `promotions:`, `yields:`; no native writer/status overlay found. Scheduler `queue.rs` does keep quiet deadlines internally; that is not publication. No paired natural fixture established. |
| M8: 1 listing template | **Read in source code; unproven.** Stable fixed non-whole selections may ignore unrelated pending listing when closures cannot change; native `squeal-cli/src/status_wait/decision.rs:41` checks global runnerPartPending/listed/install. Need a paired naturally held unrelated discovery. |
| M9: 4 verdict templates | **Read in source code; unproven.** `status_wait/decision.rs:74` has no synthetic lapsed/lapseCovered reason; native live confirmation uses no-daemon/unsynced. `ask.rs:53` holds committed unclaimed requests, but `selection.rs:291`/`details.rs:26` may retain stale/unknown before claim rather than overlay pending. The real running-file 100 ms wait returns none/exit 3 on both (stable unsynced, beta pending), which does not exercise either candidate. No wrong verdict proved. |

Source paths in the family table are under `rust/crates/` in beta. The exact stable title, path, line, native evidence and variant limit for every missing follow.

| Family | Stable title location | Title template |
| --- | --- | --- |
| M1 | `test/delivery/edits-confirmation.test.ts:143` | counts the file as run once the edit's result lands, while its confirmation is queued |
| M1 | `test/delivery/edits-confirmation.test.ts:165` | owes nothing for a forced run at the same key after the edit's result |
| M1 | `test/delivery/edits-confirmation.test.ts:202` | is left out with nothing pending, and spent: the next edit does not say it |
| M1 | `test/delivery/edits-confirmation.test.ts:219` | is kept while the edit's other file is pending |
| M1 | `test/delivery/edits-registered-again.test.ts:93` | while still registered: the failure after it carries the count |
| M1 | `test/delivery/edits-registered-again.test.ts:102` | through park and resume: the failure after it carries the count |
| M1 | `test/delivery/edits-registered-again.test.ts:112` | through a waiterless expiry and resume, with the file still owed |
| M1 | `test/delivery/edits-registered-again.test.ts:120` | keeps the files resolved while it was parked in the count |
| M1 | `test/delivery/edits.test.ts:112` | says once that Squeal saw it and how many test files it queued |
| M1 | `test/delivery/edits.test.ts:139` | counts only the files whose key the edits moved, not a backlog file queued before |
| M1 | `test/delivery/edits.test.ts:150` | counts a test file the consumer added, not one first listed |
| M1 | `test/delivery/edits.test.ts:159` | counts a file first listed after registration once a source edit re-keys it (review wave 13u, B1) |
| M1 | `test/delivery/edits.test.ts:169` | waits for an edit that queues a test file |
| M1 | `test/delivery/edits.test.ts:177` | waits for the runner part of the edit's revision |
| M1 | `test/delivery/edits.test.ts:187` | never delivers on its own at a Stop, and rides on a Stop's other news |
| M1 | `test/delivery/edits.test.ts:196` | is said when the turn starts, as at a tool boundary |
| M1 | `test/delivery/edits.test.ts:211` | counts a file the edits affect as not run while it is pending |
| M1 | `test/delivery/edits.test.ts:221` | says once every one has run, on the next delivery with news, and then counts from there |
| M1 | `test/delivery/edits.test.ts:233` | is held by a file the edits re-keyed and moved back before its result (review wave 13u, B1) |
| M1 | `test/delivery/edits.test.ts:257` | is not held by a backlog file whose key the edits did not move |
| M1 | `test/delivery/edits.test.ts:265` | counts later edits from the revision it said all had run |
| M1 | `test/delivery/edits.test.ts:278` | says only that a pass stays silent when the first edit's files already ran |
| M1 | `test/delivery/edits.test.ts:349` | says it again once the parked registration is past its lifetime (B2) |
| M1 | `test/delivery/edits.test.ts:359` | gives a new session its own line (B2) |
| M1 | `test/delivery/edits.test.ts:416` | a Stop's full header leaves the count for the next news, which says it once |
| M1 | `test/delivery/edits.test.ts:443` | says a file of an earlier edit has not run, with no first-edit line |
| M1 | `test/delivery/edits.test.ts:455` | says all have run once the file finished, and resets the count once |
| M1 | `test/delivery/late-cells.test.ts:50` | a Stop that waits at the latest revision says no late either; the next boundary does |
| M1 | `test/delivery/late-cells.test.ts:60` | says no late while a hold is on, and says caught up during one |
| M1 | `test/delivery/late-cells.test.ts:109` | at caught up: the next news counts no file of the edits before it |
| M3 | `test/delivery/late-hung.test.ts:35` | says it once, in the late line, while the file's tier overruns |
| M1 | `test/delivery/late-paths.test.ts:217` | a recovery at Stop after the owed file ran: the next boundary says caught up |
| M1 | `test/delivery/late-paths.test.ts:246` | caught up is said with the daemon down: the results it names are stored |
| M1 | `test/delivery/late-paths.test.ts:315` | keeps the late state with no new failure: caught up is said |
| M1 | `test/delivery/late.test.ts:44` | sends nothing while results come in normal time, then one late message past the bound |
| M1 | `test/delivery/late.test.ts:61` | counts the owed files of several, and names none past three |
| M1 | `test/delivery/late.test.ts:92` | is never said at Stop, and waits for the next tool boundary |
| M2 | `test/delivery/late.test.ts:107` | reads the start delay the scheduler recorded for this worktree's edit revisions |
| M1 | `test/delivery/late.test.ts:173` | follows a late message once every owed file ran, naming the revision |
| M1 | `test/delivery/late.test.ts:194` | counts the files that gave no result |
| M1 | `test/delivery/late.test.ts:230` | allows one late message per late state: a later late state is said again |
| M1 | `test/delivery/own-count-held.test.ts:100` | counts only the edit group's file, says no late for the held one, and moves on |
| M1 | `test/delivery/own-count-held.test.ts:130` | holds a commit or manual file not queued, as one queued |
| M1 | `test/delivery/own-count-held.test.ts:136` | keeps a held file that already ran |
| M1 | `test/delivery/own-count-held.test.ts:157` | a commit ask at its key un-holds the commit file only |
| M1 | `test/delivery/own-count-held.test.ts:164` | a narrow ask at its key un-holds both |
| M1 | `test/delivery/own-count-held.test.ts:168` | a whole-group request un-holds its group's files |
| M1 | `test/delivery/own-count-held.test.ts:172` | an open run --all checkpoint un-holds both |
| M1 | `test/delivery/own-count-held.test.ts:187` | a running file is not held |
| M1 | `test/delivery/own-count-held.test.ts:195` | counts the held groups' files |
| M1 | `test/delivery/own-count-held.test.ts:201` | and so does a repository without a checks key |
| M1 | `test/delivery/own-count-held.test.ts:219` | do not bleed their re-keys into a later edit's count |
| M1 | `test/delivery/own-count-span.test.ts:32` | names no span when every counted file was re-keyed at the latest revision |
| M1 | `test/delivery/own-count-span.test.ts:37` | names no span when a later edit re-keys the same files again |
| M1 | `test/delivery/own-count-span.test.ts:43` | names the count's start when a counted file was re-keyed before the latest revision |
| M1 | `test/delivery/own-count-span.test.ts:49` | names a start after the session began as that revision |
| M1 | `test/delivery/own-count-span.test.ts:58` | names no span when edits before the count's start re-keyed the earlier file |
| M1 | `test/delivery/trace-boundary-edits.test.ts:69` | after the session's own edit (first-edit line) |
| M1 | `test/delivery/trace-boundary-edits.test.ts:126` | after the session's own edit when late |
| M1 | `test/delivery/trace-boundary-edits.test.ts:197` | after late when caught up |
| M4 | `test/run-evidence/keeper.test.ts:110` | %s |
| M4 | `test/run-evidence/keeper.test.ts:129` | does not write a file a merge holds once flush's opening check passed |
| M4 | `test/run-evidence/keeper.test.ts:144` | does not write the results of a file a merge holds after its coverage write |
| M4 | `test/run-evidence/keeper.test.ts:192` | %s |
| M4 | `test/run-evidence/keeper.test.ts:224` | %s |
| M4 | `test/run-evidence/keeper.test.ts:273` | writes the file whose run created its missing createdByRun runtime file |
| M4 | `test/run-evidence/keeper.test.ts:284` | does not write the file whose createdByRun runtime file %s at the run's end |
| M4 | `test/run-evidence/keeper.test.ts:302` | does not write a file whose createdByRun the policy turned %s during the run |
| M4 | `test/run-evidence/keeper.test.ts:325` | %s |
| M4 | `test/run-evidence/keeper.test.ts:378` | tells one line per kind of evidence, naming the test files and the paths behind it |
| M4 | `test/run-evidence/keeper.test.ts:395` | names the first three test files and paths in path order, then how many more |
| M4 | `test/run-evidence/table.test.ts:347` | %s |
| M7 | `test/status/catch-up-quiet-wait.test.ts:38` | lists the files it keeps queued as one group, with its end and `squeal run --all` |
| M7 | `test/status/catch-up-quiet-wait.test.ts:52` | with both waits, names the one that ends later |
| M5 | `test/status/container-status.test.ts:36` | names each target once, sorted, with its states and key mode |
| M5 | `test/status/container-status.test.ts:54` | tells the daemon a new line only when a project's state changed it |
| M5 | `test/status/container-status.test.ts:103` | drops retired projects and stale targets, and is empty once none is left |
| M5 | `test/status/container-status.test.ts:120` | in a live daemon: a moved target leaves the line, and removing the last project clears it |
| M6 | `test/status/feed-late.test.ts:102` | a held feed: status, Stop, the registration and a news header name the lag |
| M6 | `test/status/feed-late.test.ts:161` | status, Stop, the registration and a news header say both delays once |
| M6 | `test/status/feed-late.test.ts:176` | names the project's runners: pytest alone, then beside Vitest |
| M6 | `test/status/feed-late.test.ts:198` | each delay alone has its own sentence |
| M6 | `test/status/feed-late.test.ts:224` | moves only once the stored time is 15 s old |
| M6 | `test/status/feed-late.test.ts:240` | skips a busy store, and reports any other failure once until a write lands |
| M7 | `test/status/group-yields.test.ts:29` | an unlisted revision: the promoted file whose run yields reads apart from the other |
| M7 | `test/status/quiet-wait.test.ts:36` | lists the files it keeps queued as one group, with its end and `squeal run --all` |
| M7 | `test/status/quiet-wait.test.ts:55` | leaves a promoted file out of the wait's group |
| M8 | `test/verdict/decide-listing.test.ts:34` | listingPending=%s fixed=%s whole=%s closuresMayChange=%s awaitingInstall=%s -> %s |
| M9 | `test/verdict/decide-result.test.ts:102` | %s -> %s |
| M9 | `test/verdict/decide.test.ts:331` | %s |
| M9 | `test/verdict/lines.test.ts:229` | case 15 through waitForNamed (untaken asked run at deadline) |
| M9 | `test/verdict/module.test.ts:11` | $id: $name |

Experiment evidence: [initial run 52679622413](https://github.com/hearsay-tools/squeal/actions/runs/52679622413), [attended follow-up 52680597577](https://github.com/hearsay-tools/squeal/actions/runs/52680597577), [auxiliary run 52681332733](https://github.com/hearsay-tools/squeal/actions/runs/52681332733). Raw command outputs with fixture paths redacted and portable probe scripts are in [probes/stable-02-messages](probes/stable-02-messages/README.md). All wrappers exit 0; the findings use the individual outputs, not the wrapper status. Stable was built from the pinned commit and beta archive checksum verified. No local product tests/builds/daemons ran for this research.

## Fifteen consequential code-only cases

| Stable title | Native implementation | Consequence if broken |
| --- | --- | --- |
| `test/delivery/before-edits.test.ts:90` | `rust/crates/squeal-daemon/src/test_news/attribution.rs:113` | First-seen failure falsely attributed to an edit |
| `test/delivery/delivery.test.ts:69` | `rust/crates/squeal-hooks/src/news/delta.rs:85` | Regression or recovery silently skipped or repeated |
| `test/delivery/delivery.test.ts:236` | `rust/crates/squeal-hooks/src/news/delta.rs:85` | One consumer spends another consumer’s update |
| `test/delivery/delivery.test.ts:317` | `rust/crates/squeal-hooks/src/news/delta.rs:85` | Peek consumes a recovery it did not display |
| `test/delivery/failure-group-evidence.test.ts:79` | `rust/crates/squeal-hooks/src/news/failures.rs:16` | Grouped evidence loses actual check identities |
| `test/delivery/failure-producer.test.ts:71` | `rust/crates/squeal-states/src/failures.rs:199` | Old failure borrows a newer run’s age |
| `test/delivery/hold-code-wait.test.ts:135` | `rust/crates/squeal-daemon/src/delivery/sides.rs:5` | Busy side store consumes another surface’s report |
| `test/delivery/uncovered-read-first.test.ts:116` | `rust/crates/squeal-hooks/src/header/warning.rs:94` | Covered edit falsely called untested |
| `test/status/open-readonly.test.ts:73` | `rust/crates/squeal-store/src/read.rs:147::read_once`; `rust/crates/squeal-status/src/open.rs:152::read_from`; `rust/crates/squeal-status/src/open.rs:54::unavailable_of` | Status mutates an older-schema store |
| `test/status/torn-read.test.ts:131` | `rust/crates/squeal-store/src/read.rs:147::read_once`; `rust/crates/squeal-cli/src/status_wait/decision.rs:35::classify` | New revision paired with old evidence |
| `test/status/why-unknown-standing.test.ts:126` | `rust/crates/squeal-daemon/src/results/remote.rs:19::record`; `rust/crates/squeal-daemon/src/service/cleaner/aging.rs:263::lists` | Standing UNKNOWN loses its only run/log explanation |
| `test/status/import-identities.test.ts:51` | `rust/crates/squeal-sections/src/imports/status.rs:123::own_of`; `rust/crates/squeal-sections/src/imports/reads.rs:78::import_counts` | Imported evidence counts under the wrong identity |
| `test/status/group-requested-scheduler.test.ts:104` | `rust/crates/squeal-engine/src/assembly/groups.rs:35::move_up`; `rust/crates/squeal-engine/src/assembly/groups.rs:154::request_local`; `rust/crates/squeal-engine/src/assembly/groups.rs:215::request_groups`; `rust/crates/squeal-states/src/lanes.rs:239::published_requests` | Owed group request disappears |
| `test/retry/records.test.ts:100` | `rust/crates/squeal-cli/src/status_wait/ask.rs:256` | Named request committed after its file stops qualifying |
| `test/retry/no-earlier-pass.test.ts:118` | `rust/crates/squeal-states/src/failures.rs:83` | Retry advice uses wrong producer or prior-pass fact |
