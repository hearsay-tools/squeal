# #353 recurrence: why direct readers had no result at the gate (S1, S2, S6, S7)

Two different mechanisms, one per kind of slice. In the live slices (S1, S2, S6) no rule misfired: direct readers past the edit cut's four went to catch-up. Catch-up orders files by duration with no direct-or-transitive split, and it drained at 14 to 50 files a minute on a 4-CPU remote. A 120 s gate cannot see hundreds of direct readers at that rate. In S7 a rule as written did not apply. 011 C4's handover requeues a killed predecessor's queued files "whatever the policy". It requeued none of about 630, because a dormant start rewrites every row's `pending` to null before any handover reads the rows. That is a defect inside the approved scope.

Row 011-491, wave 152 W0, 2026-12-05. Evidence: [#353's 2026-12-04 comment](https://github.com/hearsay-tools/squeal/issues/353), the Squawk checkout (`scripts/prepr.mjs` and `scripts/direct-importers.mjs` at Squawk `origin/main`, unchanged since 2026-12-02 and 2026-11-26), a copy of its Squeal store (`store.sqlite`, `runs/<id>/report.json`), its daemon and CLI logs, and the four worker transcripts (read locally, not copied). Squeal source at `squeal--v0.1.751`; the cited core files have no diff from `squeal--v0.1.748`. The slices ran 0.1.751, with one 0.1.748 daemon in S7. No reproduction ran: the store and logs answered more than a fixture could.

| Slice | Squawk PR, worktree | Squeal worktree id | Remote |
|---|---|---|---|
| S1 | #4845, `51dec490` | `ffe8a9ba07530a25` | Proxmox LXC, 4 CPUs |
| S2 | #4849, `09782872` (S2 named no PR) | `a8a9a02ba3baa29c` | agent37 instance, 4 CPUs |
| S6 | #4901, `46120d94` | `3e62dfeefe5fea6f` | Proxmox LXC |
| S7 | #4903, `dc28963c` | `28ad687ee0ff7070` | Proxmox LXC |

The store had already deleted these worktrees' `revisions` rows, so no revision's changed paths or edit/catch-up class can be read back. Runs, reports, logs and transcripts remain.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | S1/S2: edit or catch-up, what ran ahead | Mostly catch-up (S1 status: 1,100 queued at 07:06; six capped promotions woke it). Per revision: not determined, the rows are gone. Ahead of the direct readers ran transitive files with known durations, including 8 to 22 s parity tests: 226 transitive files before S2's median direct reader. | verified in store and logs; class rule read in source, 0.1.751 |
| 2 | S7: which bootstrap branch | The predecessor-work exception (C4 handover) should have applied: the files were queued by a daemon that Squawk's systemd unit killed. It found nothing, because the next start was dormant. `deferredStart` re-adds every stored row with no key and commits (`bootstrap.ts:337-346`), and the commit writes `pending` as null for an unkeyed file (`ledger.ts:781`). When the baseline finally runs at the wake, it reads the rows then (`bootstrap.ts:147-149`), so `handover.ts:54` skips every file and `bootstrap.ts:265` leaves every miss unqueued. The same erasure keeps the daemon dormant: `storeOwesAtStart` finds no pending row (`owed-at-start.ts:22`). | sequence verified in logs and transcript; cause read in source code, 0.1.751 |
| 3 | S6: why the transitive reader stayed pending | It was queued as catch-up, as written, and ran 15 min after the last edit and 6.5 min after the PR opened. The gate does not block on transitive readers. | verified in store and transcript |
| 4 | What status printed, and did the gate keep it | Squeal named a command each time: `squeal retry` for "nothing queued it", and "`squeal status --wait 60000 <test file>` moves a named one ahead" for queued files. `prepr.mjs` keeps only the reason before the first colon and drops the command. | verified in transcript; read in `prepr.mjs` |
| 5 | In-scope fix, and policy options | Two in-scope candidates: the S7 dormant-start erasure of the handover, and the 50-file promotion cap counting current files. Four policy options for the human, with costs measured below. None of them makes a 120 s gate pass for S1 or S2 at the measured throughput. | measured from the store; costs inferred from throughput |

## Rules in play (read in source code, 0.1.751)

- **Catch-up class.** One revision with 10 or more keyed paths is all catch-up (`revision.ts:71, 85-105`). A dormant daemon's wake counts every owed path as one revision. All four daemons started dormant ("starts on first code edit or squeal run"), so a first burst of edits wakes the daemon as a single large revision.
- **Edit cut.** The cut keeps changed tests and namesakes, then K = `tierSize` = 4 from the direct importers and transitive readers, shortest first (`edit-select.ts:87-110`, `types/policy.ts:546`). The rest is catch-up (`refinement.ts:373-380`).
- **Catch-up order.** Failing files first, then shortest known duration, unknown durations last. Direct and transitive readers are not told apart (`queue.ts:479-497, 620-658`).
- **Quiet wait.** Catch-up waits `CATCHUP_QUIET_MS` = 120 s after the last revision that queued a file of the lane (`quiet.ts:28, 76-89`). A capped named wait ends the quiet wait.
- **Background ceiling.** Catch-up runs as backlog tiers. These go through the background ceiling, 0.75 of the CPUs, which is 3 on a 4-CPU remote, retried every 2 s with no limit (`scheduler/capacity.ts:28, 234-243`, `runner-host/remote/admission.ts:219-245`). S1's log has 16 remote refusals between 07:06 and 07:46.
- **Named wait.** A wait on a test path asks one run of a named stale or unknown file that nothing has queued (`status-wait-ask.ts:21-28`). A wait on a source path never queues. It promotes the files that are already queued, and past 50 selected it promotes the named files plus 50 direct importers. Those 50 come in store row order and include files that are already current (`cli/wait/named.ts:381, 402-431`, `promotion.ts:41-78`). This promotion path follows spec 024 D1. 011 C15's text still says a source selection is not promoted.
- **Lookup-only start.** On a lookup-only start, a missing result is queued only for predecessor work, a resumed rest, the live edits that woke a dormant daemon, or a held failure (`bootstrap.ts:239-266`).

## Per slice

Numbers come from [`probes/issue-353-recurrence/queue-position.mjs`](probes/issue-353-recurrence/queue-position.mjs) over the store copy ([results](probes/issue-353-recurrence/results.json)). "Direct" uses Squawk's own `directImporters` rule at the slice's commit. Times are UTC on 2026-12-04.

**S1** (`fd43aa366`, 17 changed paths, 10 of them sources, 78 direct readers of 2,156 test files; Squeal selected 1,311). Before the worker's hand promotion, the 3.8 min after the last edit ran 58 files at 14 a minute: 49 transitive and 9 direct. Only 5 direct readers finished by the gate's 120 s. At 07:18 the worker counted 44 direct readers without a result. Over the whole 13.6 min revision, the queue ran 38 files a minute, and 29 direct readers had still not run by 07:28. Prepr's own waits promoted 14 named files, then 57 of 1,311 capped. The worker's harness (Antigravity) also killed the first two prepr calls at 128 s and 118 s, before they printed. The gate passed at about 07:50, with all 63 direct importers current, only after the worker ran the missing ones by hand each round. **Rule:** catch-up order plus throughput.

**S2** (`37b9e52e6b`, 47 changed paths, including `squeal.config.json` and two parity testkits; 295 direct readers). In the 10.5 min after the last edit, 434 files ran at 50 a minute: 294 transitive and 140 direct. 85 of the 140 ran in the worker's named runs. 52 direct readers finished by the first gate's end. 226 transitive files ran before the median direct reader. The slowest files ahead of it were parity tests of 15 to 22 s. Prepr failed five times, on 206, 84, 70, 62 and 53 direct readers, the last after a 360 s wait. It passed at 09:05, 37 min after the first edit and 4 min after the worker named the rest by hand. **Rule:** the same. Why slow parity files came before faster direct readers under shortest-first is not determined. Readers with unknown durations sort last, and S2 moved modules, but per-file prior durations at the time are gone.

**S6** (`11cc04a73e`, 18 changed paths, 50 direct readers). Prepr passed at 19:48 and 19:59 with 1,079 transitive files pending, reported as "queued behind the vitest tier of 4 test files". `worker-wait-outcomes.test.ts` reaches the change only through testkits. It first ran at 20:10:16, in revision 18's 641-file catch-up (19:55 to 20:12, 37 files a minute). That was 15 min after the last code edit, 6.5 min after the PR opened, and it failed there as in CI. **Rule:** none misapplied. Catch-up throughput, and the gate's choice not to wait for transitive readers.

**S7** (`d87510f3f`, 20 changed paths, 266 direct readers). The sequence, from the daemon log and the transcript:

1. Live edits left 567 files queued and 4 running at 20:57.
2. At 20:59:41 the daemon died: "SIGTERM while it ran in systemd unit cezar.service". It had been spawned inside Squawk's cockpit unit, and a cockpit restart killed it. On 2026-12-04, 23 daemon processes in this store's logs died this way, in 6 bursts.
3. At 21:02:25 a `squeal start` daemon came up dormant and stopped after 19 s: "no session registered for 3 s".
4. At 21:02:49 a hook started a third daemon, also dormant.
5. Status showed 639 queued at 21:02:29, then 0 queued and 629 stale at 21:03:43, with the reason "last passed at other inputs, nothing queued it (the baseline is lookup-only)". The doc-only commit came after this, not before.
6. Prepr (21:06:52 to 21:09:08) failed on 194 direct readers, with 429 more reported pending for that reason. The daemon started no tier in that window (log: "no tier for 60 s" at 21:08:48), even though prepr's first wait named the 194 by their own paths.
7. The cockpit killed this daemon too, at 21:09:10.
8. After `squeal run tests` on the 194, they ran as one tier from 21:13:37 and exposed one real failure (`run-settlement-engine.test.ts`).

**Rule:** the C4 handover should have requeued the predecessor's queued rows. The two dormant starts erased them: each `deferredStart` committed every row with a null key and so a null `pending` (`runner-wake-open.ts:166-174`, `bootstrap.ts:337-346`, `ledger.ts:781`), and the handover reads the rows only at the wake. The code's own comment notes the rows lose their keys ("read before `deferredStart` commits the rows with no key", `runner-wake-open.ts:167`). It keeps only a yes/no of whether work is owed, and after the first dormant start that answer is no. The 21:02:29 "639 queued" fits a status read before the second daemon's start commit, and the 21:03:43 "stale" fits the third daemon's dormant lookup, which keyed the files without queueing them (`bootstrap.ts:404-418`); the reason "nothing queued it" needs a keyed row with `pending` null (`file-class.ts:207-210`). C15's named-wait ask should also have asked runs of the 194 stale files. Why a dormant daemon ran none of them between 21:07 and 21:09 is not determined.

## What fits the approved scope

1. **S7: a dormant start erases the handover.** A killed daemon's queued files were not requeued across two dormant restarts. That breaks C4 as written ("whatever the policy"), and it is the one repair inside scope. The repair keeps the predecessor's pending rows, or their ids, through `deferredStart` until the wake's baseline hands them over, and a dormant start with pending rows wakes as work owed. Its failing test: kill a daemon with rows queued, start a dormant daemon, stop it unwoken, start another, wake it, and expect the files queued. This is read in source, not yet reproduced; the repair's test is the reproduction. A second check belongs in the same row: whether a named wait's ask wakes a dormant daemon (S7's 194 named files ran nothing for 2 min).
2. **Promotion cap.** The source-path promotion counts current direct importers against its 50-file cap (`promotion.ts:41-78`), so fewer queued readers move ahead. Read in source; its effect on these slices is not measured.
3. **Status lines.** No Squeal status line needs adding for these slices: every reason above carried a command. The text was lost in the gate. That repair is in Squawk's `prepr.mjs`: keep Squeal's step text, or name the direct readers in a `squeal status --wait` call, which asks runs of stale files and promotes queued ones.

## Policy options for the human (each costs measured on these slices)

| Option | Effect on these slices | Cost |
|---|---|---|
| A. Direct readers ahead of transitive within catch-up | At the measured 14 to 50 files a minute, the direct readers alone take 1.6 to 5.6 min in S1 (78) and 5.9 min in S2 (295). Today 5 of 78 and 52 of 295 finished by the gate, and the rest waited 10 to 37 min. A 120 s gate still fails both. | Transitive readers wait the same minutes longer, and S6's failing file was transitive. It changes C4 step 4's order. |
| B. Shorter or no quiet wait for an edit's catch-up | At most 120 s per burst. Capped waits already ended the wait in S1 (4 times), S2, S6 and S7. | Not determined: quiet waits live in daemon memory. It brings back runs during edit bursts, which the 120 s wait was chosen to stop. |
| C. A source-path wait queues unqueued readers | S7 only, and the in-scope repair above removes S7's cause. The 194 ran as one tier in about 4.5 min. | A source path here selects 175 to 1,510 test files (Squawk's E5 counts), so it needs a "direct only" limit. Squeal's direct marks and Squawk's literal rule differ (78 vs 14 named in S1's first wait). |
| D. Throughput: remote capacity and ceiling | 1,100 queued files at 14 to 50 a minute is 22 to 80 min. The 4-CPU remotes refused backlog tiers under the 3-CPU ceiling. | The project's remote size and `ceiling` setting, not a Squeal rule. |

Separate from #353's rules: Squeal daemons spawned from inside a systemd service die when it restarts. That started S7's chain. Whether a spawned daemon should leave the caller's unit is a product decision.

## Open questions

- S7: why the 194 files named in prepr's wait got no run from the dormant daemon between 21:07 and 21:09. The store keeps only recent retry records, so whether the asks were stored is not readable now.
- S7: why the second daemon stopped without waking. Either the policy defers keying, or the remote walk was still running when it closed; the code allows both. Either way its own `deferredStart` had already erased the rows.
- S1 and S2 revision classes, and each file's prior duration at queue time: the store deleted them with the worktrees.
- Whether a different file order alone would have let any of the slices pass is not determined. Throughput bounds all four.

## Sources

- Squeal `squeal--v0.1.751`: `src/core/scheduler/{revision,edit-select,edit-cut,queue,quiet,bootstrap,handover,refinement,capacity,admission,ledger,runner-wake-open,owed-at-start}.ts`, `src/core/runner-host/remote/admission.ts`, `src/cli/status-wait-ask.ts`, `src/cli/wait/{named,promotion}.ts`, `src/core/status/next-step.ts`.
- Squawk `origin/main`: `scripts/prepr.mjs` (`c5e8f785e`), `scripts/direct-importers.mjs`; `.ai/specs/2026-12-03-task-supervisor.md` (E5 slices and selection counts).
- The Squawk store copy and daemon logs `daemon-<id>.log` for the four ids above; the worker transcripts of Squawk tasks `51dec490`, `09782872`, `46120d94`, `dc28963c`.
- [research/issue-353.md](issue-353.md) (0.1.741 offline-restart reproduction).
