PASS 07755cbf39c8f8811c896975a275228c2e1066b0

Reviewed `9c9420acff..07755cbf39`: the two macOS sleep changes, the shared process-group signal repair, and the test changes. No new blocker relative to the base. The metadata-only observation requirement remains unmet at **both** versions; the measurements below must not be read as a no-missed-metadata pass.

## Paired release observations

[Independent run 52046477092](https://github.com/hearsay-tools/squeal/actions/runs/52046477092), one `macos-26` runner, base then head. Both release binaries used the same built runner bundle and separate private fixture homes. Production at `2132154161` is identical to frozen `07755cbf39`; only tests changed afterward. The original and rebased watcher commits have identical file blobs: `25cb6c775e` = `bf055c7902`, `ffb7761be4` = `da5014a7b0`.

Each version registered a main worktree and a linked worktree whose Git directory was outside its root; each contained an imported input in a nested repository. After startup, read-only SQLite observations measured stored input hashes and revision HEAD without status RPCs or hooks that could themselves ask for a comparison. There were 106 edits per version: two after five idle minutes, two after ten seconds, two after one second, then 100 alternating roots/inputs. Ten edits also created and filled a new directory. That combined operation alone does not isolate new-directory detection; the native new-subtree test below does.

| Observation | Base | Head |
| --- | ---: | ---: |
| Edits noticed | 106/106 | 106/106 |
| Median notice | 82.3 ms | 101.0 ms |
| Maximum notice | 182.3 ms | 463.8 ms |
| Edits after 300 s quiet, main / linked | 158.6 / 182.3 ms | 142.5 / 463.8 ms |
| Edits after 10 s quiet, main / linked | 171.3 / 141.7 ms | 150.2 / 143.7 ms |
| Edits after 1 s quiet, main / linked | 124.6 / 144.4 ms | 154.5 / 122.3 ms |
| Daemon CPU during 300 s idle | 5.66 s | 1.84 s |
| Stop main / linked, exit code 0 | 152 / 127 ms | 184 / 132 ms |
| Daemon termination | clean, code 0 | clean, code 0 |

CPU is one sequential five-minute observation per version, of the daemon process only, not descendants, energy use or a statistical performance estimate. Both daemons remained alive throughout the idle observation. All edits were noticed within half a second at head.

**Existing metadata limit:** each version also received ten tree-equivalent branch switches and ten empty commits, alternating the two roots. In all **20/20 per version**, the newest stored `revisions.head` did not reach the new commit within 35 seconds. These operations changed Git metadata without changing tracked contents. This is a shared base/head observation failure, not evidence that a specific kernel event never arrived. I cannot report a successful wake for HEAD/index/refs or promise a 30-second recovery. The brief treats faults reproduced at base as notes, so this does not become a new-change blocker.

## Wake, loss, stop and signal boundaries

The callback publishes paths or loss before triggering the user event. Pump clears the kernel queue before exchanging loss and draining paths: an earlier publication remains available to drain; a later callback leaves another wake. System-drop flags, oversized batches/paths and channel capacity failures request loss before Git filtering. No concrete new lost-wakeup race was found in that ordering. This source audit and bounded runtime sample do not exhaust callback schedules or force a real kernel overflow.

Filtering descendants of `.git` avoids wakes from store writes; a path naming `.git` itself still requests reconciliation. Base `Rules` already excluded Git descendants, and neither version has a separate subscription to a linked worktree's external Git directory. The runtime metadata limit above is stronger evidence than assuming those operations wake promptly.

Actual targeted selections, all passing:

| Target | Passed |
| --- | ---: |
| macOS `squeal-watch --test native` | 8 |
| macOS `squeal-watch --test feed` | 8 |
| macOS `squeal-hosts --test hosts process::group::` | 11 |
| Linux same signal group | 13 |
| macOS `squeal-daemon --lib registration::handle::rests::` | 10 |
| macOS `squeal-daemon --lib bell::tests::` | 5 |

The native tests include create/edit/rename/replace/delete/new-subtree, exact nested-checkout inputs, hard links and teardown. Feed tests cover latched loss and capacity synthetically. Rest tests distinguish descriptor wakes from the one-second fallback and exercise edit/request/pool/stop/peer-store/writer/runner-death boundaries. Bell tests include the sleep gap and 20,000 message handoffs. The latter test the daemon bell, not every FSEvents callback interleaving.

The EPERM repair remains conditional on positive owned-child exit evidence and `EmptyOrOnlyLeader`; unknown membership, another group member or a live child remains an error. The caller retains its child lock, preventing reap/PID reuse while checking, and never retries the signal. An independent negative control spawned a live child, injected EPERM even with favorable membership evidence, required the error to remain and verified the child still lived. It passed on macOS and Linux. The positive exiting-child test also passed. This change is shared with Linux: a refused signal can now spend up to 495 ms plus scheduling delay waiting for positive exit evidence; it does not add that wait to successful signals.

## Test changes and original CI failures

[Run 52047587315](https://github.com/hearsay-tools/squeal/actions/runs/52047587315) made 120 exactly-one-test selections on one `macos-26` runner: original or repaired tests, base or head production, ten repetitions of each of three tests. Original failures reproduced the author's exact assertion or `WouldBlock` error at base:

| Test, passes / 10 | Original at base | Original at head | Repaired at base | Repaired at head |
| --- | ---: | ---: | ---: | ---: |
| Quiet comparison preserves an event without a change | 0 | 0 | 10 | 10 |
| Uncovered edit checked before SQL and offer | 9 | 9 | 10 | 10 |
| Joined listing compared with disk | 9 | 10 | 10 | 10 |

The repaired reads retry bounded `WouldBlock` on macOS; the quiet test waits for asynchronous notification. They preserve freshness/revision, edited-path and current-result assertions. These failures predate the reviewed production changes. The separate Linux CLI row-1024 failure was assigned to its author and another reviewer; it was not duplicated here.

[Run 52050459791](https://github.com/hearsay-tools/squeal/actions/runs/52050459791) exercised the final frozen-head test changes: joined publication 5/5, withdrawn-key spending 5/5, delivery/lost group 7/7, first Stop with moving reads 5/5, linked-backlog race 5/5. Final publication confirmation retries reread after withdrawal. Hook retries allow transient refusal before eventual delivery while preserving the old-key non-spend, new-failure spend, and no-duplicate assertions. They no longer require the first hook beside an edit to deliver news; they do not prove an unchanged per-hook latency bound.

Other test-only changes narrow coverage explicitly: three `root_names` tests are removed from macOS discovery while Linux still runs them; this leaves the known conservative root-churn/liveness gap untested there. Their removal is not proof that a wrong current pass is impossible. The Stop fixture now gates completion so its deadline/count/hold assertions cannot race an already-finished run. The linked-backlog fixture adds 500 ms before watch startup, reducing startup/late-event overlap coverage; no product change accompanies that delay.

## Limits and evidence

No full suite was rerun. The author's original full run `52043074042` failed; the frozen-head full run `52049909001` was still running when this review was written. This review does not certify full-suite CI for release. Runtime probes used Node 26.13.0; the signal negative control also ran on Linux, and the test-only repairs leave their Linux branches unchanged. No local builds or test load ran: Squeal's configured check listed zero test files and supplies no Rust verdict, so the required Rust checks ran explicitly on GitHub runners. The final documentation-path status wait timed out after 60 seconds with its remote dormant and tests unlisted; no local check pass is claimed.

Probe mistakes selected zero tests for initial publication/rest/bell/Stop filters; those were excluded and corrected with the nonzero selections above. Earlier redundant final-fixture runs were cancelled while correcting targets. A green workflow wrapper was never counted as a test pass without inspecting its selections. All temporary review workflows were removed after collection. No additional boat.dev machine was started for this second part.

[Raw observations, scripts and targeted logs](/p/squeal/tasks/43cbdc17-7591-4403-96e2-0c02ecc919ff/files?artifact=d8dc7142-00e7-4d78-93b0-b05978ecc04d) are published as the task artifact; workflow links above provide the runner records. The artifact includes the 40 unsuccessful metadata observations as well as successful edit measurements.
