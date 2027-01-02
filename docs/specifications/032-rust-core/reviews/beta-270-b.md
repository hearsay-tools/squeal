# beta.270, combined review, part b: idle sessions, a test that writes its own file, names from the time

Head `729cc79e51b7cea784c986216f68b5ac790f1ea0`, range from `1b24ba4f09f25216b9cbd382683503026ec7760a`. Beside beta.268 (`4dda60178d`) and stable 0.1.812. This part: 1429, 1443, 1424, and what 1356 makes together with 1429 and 1443. Each change has its own review; here only what the combination does. **Verdict: open, two runs still go.**

## Runs

| Run | Result |
| --- | --- |
| Random hunt with a first part for each edit, a program that writes beside it, and a test that writes its declared files while it runs; seeds 2701 to 2703, 36 steps ([53292056209](https://github.com/hearsay-tools/squeal/actions/runs/53292056209)) | 3 of 3 clean: 15,186 results compared with a cold engine, 57 first parts, 50 steps with a writer, 6 edits of the test that writes, which then ran 7 times |
| One project with 235 test files and an edit every 2 s; 16 scenes of 1424 and the update from beta.268; Vitest 5.0.3, 4.1.10, Jest 30.2.0 ([53292057351](https://github.com/hearsay-tools/squeal/actions/runs/53292057351)) | 380 answers on the head, each beside the same test run twice by hand: no wrong pass that beta.268 does not have |

### Edits that go on, with tests that write, copy and name from the time

235 test files read one module. Five more things happen in them: two tests write a declared file (`runtimeFiles`) and go on for 0.5 s, one copies a folder, two name a folder from the time, one reads what another writes. 11 edits, 2 s apart, the last one breaks; then 11 more, the last one repairs.

| Runs of a test file up to the end | head | beta.268 | stable |
| --- | --- | --- | --- |
| Vitest 5, first run of all | 17.6 s | 138.7 s | not comparable, it answers at once |
| Vitest 4, first run of all | 20.8 s | 81.2 s | the same |
| Vitest 5, the test that writes and reads its file | 4 | 12 | 4 |
| Vitest 4, the same test | 4 | 80 | 4 |
| Vitest 4, its answer after the repair | 3.2 s | 36.9 s | 1.5 s |
| Runs in 15 s at rest, four times in the scene | 0 | 0 | 0 |

So 1443 and 1356 do what they say, also together. On Jest the rule for the declared file did not hold in my project on any version: the test that reads its own file gets no result on head, beta.268 and stable, with about one run in 15 s on the first two and 28 on stable. I did not look for the reason, as the three agree.
