# Beta.268 since the combined review

**PASS.** 0 blockers, 3 notes. The half-second target was missed. I found
no new fault in normal use that was absent from beta.267.

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave
`c42d032e1d35367bbb154427602bb0d9b1d42e38`, clean. Base `11feca8f07`.
Run 53238889457: `cargo build --release --locked -p squeal-cli`,
`pnpm install --frozen-lockfile`, `pnpm run lint` (5,691 files, 22 warnings,
2 infos), `pnpm run typecheck`, `pnpm run build` and
`git diff --exit-code --stat` passed. `squeal checks` listed 0 files; `squeal status --wait 60000`
on the four runtime files and on this report exited 3, no daemon at revision 0.

## First listing

`704aff8964` exactly reverses `4ec93a2cf1` apart from index lines. No
`looks.rewritten` remains. Only the path before the first index calls
`first_edit`. The later `note_news` in `writer.rs` does not depend on the
order of looks. The 1397 merge has the reviewed patch ID. The last commit changes
only tests: a delay before starting the watcher on macOS and a retry on
`WouldBlock` after listing. It keeps the 20 s limit and the assertions.

53239602715: paused Vitest in `configResolved`, changed a source, replaced
it with the same bytes 118 ms later, then released the listing. Both builds
read 2 (pass) and 3 (fail). All six candidate source, test and folder waits
matched beta.267 (`42c5c4bf2f`). Source: 360/379 ms against 360/362 ms.

## Waits and readers

53239602715 and 53240975282 both failed. On all three builds, 24 node:test
files read the edited source. One took 10 s. One or five `status --wait 24000 --json`
commands ran together, including while a test disappeared and came back or
lost an import. All 48 named verdicts and exits were right (18 failures),
as were all 22 final folder answers. Of 14 unnamed waits, one returned
quiet instead of news. Its named failure returned in 78 ms; the failure
could already have been known when the unnamed wait began.

1. **Proven timing misses, cause unverified.** 8/62 commands took over 500 ms
   longer than at `11feca8f07`. With five waits the failure took 10.299 s
   against 1.040 s there and 1.245 s on beta.267. Its body failed before the
   slow test ended. The old head also took 10.302 s for the passing test;
   beta.267 took 11.153 s for failure news alone. The last answer of each
   group of five slipped by at most 230 ms against the old head. Record tier
   completion, not just test bodies, to test 1397: `assembly/gather.rs:220`
   requires a slot and `squeal-scheduler/src/plan.rs:132` excludes edit tiers.
2. **Proven extra reader.** Both heads still named the second reader after
   it lost its import in 3/4 races and in both checks after settling. Beta.267
   did not, but its tests finished in a different order. This remains
   possible under 1417. Log which guard kept the read in
   `assembly/learn/beyond.rs:63-69` before changing the rule.

## Shared random test

3. **Proven test race.** 53238858866 and 53239881365, `groups=true`,
   `beside=true`: unmodified seeds 3721, 3723, 3724 and 3725 clean, 112 steps,
   6,978 comparisons. The first run failed at `hunt/beside.rs:106` on seed
   3722, step 10. The writer must write twice but can sleep 260 ms between
   writes with only 201 + 49 ms allowed. With a 350 ms minimum before the
   edit and timing logs, 3722 was clean (1,962 comparisons). Wait for the
   second write with a deadline instead.

**Not tested here:** macOS, parity, full suites (CI 53238739221 and Rust
53238736831 pending when checked), standard benchmark, remote runners or a
config that rewrites on every load. The last case was withdrawn with 1366.

## Follow-up: did both waits beat the slow test?

53242560991 rotated all three builds on one machine per scene, six passes
and six failures each. Five waits began when `t00` started its 10 s sleep.
In `drop`, `t23` lost its import then. A round counts only if both `t22` and
`small.mjs` answered before `t00` finished.

| Scene | beta.267 | `c42d032e1d` | `80183bd233` |
| --- | ---: | ---: | ---: |
| `five` | 11/12 | 11/12 | 12/12 |
| `drop` | 7/12 | 10/12 | 11/12 |

Only beta.267 `five` round 3 split: `t22` answered early, but the source
also needed `t23`, in `t00`'s batch. Of nine late `t22` answers, seven runs
started after `t00` finished. Two shared its batch (`c42d032e1d`, `five` 3
and `drop` 5). The test processes exited at 340 and 330 ms, but the daemon
recorded the batches ending at 10,030 and 10,085 ms. No separate completed
`t22` run waited for a look. The two extra `t23` selections in `drop` did
not change the verdicts.

The earlier pair (53242140445) also showed no increase: beta.267 versus
`c42d032e1d` was 12/12 versus 11/12 in `five`, 9/12 versus 11/12 in `drop`.
The hunt repair `bb305ebc0e` passed seed 3722 unchanged in 53242247552
(28 steps, 1,962 comparisons).
