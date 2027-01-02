# beta.270, combined review, part b: idle sessions, a test that writes its own file, names from the time

Head `729cc79e51b7cea784c986216f68b5ac790f1ea0`, range from `1b24ba4f09f25216b9cbd382683503026ec7760a`. Beside beta.268 (`4dda60178d`) and stable 0.1.812. This part: 1429, 1443, 1424, and what 1356 makes together with 1429 and 1443. Each change has its own review; here only what the combination does. **Verdict: open, two runs still go.**

## Runs

| Run | Result |
| --- | --- |
| Random hunt with a first part for each edit, a program that writes beside it, and a test that writes its declared files while it runs; seeds 2701 to 2703, 36 steps ([53292056209](https://github.com/hearsay-tools/squeal/actions/runs/53292056209)) | 3 of 3 clean: 15,186 results compared with a cold engine, 57 first parts, 50 steps with a writer, 6 edits of the test that writes, which then ran 7 times |
| The same hunt with shared import lists and with the step `shadow`; seeds 2701 to 2704 ([53297232755](https://github.com/hearsay-tools/squeal/actions/runs/53297232755)) | 4 of 4 clean: 13,321 results compared |
| One project with 235 test files and an edit every 2 s; 16 scenes of 1424 and the update from beta.268; Vitest 5.0.3, 4.1.10, Jest 30.2.0 ([53292057351](https://github.com/hearsay-tools/squeal/actions/runs/53292057351)) | 380 answers on the head, each beside the same test run twice by hand: no wrong pass that beta.268 does not have |
| Eight idle sessions, each in its worktree, 240 test files, the agent of `bench/d17` that reacts to the hooks; 2 pairs, EPYC 9V45, 4 CPUs, steal 0 % ([53293639781](https://github.com/hearsay-tools/squeal/actions/runs/53293639781)) | each of 48 news came once, to the right session; see below |
| A failure that another worktree finds: a session is idle, and 236 test files that its edit reaches have no result there. Another worktree makes the same edit and runs all; 4 rounds for each version, EPYC 7763 ([53299484790](https://github.com/hearsay-tools/squeal/actions/runs/53299484790)) | no version wakes the idle session in the 85 s after it, so the sleeping line of 1429 takes nothing away; note 1 |
| The first form of that scene, in which the session's own run found the failure, 6 rounds ([53292752835](https://github.com/hearsay-tools/squeal/actions/runs/53292752835)) | told 6 times of 6, once each, on all three versions |

### Edits that go on, with tests that write, copy and name from the time

235 test files read one module. Five more things happen in them: two tests write a declared file (`runtimeFiles`) and go on for 0.5 s, one copies a folder into a name from the time, one names a folder from the time, one reads what another writes. 11 edits, 2 s apart, the last one breaks; then 11 more, the last one repairs.

| | head | beta.268 | stable |
| --- | --- | --- | --- |
| Vitest 5, first run of all | 17.6 s | 138.7 s | not comparable, it answers at once |
| Vitest 4, first run of all | 20.8 s | 81.2 s | the same |
| Vitest 5, runs of the test that writes and reads its file | 4 | 12 | 4 |
| Vitest 4, runs of the same test | 4 | 80 | 4 |
| Vitest 4, its answer after the repair | 3.2 s | 36.9 s | 1.5 s |
| Runs in 15 s at rest, four times in the scene | 0 | 0 | 0 |

So 1443 and 1356 do what they say, also together. On Jest the rule for the declared file did not hold in my project on any version: the test that reads its own file gets no result on head, beta.268 and stable, with about one run in 15 s on the first two and 28 on stable. I did not look for the reason, as the three agree.

### Idle sessions

Four sessions each edit a module and end their turn. Their tests take 1.5 s, so the answer comes when the session is idle: two write a declared file, and two name a folder from the time, one of which also copies a folder into it. Then the same after six edits of the file that all 240 tests read, 1.5 s apart, and while the daemon is stopped and started.

| | head | beta.268 | stable |
| --- | --- | --- | --- |
| News told once, of 48 (24 failures, 24 repairs) | 48 | 48 | 46; 2 repairs did not wake the session and came with its next prompt |
| End of the turn until told, median of the first 16 | 1.8 s | 1.9 s | 1.9 s |
| the same after the steady edits, median of 16 | 2.2 s | 1.9 s | 1.6 s |
| the same around a stop and start of the daemon, median and slowest of 16 | 1.8 and 2.5 s | 1.4 and 2.5 s | 1.9 and 19.7 s |
| Processor seconds a minute at rest, eight idle sessions that owe nothing | 1.46, 1.47 | 5.46, 5.45 | 1.88, 1.88 |
| the same after all the news | 0.35, 0.35 | 4.56, 4.56 | 1.17, 1.32 |
| the same while a program writes four declared files twice a second | 11.3, 11.4 | 16.7, 16.6 | 9.8, 9.7 |
| Runs begun in these three minutes | 0 | 0 | 0 |
| Sessions told of these writes | 0 | 0 | 0 |
| Waiting hooks at the end, and until they end with their sessions | 8, 0.1 s | 8, 0.2 s | 8, 1.0 s |

## Notes

1. Same on beta.268. After another worktree found a failure, stable tells it with the session's next prompt or the tool call after it, 4 of 4. Both betas do not, 0 of 4 and 0 of 4: that hook only asks the engine to look, and the text comes with a later one. The times at which it comes were not measured. The tables of both runs are red because my scene expected a wake that no version gives.
2. Same on beta.268, and planned for the next beta (recorder 11): a test that copies a folder and cleans up keeps its pass when the source changes, also after the update. When the copy stays, no pass is saved, but a failure stays after the source is put back.
3. A note that a test leaves in `node_modules/.cache` and that its next run reads: beta.268 tells the second run's failure, the head keeps the first pass, as stable does. Recorder 11 repairs it.
