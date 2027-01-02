# 032-1394: a writer beside the tests, third review

**PASS `63309f5a634c5a16ea15df2291f67a07bb6293b3` against `4b2e1f1c8e`.** No remaining proven blocker. Two timing checks still fail on macOS; neither shows a new fault against the base.

`git rev-parse HEAD` matched with replacements off. GitHub 53272885845: `pnpm install --frozen-lockfile`, `pnpm run build` (clean tree), `pnpm run lint`, `pnpm run typecheck` and `cargo fmt --check` passed on Linux. Private material passed. `squeal status --wait 60000` on the changed paths: no daemon, revision 0. No full CI or release benchmark here.

## Repairs verified

- **Lost watch.** Hide `a` with `a/out.dir/first.tmp` ignored by `*.dir/` and `*.tmp`. Drop only `*.dir/`. Git names no member there. In 41f54cce8a the Linux watch missed `a/out.dir/new.test.js`; the base saw it. My `review_unignore` now gets that exact path. `Synced::follow` changes the live rules and inotify follows the folder as if it just arrived.
- **Forgotten folder.** A look from 180 to 245 ms of stillness left a folder neither listed nor hidden, with no wake. `Found::again` now records what was actually listed. My `review_straddle` finds it still hidden with a wake (both probes: 53260804861 then 53272885845).
- Replacing the whole watch in 97b456a4af held up an edit past its deadline with slow Git and five folders coming and going (53266571224). On the final head `a_folder_that_moves_between_the_looks_holds_up_no_first_part` passed twice each on Linux Node 26.13 and 22.19 and macOS Node 26.13.

## Real clients

D17, paired Linux release builds, ten Vitest files (53276702804 and 53279955221, excluding four invalid fixtures in the first run, corrected in the second). Of 153 `status` or `run` calls per build, exits 0/1/3 and cut-off clients were 42/42/65/4 on head, 40/34/73/6 on base. Every verdict matched a separate Vitest run at the corresponding inputs. I changed tracked and ignored inputs, nested names, readers, ignore rules and a nested repository; tried a link, rename, replacement, daemon restart and 1–3 s pauses. Both versions sometimes gave no verdict for a link or recursive listing. Both stored the new failing test within 3.5 s of its arrival after un-ignoring, during writing and after release. Five waits across a slow look passed on each.

With a new name every 115 ms, simultaneous 4.8 and 6.5 s waits could give generic deadlines. Unbounded group and whole runs named `assets/cache` and exited 3 in 30.22–30.81 s. Default Stop took 47–1317 ms with no hold. It reported three real failures and an unknown, or could be silent. With a required group and 4 s limit, Stop held once, named the pending test and suggested `squeal run last --wait`; the sequence took 5.29 s. The kit's separate planted check used `status`, which cannot start that group on either build.

One Xeon 6975P-C pair, CPU seconds / Git status calls, base to head: 6 s idle 0.032/0 to 0.033/0; ten edits 2.942/23 to 2.928/23; writer plus edits for 15.2 s 29.240/288 to 28.873/285. Not a general bound.

## Checks and limits

`cargo test --locked`, including ignored tests, final head: watch library and native 49/49 Linux, 14/14 macOS. Engine `restless` and `subscription::rounds` 22/22 plus four probes Linux; 10/10 macOS (rounds is Linux only). Linux `busy_folder` 11/11 per Node and CLI `rests::hidden` 72/72 requests answered.

**macOS:** `busy_folder.rs:413` missed 8 s after writing stopped (10/11 passed); `rests/hidden.rs:128` missed 15 s for 5/27 selected requests and 8/9 whole runs. On base, using `rests` for its older state, the edit itself timed out at 25 s and 5/27 and 9/9 lacked a verdict (53266342967). Keep those deadlines visible; measure the four concurrent projects separately too.

Before the repairs, 41f54cce8a (53258156337, 53266342967): Linux per Node passed 10 library, 56 assembly (`busy_folder`, `moving_folder`, `rests`, `own_writes`), 30 CLI `run::rests`. Eight 4 s builds: 40/40 answers per Node within 481 ms; twelve readers: 20/20 within 4266 ms. Mac: 10/10, 55/56, 29/30 (same two timing tests), `registration::` 174 + 148 + 18 passed. Not all repeated after repair.

`random-hunt.yml` seeds 1–4, 32 steps, final head: 8 clean (53278085461, 53278088240). Disturb + beside recorded 18/21/17/18 disturbances; lists + shadow settled 24/29/24/23. Inputs reach the intended switches; disturbance follows the comparison. On 41f54cce8a seed 1 had too few writes and 3 no answer at end (53257950796); both clean on base and traced repeat (53259365736). The logs do not count hides; tracing seeds 1–3 found none.

Three mutations went red (53260804861, 53259365736). Freeing without a look and returning the previous listing while hidden escaped broad tests but failed my direct release and reader probes. Ignoring the waiting folder ended a 6 s request in 135 ms. `Bed::hides` at `busy_folder.rs:147` also sees a suspected writer; assert actual hiding for those two checks.
